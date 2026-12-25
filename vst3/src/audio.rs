//! Native VST3 processing. Never save a host buffer or queue past this call.
mod planes;
mod queues;
use crate::component::{Component, bus};
use airwindows_dsp::Precision;
use rs_consolidated::{Layout, MAX_FRAMES, SAMPLE_RATES};
use vst3::{
    ComRef,
    Steinberg::{
        TBool,
        Vst::{
            BusDirection, BusDirections_, IAudioProcessorTrait, IProcessContextRequirementsTrait,
            MediaTypes_, ProcessData, ProcessSetup, SpeakerArr, SpeakerArrangement,
            SymbolicSampleSizes_::{kSample32, kSample64},
            kInfiniteTail,
        },
        int32, kInvalidArgument, kResultFalse, kResultOk, tresult,
    },
};
pub(super) struct Engine {
    pub(super) rate: f64,
    pub(super) layout: Layout,
    planes: [Vec<f64>; 2],
    failed: bool,
    pub(super) input: bool,
    pub(super) output: bool,
    pub(super) active: bool,
    max_block: i32,
    precision: Precision,
}

#[forbid(unsafe_code)]
impl Engine {
    pub(super) fn new() -> Self {
        Self {
            rate: 0.,
            layout: Layout::Stereo,
            planes: Default::default(),
            failed: false,
            input: true,
            output: true,
            active: false,
            max_block: 0,
            precision: Precision::Single,
        }
    }
}

fn precision(code: i32) -> Option<Precision> {
    if code == kSample32 as int32 {
        Some(Precision::Single)
    } else if code == kSample64 as int32 {
        Some(Precision::Double)
    } else {
        None
    }
}

#[expect(unsafe_code, reason = "VST3 requires an unsafe transport query")]
impl IProcessContextRequirementsTrait for Component {
    unsafe fn getProcessContextRequirements(&self) -> u32 {
        0
    }
}

#[expect(
    unsafe_code,
    reason = "VST3 process callbacks borrow buses and channel pointers"
)]
impl IAudioProcessorTrait for Component {
    unsafe fn setBusArrangements(
        &self,
        inputs: *mut SpeakerArrangement,
        n_in: i32,
        outputs: *mut SpeakerArrangement,
        n_out: i32,
    ) -> tresult {
        if n_in != 1 || n_out != 1 || inputs.is_null() || outputs.is_null() {
            return kResultFalse;
        }
        let Ok(mut engine) = self.audio.try_borrow_mut() else {
            return kResultFalse;
        };
        if engine.active {
            return kResultFalse;
        }
        // SAFETY: Both initialized arrays contain one element.
        let layout = match unsafe { (*inputs, *outputs) } {
            (SpeakerArr::kMono, SpeakerArr::kMono) => Layout::Mono,
            (SpeakerArr::kMono, SpeakerArr::kStereo) => Layout::MonoToStereo,
            (SpeakerArr::kStereo, SpeakerArr::kStereo) => Layout::Stereo,
            _ => return kResultFalse,
        };
        engine.layout = layout;
        kResultOk
    }

    unsafe fn getBusArrangement(
        &self,
        direction: BusDirection,
        index: i32,
        output: *mut SpeakerArrangement,
    ) -> tresult {
        if !bus(MediaTypes_::kAudio as int32, direction, index) || output.is_null() {
            return kInvalidArgument;
        }
        let Ok(engine) = self.audio.try_borrow() else {
            return kResultFalse;
        };
        let n = if direction == BusDirections_::kInput as int32 {
            engine.layout.inputs()
        } else {
            engine.layout.outputs()
        };
        // SAFETY: The caller supplies one writable speaker arrangement.
        unsafe {
            output.write(if n == 1 {
                SpeakerArr::kMono
            } else {
                SpeakerArr::kStereo
            })
        };
        kResultOk
    }

    unsafe fn canProcessSampleSize(&self, size: i32) -> tresult {
        if precision(size).is_some() {
            kResultOk
        } else {
            kResultFalse
        }
    }

    unsafe fn getLatencySamples(&self) -> u32 {
        self.session.latency()
    }
    unsafe fn getTailSamples(&self) -> u32 {
        self.session
            .entry()
            .metadata
            .tail_at(self.session.rate())
            .unwrap_or(kInfiniteTail)
    }

