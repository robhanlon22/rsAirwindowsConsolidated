//! Audio Unit I/O. Buffer lists contain one or two planar f32 or f64 buffers,
//! supplied by either the host or the unit, including in-place operation.
use crate::setup::Setup;
use crate::{BUSY, Plugin, Status, guard, properties};
use airwindows_au_core::{List, Operation, RenderKey, Source};
use airwindows_dsp::Precision;
use objc2_audio_toolbox::{self as au, AudioUnitRenderActionFlags as Flags};
use objc2_core_audio_types::{AudioBuffer, AudioBufferList, AudioTimeStamp};
use rs_consolidated::{Layout, Sample, Session};
use std::ptr::{NonNull, null_mut};
use std::sync::atomic::Ordering::Relaxed;

// Constructed only by execute for the duration of one synchronous host call.
// The timestamp and variable-size list are exclusive of our DSP storage.
struct Request {
    time: NonNull<AudioTimeStamp>,
    data: NonNull<AudioBufferList>,
    frames: u32,
    operation: Operation,
}

#[expect(
    unsafe_code,
    reason = "Borrow the timestamp and buffer list during synchronous AU callbacks"
)]
impl Request {
    fn pull<T: Default + Copy>(
        &self,
        setup: &Setup,
        flags: &mut Flags,
        kernel: &mut Stereo<T>,
    ) -> Result<List, i32> {
        let list = List {
            count: setup.formats[0].channels,
            buffers: std::array::from_fn(|ch| {
                let data = if setup.allocate[0] {
                    kernel.scratch[ch][..self.frames as usize].fill(T::default());
                    kernel.scratch[ch].as_mut_ptr().cast()
                } else {
                    null_mut()
                };
                AudioBuffer {
                    mNumberChannels: 1,
                    mDataByteSize: self.frames * size_of::<T>() as u32,
                    mData: data,
                }
            }),
        };
        // SAFETY: The registered source and timestamp are valid for this call.
        // Both planes have backing storage through the pull when requested.
        unsafe { setup.source.pull(flags, self.time, self.frames, list) }
    }

    fn notify(&self, setup: &Setup, flags: Flags) {
        // SAFETY: The host retains each observer until removal. No buffer
        // references survive across the pre-render or post-render call.
        unsafe {
            airwindows_au_core::notify(&setup.notify, flags, self.time, self.frames, self.data)
        }
    }

    fn output(&mut self, bytes: u32, setup: &Setup) -> Result<&mut [AudioBuffer], i32> {
        // SAFETY: The host lends this list exclusively for the request. Drop
        // the returned slice before pulling input or notifying the host.
        unsafe {
            airwindows_au_core::output(
                &mut self.data,
                setup.formats[1].channels,
                bytes,
                setup.allocate[1],
            )
        }
    }

    fn run<T: Sample + Default>(
        &mut self,
        unit: &Plugin,
        setup: &Setup,
        kernel: &mut Stereo<T>,
        flags: &mut Flags,
    ) -> Status {
        let frames = self.frames as usize;
        let bytes = self.frames * size_of::<T>() as u32;
        // SAFETY: The timestamp and the fields marked valid are live for this call.
        let key = unsafe {
            RenderKey::new(
                self.operation,
                self.time,
                self.frames,
                setup.source_revision,
            )
        };
        if matches!(self.operation, Operation::Process)
            && setup.formats[0].channels != setup.formats[1].channels
        {
            return Err(au::kAudioUnitErr_FormatNotSupported);
        }
        let cached = key.is_some() && key == kernel.last_render;
        let pulled = if !cached && matches!(self.operation, Operation::Render(_)) {
            if matches!(setup.source, Source::None) {
                return Err(au::kAudioUnitErr_NoConnection);
            }
            // Reject a bad destination before advancing the source.
            self.output(bytes, setup)?;
            Some(self.pull(setup, flags, kernel)?)
        } else {
            None
        };

        // Recheck host-owned headers after the callback. Process and cached
        // renders reach this point directly and need only this check.
        let output = self.output(bytes, setup)?;
        if cached {
            flags.set(Flags::UnitRenderAction_OutputIsSilence, kernel.silent);
        } else {
            let input = pulled
                .as_ref()
                .map_or(&*output, |list| &list.buffers[..list.count as usize]);
            let silent = flags.contains(Flags::UnitRenderAction_OutputIsSilence);
            // SAFETY: A successful pull or Process supplies the input samples.
            // Both channels are saved before any in-place output can overwrite them.
            unsafe { kernel.capture(input, frames, silent)? };
            if frames != 0 {
                kernel.last_render = None;
                let mut block = unit.session.block().ok_or(BUSY)?;
                let mut queue = unit.schedule.try_borrow_mut().map_err(|_| BUSY)?;
                let [left, right] = &mut kernel.planes;
                block.automate(
                    setup.formats[0].precision,
                    &mut left[..frames],
                    &mut right[..frames],
                    queue.take(block.generation()),
                );
                kernel.silent = true;
                for (dest, source) in kernel
                    .cached
                    .iter_mut()
                    .zip(&kernel.planes)
                    .take(output.len())
                {
                    for (sample, &x) in dest.iter_mut().zip(&source[..frames]) {
                        *sample = T::output(x);
                        kernel.silent &= sample.input() == 0.;
                    }
                }
                kernel.last_render = key;
                flags.set(Flags::UnitRenderAction_OutputIsSilence, kernel.silent);
            }
        }
        // SAFETY: The output descriptors were checked after the last pull.
        unsafe { kernel.deliver(output, frames) };
        Ok(())
    }
}

