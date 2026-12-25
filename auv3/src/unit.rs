//! AUAudioUnit subclass. The host changes formats while resources are released.
use crate::{
    fail, parameters,
    render::{Internal, Render},
    state,
};
use airwindows_au_core::PlanarFloat;
use airwindows_manual::entries;
use block2::DynBlock;
use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_audio_toolbox::{
    self as au, AUAudioUnit, AUAudioUnitBus, AUAudioUnitBusArray, AUAudioUnitBusType as Kind,
    AUAudioUnitPreset, AudioComponentDescription, AudioComponentInstantiationOptions,
};
use objc2_avf_audio::AVAudioFormat;
use objc2_core_audio_types::AudioStreamBasicDescription;
use objc2_foundation::NSDictionary;
use objc2_foundation::{NSArray, NSError, NSNumber, NSObjectProtocol, NSString};
use rs_consolidated::{Layout, Session};
use rs_consolidated_editor::Change;
use std::cell::OnceCell;

pub(super) struct UnitState {
    session: Session,
    inputs: OnceCell<Retained<AUAudioUnitBusArray>>,
    outputs: OnceCell<Retained<AUAudioUnitBusArray>>,
    render: Render,
}

define_class!(
    // SAFETY: The designated initializer runs before either bus array is
    // published. Rendering retains its own state and performs no ObjC sends.
    #[unsafe(super = AUAudioUnit)]
    #[name = "RSAirwindowsConsolidatedAudioUnit"]
    #[ivars = UnitState]
    pub(super) struct Unit;

    // SAFETY: Inherits NSObject's protocol implementation.
    unsafe impl NSObjectProtocol for Unit {}

    impl Unit {
        // SAFETY: Both selectors expose the AU-owned immutable bus arrays.
        #[unsafe(method_id(inputBusses))]
        fn inputs(&self) -> Option<Retained<AUAudioUnitBusArray>> {
            self.ivars().inputs.get().cloned()
        }

        #[unsafe(method_id(outputBusses))]
        fn outputs(&self) -> Option<Retained<AUAudioUnitBusArray>> {
            self.ivars().outputs.get().cloned()
        }

        #[unsafe(method_id(channelCapabilities))]
        fn channels(&self) -> Retained<NSArray<NSNumber>> {
            NSArray::from_retained_slice(&[2,2,1,2,1,1].map(NSNumber::new_i32))
        }

        #[unsafe(method_id(factoryPresets))]
        fn presets(&self) -> Retained<NSArray<AUAudioUnitPreset>> {
            let list: Vec<_> = entries().map(parameters::preset).collect();
            NSArray::from_retained_slice(&list)
        }

        #[unsafe(method_id(currentPreset))]
        fn current(&self) -> Retained<AUAudioUnitPreset> {
            parameters::preset(self.ivars().session.entry())
        }

        #[unsafe(method(setCurrentPreset:))]
        fn choose(&self, preset: Option<&AUAudioUnitPreset>) {
            if let Some(entry) = preset.and_then(parameters::lookup) {
                self.ivars().session.select(entry);
                self.changed();
            }
        }

        #[unsafe(method_id(fullState))]
        fn save(&self) -> Retained<NSDictionary<NSString,AnyObject>> {
            state::save(&self.ivars().session)
        }

        #[unsafe(method(setFullState:))]
        fn load(&self, dict: Option<&NSDictionary<NSString,AnyObject>>) {
            if dict.is_some_and(|d| state::load(&self.ivars().session,d)) {
                self.changed();
            }
        }

        #[unsafe(method_id(fullStateForDocument))]
        fn document(&self) -> Retained<NSDictionary<NSString,AnyObject>> {
            state::save(&self.ivars().session)
        }

        #[unsafe(method(setFullStateForDocument:))]
        fn load_document(&self, dict: Option<&NSDictionary<NSString,AnyObject>>) {
            if dict.is_some_and(|d| state::load(&self.ivars().session,d)) {
                self.changed();
            }
        }

        #[unsafe(method(latency))]
        fn latency_seconds(&self) -> f64 {
            let s = &self.ivars().session;
            f64::from(s.latency()) / s.rate()
        }

        #[unsafe(method(tailTime))]
        fn tail_seconds(&self) -> f64 {
            let s = &self.ivars().session;
            let rate = s.rate();
            s.entry().metadata.tail_at(rate).map_or(0., |frames| f64::from(frames)/rate)
        }

        #[expect(unsafe_code, reason = "Read the format offered by AVFoundation")]
        #[unsafe(method(shouldChangeToFormat:forBus:))]
        fn accepts(&self, format: &AVAudioFormat, _: &AUAudioUnitBus) -> Bool {
            // SAFETY: The bus retains the proposed format for this call. Confirm
            // the two sides agree later, after the host has set both formats.
            unsafe {
                Bool::new(
                    !self.renderResourcesAllocated()
                        && supported(format.streamDescription().as_ref()),
                )
            }
        }

        // SAFETY: Called by the host with a nullable NSError output pointer.
        #[expect(unsafe_code, reason = "Allocate native AU resources and report NSError")]
        #[unsafe(method(allocateRenderResourcesAndReturnError:))]
        fn allocate(&self, error: *mut *mut NSError) -> Bool {
            // SAFETY: Forward the original NSError pointer to the superclass.
            let ok: Bool =
                unsafe { msg_send![super(self), allocateRenderResourcesAndReturnError: error] };
            if ok.as_bool() && !self.configure() {
                // SAFETY: Unwind the successful superclass allocation, and return
                // an autoreleased error if requested by the host.
                unsafe {
                    let () = msg_send![super(self), deallocateRenderResources];
                    fail(error, au::kAudioUnitErr_FormatNotSupported);
                }
                Bool::NO
            } else {
                ok
            }
        }

        #[expect(unsafe_code, reason = "Release native AU resources")]
        #[unsafe(method(deallocateRenderResources))]
        fn release_resources(&self) {
            self.ivars().render.release();
            // SAFETY: AUAudioUnit pairs this with the successful allocation.
            let () = unsafe { msg_send![super(self), deallocateRenderResources] };
        }

        #[unsafe(method(reset))]
        fn clear(&self) {
            self.ivars().render.reset();
        }

        #[unsafe(method(shouldBypassEffect))]
        fn bypass(&self) -> Bool {
            Bool::new(self.ivars().render.bypass())
        }

        #[unsafe(method(setShouldBypassEffect:))]
        fn set_bypass(&self, value: Bool) {
            self.ivars().render.set_bypass(value.as_bool());
        }

        // SAFETY: Return the unit-owned +0 block pointer for the lifetime of
        // this audio unit. The host can copy and retain the block separately.
        #[unsafe(method(internalRenderBlock))]
        fn block(&self) -> *mut DynBlock<Internal> {
            self.ivars().render.block()
        }
    }
);