    unsafe fn setupProcessing(&self, setup: *mut ProcessSetup) -> tresult {
        // SAFETY: The non-null pointer is valid for the duration of setup.
        let Some(setup) = (unsafe { setup.as_ref() }) else {
            return kInvalidArgument;
        };
        let Some(precision) = precision(setup.symbolicSampleSize) else {
            return kResultFalse;
        };
        let Ok(mut engine) = self.audio.try_borrow_mut() else {
            return kResultFalse;
        };
        if engine.active
            || !(1..=MAX_FRAMES as i32).contains(&setup.maxSamplesPerBlock)
            || !SAMPLE_RATES.contains(&setup.sampleRate)
        {
            return kResultFalse;
        }
        engine.rate = setup.sampleRate;
        engine.failed = false;
        engine.planes = std::array::from_fn(|_| vec![0.; setup.maxSamplesPerBlock as usize]);
        engine.max_block = setup.maxSamplesPerBlock;
        engine.precision = precision;
        kResultOk
    }

    unsafe fn setProcessing(&self, _: TBool) -> tresult {
        // Transport pauses need not clear tails or delay histories.
        kResultOk
    }

    unsafe fn process(&self, data: *mut ProcessData) -> tresult {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // SAFETY: VST3 supplies one initialized ProcessData for this callback.
            let Some(data) = (unsafe { data.as_ref() }) else {
                return kInvalidArgument;
            };
            if data.numSamples < 0 {
                return kInvalidArgument;
            }
            // SAFETY: The changes pointer is null or live only until process returns.
            let changes = unsafe { ComRef::from_raw(data.inputParameterChanges) };
            if data.numSamples == 0 || (data.numInputs == 0 && data.numOutputs == 0) {
                queues::flush(&self.session, changes);
                return kResultOk;
            }
            let Ok(mut engine) = self.audio.try_borrow_mut() else {
                return kResultFalse;
            };
            if engine.failed
                || !engine.active
                || !(1..=engine.max_block).contains(&data.numSamples)
                || Some(engine.precision) != precision(data.symbolicSampleSize)
            {
                return kResultFalse;
            }
            if !(0..=1).contains(&data.numInputs)
                || !(0..=1).contains(&data.numOutputs)
                || (engine.input && (data.numInputs != 1 || data.inputs.is_null()))
                || (engine.output && (data.numOutputs != 1 || data.outputs.is_null()))
            {
                return kInvalidArgument;
            }
            // SAFETY: The preceding checks prove that each active bus has a
            // non-null descriptor. Read copies so a shared descriptor is legal.
            let (input, output) = unsafe {
                (
                    engine.input.then(|| data.inputs.read()),
                    engine.output.then(|| data.outputs.read()),
                )
            };
            let layout = engine.layout;
            if input.is_some_and(|b| b.numChannels as usize != layout.inputs())
                || output.is_some_and(|b| b.numChannels as usize != layout.outputs())
            {
                return kInvalidArgument;
            }
            let frames = data.numSamples as usize;
            let silence = input.map_or(3, |b| b.silenceFlags & 3);
            let Some(mut block) = self.session.block() else {
                return kResultFalse;
            };
            let precision = engine.precision;
            let points = queues::events(&block, changes, frames);
            engine.failed = true;
            // SAFETY: Channel counts and precision match the setup. Live planes
            // supplied for this callback contain at least numSamples elements.
            let result = unsafe {
                match precision {
                    Precision::Single => planes::transfer(
                        &mut engine.planes,
                        &mut block,
                        layout,
                        frames,
                        silence,
                        input.map(|b| b.__field0.channelBuffers32),
                        output.map(|b| b.__field0.channelBuffers32),
                        points,
                    ),
                    _ => planes::transfer(
                        &mut engine.planes,
                        &mut block,
                        layout,
                        frames,
                        silence,
                        input.map(|b| b.__field0.channelBuffers64),
                        output.map(|b| b.__field0.channelBuffers64),
                        points,
                    ),
                }
            };
            engine.failed = false;
            let Some(silent) = result else {
                return kInvalidArgument;
            };
            if output.is_some() {
                // SAFETY: The active output descriptor remains writable until return.
                unsafe {
                    (*data.outputs).silenceFlags = silent;
                }
            }
            kResultOk
        }))
        .unwrap_or(kResultFalse)
    }
}
#[cfg(test)]
#[expect(
    unsafe_code,
    reason = "Drive the VST3 callbacks with host-owned storage"
)]
mod tests {
    use super::*;
    use vst3::Steinberg::Vst::{
        AudioBusBuffers, AudioBusBuffers__type0, IComponentTrait, ProcessContext,
    };

    const N: usize = 1882;

    fn component(size: i32) -> Component {
        let c = Component::new();
        c.session
            .select(rs_consolidated_catalog::find("PurestGain").expect("PurestGain"));
        c.session.set(rs_consolidated::BYPASS, 1.);
        let mut setup = ProcessSetup {
            processMode: 0,
            symbolicSampleSize: size,
            sampleRate: 44100.,
            maxSamplesPerBlock: N as i32,
        };
        // SAFETY: All pointers refer to initialized local data.
        unsafe {
            assert_eq!(c.setupProcessing(&mut setup), kResultOk);
            assert_eq!(c.setActive(1), kResultOk);
            assert_eq!(c.setProcessing(1), kResultOk);
        }
        c
    }

