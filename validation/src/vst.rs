//! Dynamically load the VST3 binary and instantiate the component as a DAW does.
mod automation;
#[cfg(target_os = "linux")]
mod gesture;
mod stream;
use rs_consolidated::{COUNT, Session};
use rs_consolidated_product::KEY;

use crate::{N, RATES, samples};
use airwindows_host_kit::Vst3Frame;
use anyhow::{Context, Result, ensure};
use std::{ffi::CStr, mem::MaybeUninit, path::Path, ptr::null_mut};
use vst3::Steinberg::int32;
use vst3::{
    ComPtr, Interface,
    Steinberg::{
        IPlugViewTrait, IPluginBaseTrait, IPluginFactory2, IPluginFactory2Trait,
        IPluginFactoryTrait, PClassInfo, PClassInfo2, ViewRect,
        Vst::{
            AudioBusBuffers, AudioBusBuffers__type0, IAudioProcessor, IAudioProcessorTrait,
            IComponent, IComponentTrait, IEditController, IEditControllerTrait, ProcessData,
            ProcessSetup,
            SymbolicSampleSizes_::{kSample32, kSample64},
            ViewType,
        },
        kResultFalse, kResultOk,
    },
};

pub(super) fn check(path: &Path, gui: bool) -> Result<()> {
    // SAFETY: Only the suite's packaged VST3 is tested here. It accepts a
    // null module handle. Every derived COM interface drops before close.
    let module = unsafe { airwindows_host_kit::Module::load(path) }?;
    #[cfg(windows)]
    airwindows_host_kit::verify_mapping(path, true)?;
    let factory = module.factory();
    let mut info = MaybeUninit::<PClassInfo>::uninit();
    // SAFETY: The trusted module is loaded and the factory and its outputs
    // remain alive until every dependent view and component is released.
    unsafe {
        ensure!(factory.countClasses() == 1);
        ensure!(factory.getClassInfo(0, info.as_mut_ptr()) == kResultOk);
        let info = info.assume_init();
        ensure!(info.cid == vst3::uid(0x72734157, 0x70726f63, (KEY >> 32) as u32, KEY as u32));
        ensure!(CStr::from_ptr(info.name.as_ptr()).to_str()? == rs_consolidated_product::NAME);
        let factory2 = factory
            .cast::<IPluginFactory2>()
            .context("missing factory version 2")?;
        let mut detail = MaybeUninit::<PClassInfo2>::uninit();
        ensure!(factory2.getClassInfo2(0, detail.as_mut_ptr()) == kResultOk);
        let detail = detail.assume_init();
        ensure!(detail.cid == info.cid);
        ensure!(
            CStr::from_ptr(detail.version.as_ptr()).to_str()? == env!("CARGO_PKG_VERSION_MAJOR")
        );
        let mut raw = null_mut();
        ensure!(
            factory.createInstance(info.cid.as_ptr(), IComponent::IID.as_ptr().cast(), &mut raw)
                == kResultOk
        );
        let component = ComPtr::from_raw(raw.cast::<IComponent>()).context("no component")?;
        ensure!(component.initialize(null_mut()) == kResultOk);
        let controller = component
            .cast::<IEditController>()
            .context("missing edit controller")?;
        ensure!(controller.getParameterCount() == COUNT as i32);
        let session = Session::default();
        for entry in rs_consolidated::catalog::entries() {
            let name = entry.metadata.name;
            session.select(entry);
            stream::round_trip(&component, &session.state())
                .with_context(|| format!("VST3 state {name}"))?;
            for i in 0..COUNT {
                let mut info = MaybeUninit::uninit();
                ensure!(controller.getParameterInfo(i as i32, info.as_mut_ptr()) == kResultOk);
                let info = info.assume_init();
                ensure!(info.id == i as u32);
                let v = controller.getParamNormalized(info.id);
                ensure!(
                    (0.0..=1.0).contains(&v) && v == info.defaultNormalizedValue,
                    "{name} control {i} has value {v}, default {}",
                    info.defaultNormalizedValue
                );
                let mut text = [0; 128];
                ensure!(
                    controller.getParamStringByValue(info.id, v, &mut text) == kResultOk
                        && text[0] != 0,
                    "{name} control {i} display"
                );
            }
        }
        // The audio comparison and first mouse gesture use Galactic.
        session.select(rs_consolidated::catalog::GALACTIC);
        stream::round_trip(&component, &session.state())?;
        let processor = component
            .cast::<IAudioProcessor>()
            .context("missing processor")?;
        ensure!(processor.getLatencySamples() == session.latency());
        for &rate in RATES {
            for double in [false, true] {
                process(&component, &processor, rate, double)?;
            }
        }
        let view = ComPtr::from_raw(controller.createView(ViewType::kEditor))
            .context("missing VST3 view")?;
        ensure!(view.isPlatformTypeSupported(crate::Window::PLATFORM) == kResultOk);
        ensure!(view.isPlatformTypeSupported(c"UnknownView".as_ptr()) == kResultFalse);
        ensure!(view.canResize() == kResultOk);
        let mut rect = ViewRect {
            left: 0,
            top: 0,
            right: 960,
            bottom: 600,
        };
        ensure!(view.checkSizeConstraint(&mut rect) == kResultOk);
        ensure!(view.onSize(&mut rect) == kResultOk);
        ensure!(view.getSize(&mut rect) == kResultOk && rect.right == 960 && rect.bottom == 600);
        if gui {
            eprintln!("VST3 attaching the editor twice");
            let mut parent = crate::parent_window()?;
            let (frame, ptr) = Vst3Frame::create()?;
            ensure!(view.setFrame(ptr.as_ptr()) == kResultOk);
            for (_pass, rate) in [(0, 44100.), (1, 192000.)] {
                ensure!(view.attached(parent.ptr(), crate::Window::PLATFORM) == kResultOk);
                parent.verify_child()?;
                frame.check(true)?;
                for (width, height) in [(880, 550), (960, 600)] {
                    rect.right = i32::from(width);
                    rect.bottom = i32::from(height);
                    ensure!(view.onSize(&mut rect) == kResultOk);
                    parent.resize_and_verify(width, height)?;
                }
                #[cfg(target_os = "linux")]
                let before = parent.plot(crate::REDRAW)?;
                process(&component, &processor, rate, false)?;
                #[cfg(target_os = "linux")]
                parent.verify_update(crate::REDRAW, &before)?;
                #[cfg(target_os = "linux")]
                if crate::gesture::enabled() {
                    gesture::check(&controller, &frame, &parent, _pass)?;
                }
                ensure!(view.removed() == kResultOk);
                parent.detached()?;
                frame.check(false)?;
            }
            ensure!(view.setFrame(null_mut()) == kResultOk);
        }
        drop(view);
        ensure!(component.terminate() == kResultOk);
    }
    ensure!(module.close());
    println!(
        "VST3 passed stepped and ramped automation at {} rates in both precisions. Window checks {gui}",
        RATES.len()
    );
    Ok(())
}