#[expect(
    unsafe_code,
    reason = "Construct and configure the AUAudioUnit and its buses"
)]
pub(super) unsafe fn make(
    desc: AudioComponentDescription,
    session: Session,
    error: *mut *mut NSError,
) -> Option<Retained<Unit>> {
    let object = Unit::alloc().set_ivars(UnitState {
        inputs: OnceCell::new(),
        outputs: OnceCell::new(),
        render: Render::new(session.clone()),
        session,
    });
    // SAFETY: Newly allocated AUAudioUnit subclass with initialized ivars.
    // The host supplies a valid error slot or null.
    let unit: Option<Retained<Unit>> = unsafe {
        msg_send![
            super(object), initWithComponentDescription: desc,
            options: AudioComponentInstantiationOptions::empty(), error: error
        ]
    };
    let unit = unit?;
    // SAFETY: The standard stereo format is a non-interleaved 32-bit float pair.
    let format = unsafe {
        AVAudioFormat::initStandardFormatWithSampleRate_channels(AVAudioFormat::alloc(), 44100., 2)
    }?;
    let state = unit.ivars();
    for (kind, slot) in [(Kind::Input, &state.inputs), (Kind::Output, &state.outputs)] {
        // SAFETY: The Objective-C bus initializer takes an AVAudioFormat and
        // NSError**. The framework bindings omit this cross-framework method.
        let bus: Option<Retained<AUAudioUnitBus>> =
            unsafe { msg_send![AUAudioUnitBus::alloc(), initWithFormat: &*format, error: error] };
        let bus = bus?;
        // SAFETY: Both one-bus arrays belong to this unit. The initializer
        // copies the supplied array and the channel-count property is retained.
        let array = unsafe {
            bus.setMaximumChannelCount(2);
            bus.setSupportedChannelCounts(Some(&NSArray::from_retained_slice(&[
                NSNumber::new_u32(1),
                NSNumber::new_u32(2),
            ])));
            AUAudioUnitBusArray::initWithAudioUnit_busType_busses(
                AUAudioUnitBusArray::alloc(),
                &unit,
                kind,
                &NSArray::from_retained_slice(&[bus]),
            )
        };
        slot.set(array).ok()?;
    }
    unit.changed();
    Some(unit)
}