/// # Safety
/// Aligned, non-null pointers refer to a live timestamp and a writable variable-size
/// list for this call. Process requires initialized samples unless silent.
/// Installed callbacks uphold these invariants through the final notification.
#[expect(
    unsafe_code,
    reason = "Validate the raw AU callback arguments before use"
)]
unsafe fn execute(
    unit: &Plugin,
    action: Option<&mut Flags>,
    time: Option<NonNull<AudioTimeStamp>>,
    frames: u32,
    data: Option<NonNull<AudioBufferList>>,
    operation: Operation,
) -> i32 {
    let mut published = false;
    let result = guard(|| {
        let mut state = unit.engine.try_borrow_mut().map_err(|_| BUSY)?;
        let buffers = state
            .buffers
            .as_mut()
            .ok_or(au::kAudioUnitErr_Uninitialized)?;
        let setup = unit.setup.try_borrow().map_err(|_| BUSY)?;
        if matches!(operation, Operation::Render(bus) if bus != 0) {
            return Err(au::kAudioUnitErr_InvalidElement);
        }
        if frames > setup.max_frames {
            return Err(au::kAudioUnitErr_TooManyFramesToProcess);
        }
        let mut request = Request {
            time: time
                .filter(|p| p.is_aligned())
                .ok_or(au::kAudioUnitErr_InvalidParameter)?,
            data: data
                .filter(|p| p.is_aligned())
                .ok_or(au::kAudioUnitErr_InvalidParameter)?,
            frames,
            operation,
        };
        let mut empty = Flags::empty();
        let flags = action.unwrap_or(&mut empty);
        request.notify(&setup, *flags | Flags::UnitRenderAction_PreRender);
        // A failed processor still owes the host a matching PostRenderError.
        let result = crate::catch_failure(|| match buffers {
            Buffers::Single(stereo) => request.run(unit, &setup, stereo, flags),
            Buffers::Double(stereo) => request.run(unit, &setup, stereo, flags),
        });
        let mut post = *flags | Flags::UnitRenderAction_PostRender;
        if let Err(error) = result {
            // A PostRenderError callback can synchronously read and clear
            // LastRenderError. Publish before notifying and only once.
            unit.last_error.store(error, Relaxed);
            published = true;
            post |= Flags::UnitRenderAction_PostRenderError;
        }
        request.notify(&setup, post);
        result
    });
    if result != 0 {
        if !published {
            unit.last_error.store(result, Relaxed);
        }
        properties::changed(unit, au::kAudioUnitProperty_LastRenderError, 0, 0);
    }
    result
}

/// # Safety
/// An aligned, non-null timestamp and output list must remain valid during
/// synchronous callbacks. List storage and declared output bytes are writable.
#[expect(unsafe_code, reason = "AU render ABI")]
pub(super) unsafe extern "C" fn render(
    unit: &Plugin,
    action: Option<&mut Flags>,
    time: Option<NonNull<AudioTimeStamp>>,
    bus: u32,
    frames: u32,
    data: Option<NonNull<AudioBufferList>>,
) -> i32 {
    // SAFETY: The render contract supplies the timestamp and writable list.
    unsafe { execute(unit, action, time, frames, data, Operation::Render(bus)) }
}

/// # Safety
/// The same requirements as render apply. Non-silent input buffers must
/// contain initialized planar floats for every requested frame.
#[expect(unsafe_code, reason = "AU in-place process ABI")]
pub(super) unsafe extern "C" fn process(
    unit: &Plugin,
    action: Option<&mut Flags>,
    time: Option<NonNull<AudioTimeStamp>>,
    frames: u32,
    data: Option<NonNull<AudioBufferList>>,
) -> i32 {
    // SAFETY: The process contract also guarantees initialized input samples.
    unsafe { execute(unit, action, time, frames, data, Operation::Process) }
}