fn process(
    component: &ComPtr<IComponent>,
    processor: &ComPtr<IAudioProcessor>,
    rate: f64,
    double: bool,
) -> Result<()> {
    let code = if double { kSample64 } else { kSample32 } as int32;
    let mut setup = ProcessSetup {
        processMode: 0,
        symbolicSampleSize: code,
        maxSamplesPerBlock: N as i32,
        sampleRate: rate,
    };
    let reference = Session::default();
    let delay = reference
        .activate(rate, rs_consolidated::Layout::Stereo)
        .context("rate")?;
    let mut f64_samples = samples(|x| x);
    let mut f32_samples = samples(|x| x as f32);
    let mut c64 = f64_samples.each_mut().map(|c| c.as_mut_ptr());
    let mut c32 = f32_samples.each_mut().map(|c| c.as_mut_ptr());
    let channels = if double {
        AudioBusBuffers__type0 {
            channelBuffers64: c64.as_mut_ptr(),
        }
    } else {
        AudioBusBuffers__type0 {
            channelBuffers32: c32.as_mut_ptr(),
        }
    };
    let mut src = AudioBusBuffers {
        numChannels: 2,
        silenceFlags: 0,
        __field0: channels,
    };
    let mut dst = src;
    // SAFETY: This C struct contains only integers and nullable pointers.
    let mut data: ProcessData = unsafe { std::mem::zeroed() };
    let automation = automation::queues();
    data.inputParameterChanges = automation.as_ptr();
    data.numInputs = 1;
    data.numOutputs = 1;
    data.inputs = &mut src;
    data.outputs = &mut dst;
    data.numSamples = N as i32;
    data.symbolicSampleSize = code;
    // SAFETY: All local data including both in-place stereo arrays remains
    // valid for N samples through deactivation.
    unsafe {
        ensure!(processor.setupProcessing(&mut setup) == kResultOk);
        ensure!(component.setActive(1) == kResultOk);
        ensure!(processor.getLatencySamples() == delay);
        ensure!(processor.setProcessing(1) == kResultOk);
        ensure!(processor.process(&mut data) == kResultOk);
        ensure!(processor.setProcessing(0) == kResultOk);
        ensure!(component.setActive(0) == kResultOk);
    }
    let changes = automation::timeline();
    if double {
        crate::reference::automated(&reference, f64_samples, &changes)
    } else {
        crate::reference::automated(&reference, f32_samples, &changes)
    }
}