#[expect(unsafe_code, reason = "Read a borrowed AVAudioFormat description")]
fn description(busses: &AUAudioUnitBusArray) -> AudioStreamBasicDescription {
    // SAFETY: We always construct a one-bus array. The stream description is
    // valid until the retained AVAudioFormat goes out of scope.
    unsafe {
        let bus = busses.objectAtIndexedSubscript(0);
        let format: Retained<AVAudioFormat> = msg_send![&*bus, format];
        *format.streamDescription().as_ref()
    }
}

fn supported(fmt: &AudioStreamBasicDescription) -> bool {
    matches!(fmt.mChannelsPerFrame, 1 | 2)
        && rs_consolidated::SAMPLE_RATES.contains(&fmt.mSampleRate)
        && PlanarFloat::from_stream(fmt, fmt.mChannelsPerFrame) == Some(PlanarFloat::F32)
}

#[test]
fn extension_accepts_only_planar_float32_at_supported_rates_and_widths() {
    for channels in [1, 2] {
        assert!(supported(&PlanarFloat::F32.stream(44_100., channels)));
        assert!(supported(&PlanarFloat::F32.stream(192_000., channels)));
        assert!(!supported(&PlanarFloat::F64.stream(48_000., channels)));
    }
    for (rate, channels) in [(32_000., 1), (384_000., 2), (48_000., 0), (48_000., 3)] {
        assert!(!supported(&PlanarFloat::F32.stream(rate, channels)));
    }
}

impl Unit {
    #[expect(unsafe_code, reason = "Read the host frame limit at allocation")]
    fn configure(&self) -> bool {
        let state = self.ivars();
        let (Some(input), Some(output)) = (state.inputs.get(), state.outputs.get()) else {
            return false;
        };
        let (input, output) = (description(input), description(output));
        if !supported(&input) || !supported(&output) || input.mSampleRate != output.mSampleRate {
            return false;
        }
        let Some(layout) = Layout::new(
            input.mChannelsPerFrame as usize,
            output.mChannelsPerFrame as usize,
        ) else {
            return false;
        };
        // SAFETY: Allocation fixes the maximum for this AU render lifetime.
        let max = unsafe { self.maximumFramesToRender() };
        state.render.prepare(input.mSampleRate, layout, max)
    }

    #[expect(
        unsafe_code,
        reason = "Publish a replacement parameter tree and timing changes"
    )]
    fn changed(&self) {
        let tree = parameters::tree(&self.ivars().session, self);
        // SAFETY: The AU superclass retains the tree. This runs only on control paths.
        unsafe {
            self.setParameterTree(Some(&tree));
        }
        self.timing_changed();
    }

    #[expect(
        unsafe_code,
        reason = "Notify KVO observers after changing the selected processor"
    )]
    pub(super) fn timing_changed(&self) {
        for key in ["latency", "tailTime"] {
            let key = NSString::from_str(key);
            // SAFETY: The unit is alive through this balanced notification pair.
            unsafe {
                let () = msg_send![self, willChangeValueForKey: &*key];
                let () = msg_send![self, didChangeValueForKey: &*key];
            }
        }
    }

    pub(super) fn notify(&self, change: Change) {
        match change {
            Change::Selection => self.changed(),
            Change::Gesture(edit) => {
                if parameters::send(self, &self.ivars().session, edit) {
                    self.timing_changed();
                }
            }
            Change::Player(_) => {}
        }
    }
}