    #[test]
    fn split_float_sanitizes_invalid_input_and_honors_silence() {
        let c = component(kSample32 as int32);
        let mut left = [f32::NAN; N];
        let mut right = [0.5_f32; N];
        let mut input = [left.as_mut_ptr(), right.as_mut_ptr()];
        let mut results = [[0_f32; N]; 2];
        let mut output = results.each_mut().map(|x| x.as_mut_ptr());
        let mut src = AudioBusBuffers {
            numChannels: 2,
            silenceFlags: 2,
            __field0: AudioBusBuffers__type0 {
                channelBuffers32: input.as_mut_ptr(),
            },
        };
        let mut dst = AudioBusBuffers {
            numChannels: 2,
            silenceFlags: 0,
            __field0: AudioBusBuffers__type0 {
                channelBuffers32: output.as_mut_ptr(),
            },
        };
        // SAFETY: These C records contain only numbers and nullable pointers.
        let (mut data, mut ctx): (ProcessData, ProcessContext) = unsafe { std::mem::zeroed() };
        ctx.projectTimeSamples = 123;
        data.processContext = &mut ctx;
        data.numSamples = N as i32;
        data.numInputs = 1;
        data.numOutputs = 1;
        data.inputs = &mut src;
        data.outputs = &mut dst;
        let counts = allocation_counter::measure(|| {
            // SAFETY: Both local stereo buffers are valid for N f32 samples per channel.
            assert_eq!(unsafe { c.process(&mut data) }, kResultOk);
        });
        assert_eq!(counts.count_total, 0);
        assert_eq!(dst.silenceFlags, 3);
        assert_eq!(results, [[0.; N]; 2]);
        left.fill(0.125);
        // SAFETY: Input and output still refer to the original local planes.
        assert_eq!(unsafe { c.process(&mut data) }, kResultOk);
        assert_eq!(results, [[0.125; N], [0.; N]]);
        assert_eq!(dst.silenceFlags, 2);
    }

    #[test]
    fn cross_routed_output_does_not_overwrite_the_other_input() {
        let c = component(kSample32 as int32);
        let mut block = c.session.block().expect("activated");
        let mut planes = [vec![0.; 3], vec![0.; 3]];
        let mut left = [0.125_f32, 0., 0.5];
        let mut right = [-1_f32, 0.25, -0.125];
        let expected = [left, right];
        let mut input = [left.as_mut_ptr(), right.as_mut_ptr()];
        let mut output = [input[1], input[0]];
        // SAFETY: Two valid planes borrowed for three frames in reverse order.
        let result = unsafe {
            planes::transfer(
                &mut planes,
                &mut block,
                Layout::Stereo,
                3,
                0,
                Some(input.as_mut_ptr()),
                Some(output.as_mut_ptr()),
                std::iter::empty(),
            )
        };
        assert_eq!(result, Some(0));
        assert_eq!([right, left], expected);
    }
    #[test]
    fn double_in_place_uses_both_channels_and_validates_sizes() {
        let c = component(kSample64 as int32);
        let mut samples = [[0.25_f64; N], [-0.0625; N]];
        let mut channels = samples.each_mut().map(|x| x.as_mut_ptr());
        let mut bus = AudioBusBuffers {
            numChannels: 2,
            silenceFlags: 0,
            __field0: AudioBusBuffers__type0 {
                channelBuffers64: channels.as_mut_ptr(),
            },
        };
        // SAFETY: This C record contains only numbers and nullable pointers.
        let mut data: ProcessData = unsafe { std::mem::zeroed() };
        data.symbolicSampleSize = kSample64 as int32;
        data.numInputs = 1;
        data.numOutputs = 1;
        data.inputs = &raw mut bus;
        data.outputs = &raw mut bus;
        // SAFETY: Both buses alias the same initialized storage. Invalid sizes are
        // rejected before the driver would read the channel pointers.
        unsafe {
            assert_eq!(c.process(&mut data), kResultOk);
            data.numSamples = N as i32 + 1;
            assert_ne!(c.process(&mut data), kResultOk);
            data.numSamples -= 1;
            let counts = allocation_counter::measure(|| {
                assert_eq!(c.process(&mut data), kResultOk);
            });
            assert_eq!(counts.count_total, 0);
        }
        assert_eq!(samples[0], [0.25; N]);
        assert_eq!(samples[1], [-0.0625; N]);
        assert_eq!(c.session.take_peaks(), [0.25, 0.0625, 0.25, 0.0625]);
    }
}
