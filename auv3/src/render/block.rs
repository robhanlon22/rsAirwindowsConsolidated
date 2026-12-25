//! Host-owned AU buffer lists are valid for one render call. Only scratch
//! planes provided for null destinations may live until the next invocation.
use super::{Shared, Storage};
use airwindows_dsp::Precision;
use block2::{DynBlock, RcBlock};
use objc2_audio_toolbox::{
    self as au, AURenderPullInputBlock, AudioUnitRenderActionFlags as Flags,
};
use objc2_core_audio_types::{AudioBuffer, AudioBufferList, AudioTimeStamp};
use rs_consolidated::{Sample, Session};
use std::{ffi::c_void, ptr::NonNull, sync::Arc};

pub(crate) type Internal = dyn Fn(
    NonNull<Flags>,
    NonNull<AudioTimeStamp>,
    u32,
    isize,
    NonNull<AudioBufferList>,
    *const c_void,
    AURenderPullInputBlock,
) -> i32;

#[repr(C)]
struct List {
    count: u32,
    buffers: [AudioBuffer; 2],
}
const _: () =
    assert!(std::mem::offset_of!(List, buffers) == std::mem::offset_of!(AudioBufferList, mBuffers));

#[expect(
    unsafe_code,
    reason = "Borrow the host's timestamp, pull block and buffers"
)]
pub(super) fn make(shared: Arc<Shared>) -> RcBlock<Internal> {
    RcBlock::new(
        move |flags, time, frames, bus, io, events, pull: AURenderPullInputBlock| {
            if bus != 0 {
                return au::kAudioUnitErr_InvalidElement;
            }
            // SAFETY: The input block is either live through this render or null.
            let Some(pull) = (unsafe { pull.as_ref() }) else {
                return au::kAudioUnitErr_NoConnection;
            };
            let Ok(mut slot) = shared.storage.try_borrow_mut() else {
                return au::kAudioUnitErr_CannotDoInCurrentContext;
            };
            let Some(storage) = slot.as_mut() else {
                return au::kAudioUnitErr_Uninitialized;
            };
            let block = Block {
                flags,
                time,
                frames,
                io,
                events,
                pull,
            };
            // SAFETY: The AU contract lends the output list and input block for
            // this call. Storage is exclusive and matches the negotiated buses.
            unsafe { block.run(storage, &shared.session) }
                .err()
                .unwrap_or(0)
        },
    )
}

type Pull =
    dyn Fn(NonNull<Flags>, NonNull<AudioTimeStamp>, u32, isize, NonNull<AudioBufferList>) -> i32;
struct Block<'a> {
    flags: NonNull<Flags>,
    time: NonNull<AudioTimeStamp>,
    frames: u32,
    io: NonNull<AudioBufferList>,
    events: *const c_void,
    pull: &'a DynBlock<Pull>,
}

#[expect(
    unsafe_code,
    reason = "Validate and copy the variable-length host planes at the render boundary"
)]
impl Block<'_> {
    unsafe fn run(mut self, storage: &mut Storage, session: &Session) -> Result<(), i32> {
        let n = self.frames as usize;
        if n > storage.planes[0].len() {
            return Err(au::kAudioUnitErr_TooManyFramesToProcess);
        }
        let ins = storage.layout.inputs();
        let outs = storage.layout.outputs();
        // SAFETY: The list starts with the initialized descriptor count.
        if unsafe { (*self.io.as_ptr()).mNumberBuffers } as usize != outs {
            return Err(au::kAudioUnitErr_FormatNotSupported);
        }
        let bytes = (n * size_of::<f32>()) as u32;
        let scratch = storage.planes.each_mut().map(Vec::as_mut_ptr);
        let mut input = List {
            count: ins as u32,
            buffers: scratch.map(|p| AudioBuffer {
                mNumberChannels: 1,
                mDataByteSize: bytes,
                mData: p.cast(),
            }),
        };
        // SAFETY: The host exclusively lends flags until the callback returns.
        unsafe {
            self.flags
                .as_mut()
                .remove(Flags::UnitRenderAction_OutputIsSilence)
        };
        let code = self.pull.call((
            self.flags,
            self.time,
            self.frames,
            0,
            NonNull::from(&mut input).cast(),
        ));
        if code != 0 {
            return Err(code);
        }
        // SAFETY: The flags and count remain accessible after pulling the input.
        let silent = unsafe {
            self.flags
                .as_ref()
                .contains(Flags::UnitRenderAction_OutputIsSilence)
        };
        // SAFETY: Recheck the host-provided count before inspecting any output.
        let output_count = unsafe { (*self.io.as_ptr()).mNumberBuffers };
        if input.count as usize != ins || output_count as usize != outs {
            return Err(au::kAudioUnitErr_FormatNotSupported);
        }
        // Pull may supply host-owned planes, including the eventual outputs.
        // Copy both before writing anything to a host plane.
        for (src, dst) in input.buffers[..ins].iter().zip(&mut storage.audio) {
            if silent || n == 0 {
                dst[..n].fill(0.);
                continue;
            }
            if src.mData.is_null() || src.mDataByteSize < bytes || src.mNumberChannels != 1 {
                return Err(au::kAudioUnitErr_FormatNotSupported);
            }
            for (i, x) in dst[..n].iter_mut().enumerate() {
                // SAFETY: The checked source spans n initialized, possibly unaligned samples.
                *x = unsafe { src.mData.cast::<f32>().add(i).read_unaligned() }.input();
            }
        }
        // SAFETY: The actual AudioBufferList allocation holds exactly the advertised
        // descriptor count, which was checked against the negotiated layout.
        let output = unsafe {
            std::slice::from_raw_parts_mut(
                (&raw mut (*self.io.as_ptr()).mBuffers).cast::<AudioBuffer>(),
                outs,
            )
        };
        if output
            .iter()
            .any(|b| b.mNumberChannels != 1 || (!b.mData.is_null() && b.mDataByteSize < bytes))
        {
            return Err(au::kAudioUnitErr_FormatNotSupported);
        }
        let mut loans = scratch;
        if outs == 2 && (output[0].mData == loans[1].cast() || output[1].mData == loans[0].cast()) {
            loans.swap(0, 1);
        }
        let Some(mut processor) = session.block() else {
            return Err(au::kAudioUnitErr_CannotDoInCurrentContext);
        };
        // SAFETY: The timestamp and optional event list are live for this render.
        unsafe {
            storage
                .automation
                .load(self.events, self.time.as_ref().mSampleTime, n, &processor)?
        };
        let values = std::array::from_fn(|i| processor.value(i));
        let [l, r] = &mut storage.audio;
        processor.automate(
            Precision::Single,
            &mut l[..n],
            &mut r[..n],
            storage.automation.changes(values, n),
        );
        let mut quiet = true;
        for ((dst, src), loan) in output.iter_mut().zip(&storage.audio).zip(loans) {
            if dst.mData.is_null() {
                dst.mData = loan.cast()
            }
            dst.mDataByteSize = bytes;
            for (i, &x) in src[..n].iter().enumerate() {
                let x = f32::output(x);
                quiet &= x == 0.;
                // SAFETY: Output capacity was checked or borrowed from a full scratch plane.
                unsafe { dst.mData.cast::<f32>().add(i).write_unaligned(x) };
            }
        }
        // A generator or reverb may continue to sound after the input becomes silent.
        // SAFETY: Only this call has access to the render flags.
        unsafe {
            self.flags
                .as_mut()
                .set(Flags::UnitRenderAction_OutputIsSilence, quiet)
        };
        Ok(())
    }
}