pub(super) struct Engine {
    pub(super) buffers: Option<Buffers>,
}

pub(super) enum Buffers {
    Single(Stereo<f32>),
    Double(Stereo<f64>),
}

pub(super) struct Stereo<T> {
    scratch: [Box<[T]>; 2],
    cached: [Box<[T]>; 2],
    planes: [Vec<f64>; 2],
    last_render: Option<RenderKey>,
    silent: bool,
}

impl<T: Default + Sample> Stereo<T> {
    fn new(frames: u32) -> Self {
        let zero = |_| vec![T::default(); frames as usize].into_boxed_slice();
        Self {
            scratch: std::array::from_fn(zero),
            cached: std::array::from_fn(zero),
            planes: std::array::from_fn(|_| vec![0.; frames as usize]),
            last_render: None,
            silent: false,
        }
    }

    /// Non-silent planes must contain initialized samples for their declared size.
    #[expect(unsafe_code, reason = "Read the validated AU input planes")]
    unsafe fn capture(&mut self, input: &[AudioBuffer], frames: usize, silent: bool) -> Status {
        if frames == 0 {
            return Ok(());
        }
        if silent {
            for plane in &mut self.planes {
                plane[..frames].fill(0.);
            }
        } else {
            // Validate both channels first. A rejected pull must preserve the
            // entire cached block, including its key and silence flag.
            let bytes = frames * size_of::<T>();
            if input.iter().any(|src| {
                let ptr = src.mData.cast::<T>();
                src.mNumberChannels != 1
                    || (src.mDataByteSize as usize) < bytes
                    || ptr.is_null()
                    || !ptr.is_aligned()
            }) {
                return Err(au::kAudioUnitErr_FormatNotSupported);
            }
            for (src, dest) in input.iter().zip(&mut self.planes) {
                // SAFETY: Each checked input contains frames initialized samples.
                // End the borrow before loaning scratch storage to the host.
                let samples = unsafe { std::slice::from_raw_parts(src.mData.cast::<T>(), frames) };
                for (out, &sample) in dest.iter_mut().zip(samples) {
                    *out = sample.input();
                }
            }
        }
        Ok(())
    }

    /// Each destination is either writable for the block or requests a loan.
    #[expect(unsafe_code, reason = "Copy into validated AU output planes")]
    unsafe fn deliver(&mut self, output: &mut [AudioBuffer], frames: usize) {
        let bytes = (frames * size_of::<T>()) as u32;
        // A host may reuse the previous right loan as its left destination
        // (or vice versa). Reserve the other plane for any null destination.
        let mut loans = self
            .scratch
            .each_mut()
            .map(|plane| plane.as_mut_ptr().cast());
        if output[0].mData == loans[1] || output.get(1).is_some_and(|out| out.mData == loans[0]) {
            loans.swap(0, 1);
        }
        for (ch, out) in output.iter_mut().enumerate() {
            if out.mData.is_null() || out.mData == loans[ch] {
                out.mData = loans[ch];
            }
            // SAFETY: Each validated destination or loan holds the block.
            // The private cache never aliases either one, even on a repeat
            // render. Use bytes for possibly unaligned host memory.
            unsafe {
                std::ptr::copy_nonoverlapping(
                    self.cached[ch].as_ptr().cast::<u8>(),
                    out.mData.cast(),
                    bytes as usize,
                );
            }
            out.mDataByteSize = bytes;
        }
    }
}

#[forbid(unsafe_code)]
impl Engine {
    pub(super) fn prepare(&mut self, setup: &Setup, session: &Session) -> Status {
        let [input, output] = setup.formats;
        if input.rate != output.rate || input.precision != output.precision {
            return Err(au::kAudioUnitErr_FormatNotSupported);
        }
        let layout = Layout::new(input.channels as usize, output.channels as usize)
            .ok_or(au::kAudioUnitErr_FormatNotSupported)?;
        session
            .activate(input.rate, layout)
            .ok_or(au::kAudioUnitErr_FormatNotSupported)?;
        self.buffers = Some(match input.precision {
            Precision::Single => Buffers::Single(Stereo::new(setup.max_frames)),
            _ => Buffers::Double(Stereo::new(setup.max_frames)),
        });
        Ok(())
    }

    pub(super) fn reset(&mut self) {
        match &mut self.buffers {
            Some(Buffers::Single(b)) => b.last_render = None,
            Some(Buffers::Double(b)) => b.last_render = None,
            None => {}
        }
    }
}

#[cfg(test)]
#[expect(
    unsafe_code,
    reason = "exercise the Audio Unit callback with local host buffers"
)]
mod tests;
