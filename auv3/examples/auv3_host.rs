//! Exercise the registered AUv3 controller and AudioToolbox's actual public render block.
#[cfg(target_os = "macos")]
#[path = "../../validation/src/input.rs"]
mod input;
#[cfg(target_os = "macos")]
#[path = "auv3_host/latency.rs"]
mod latency;

#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Host the AUv3 controller in AppKit")]
fn main() -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use objc2::{MainThreadMarker, MainThreadOnly, msg_send, rc::Retained};
    use objc2_app_kit::{NSApplication, NSBackingStoreType, NSWindow, NSWindowStyleMask};
    use objc2_audio_toolbox::{AUAudioUnitFactory, AudioComponentDescription};
    use objc2_core_audio_kit::AUViewController;
    use objc2_foundation::{NSDate, NSPoint, NSRect, NSRunLoop, NSSize};
    use objc2_quartz_core::CALayer;

    let main = MainThreadMarker::new().context("main thread")?;
    let app = NSApplication::sharedApplication(main);
    app.finishLaunching();
    let class = rs_consolidated_auv3::register();
    // SAFETY: Principal class inherits AUViewController, and new returns a retained instance.
    let controller: Retained<AUViewController> = unsafe { msg_send![class, new] };
    let desc = AudioComponentDescription {
        componentType: u32::from_be_bytes(*b"aufx"),
        componentSubType: u32::from_be_bytes(
            *rs_consolidated_catalog::AUV3_SUBTYPE
                .as_bytes()
                .as_array()
                .context("subtype")?,
        ),
        componentManufacturer: u32::from_be_bytes(
            *rs_consolidated_catalog::AU_MANUFACTURER
                .as_bytes()
                .as_array()
                .context("manufacturer")?,
        ),
        componentFlags: 0,
        componentFlagsMask: 0,
    };
    // SAFETY: The registered principal class conforms to AUAudioUnitFactory.
    let factory = unsafe {
        &*(std::ptr::from_ref(&*controller)
            .cast::<objc2::runtime::ProtocolObject<dyn AUAudioUnitFactory>>())
    };
    // SAFETY: Invoke the factory once and keep both objects alive.
    let unit = unsafe { factory.createAudioUnitWithComponentDescription_error(desc) }
        .map_err(|e| anyhow::anyhow!("AUv3 creation {e:?}"))?;
    // SAFETY: The factory returned an initialized unit. The capability array
    // contains input and output channel counts in consecutive pairs.
    let channels = unsafe { unit.channelCapabilities() }.context("missing channel capabilities")?;
    ensure!(channels.count() == 6);
    for (i, x) in [2, 2, 1, 2, 1, 1].into_iter().enumerate() {
        ensure!(channels.objectAtIndex(i).intValue() == x);
    }
    // SAFETY: This factory owns every preset and tree. We keep the AU alive
    // while querying it and setting the preset through the public API.
    unsafe {
        let factory = unit.factoryPresets().context("missing presets")?;
        ensure!(factory.count() == rs_consolidated_catalog::entries().len());
        let select = |name: &str| -> anyhow::Result<()> {
            let entry = rs_consolidated_catalog::find(name).context("effect")?;
            let preset = factory.objectAtIndex(entry.index());
            ensure!(preset.name().to_string() == name);
            unit.setCurrentPreset(Some(&preset));
            ensure!(unit.currentPreset().context("preset")?.number() == preset.number());
            Ok(())
        };
        select("Madoggy")?;
        latency::check(&unit)?;
        select("ConsoleXPre")?;
        let tree = unit.parameterTree().context("no parameter tree")?;
        let fader = tree
            .parameterWithAddress(36)
            .context("last console control")?;
        ensure!(fader.displayName().to_string() == "Fader");
        fader.setValue(0.271);
        ensure!(fader.value() == 0.271);
        let saved = unit.fullStateForDocument().context("document")?;
        select("PurestGain")?;
        let gain = unit
            .parameterTree()
            .context("gain tree")?
            .parameterWithAddress(0)
            .context("gain")?;
        let normalized = gain.valueFromString(&objc2_foundation::NSString::from_str("-6 dB"));
        ensure!(
            normalized == 0.425 && gain.stringFromValue(&normalized).to_string().contains("-6")
        );
        unit.setFullStateForDocument(Some(&saved));
        ensure!(
            unit.currentPreset()
                .context("restored preset")?
                .name()
                .to_string()
                == "ConsoleXPre"
        );
        ensure!(
            unit.parameterTree()
                .context("restored tree")?
                .parameterWithAddress(36)
                .context("fader")?
                .value()
                == 0.271
        );
        // Hosts can retain controls from the previous tree during recall.
        fader.setValue(0.99);
        let live = unit.parameterTree().context("restored tree")?;
        ensure!(live.parameterWithAddress(36).context("live fader")?.value() == 0.271);
        let after = unit.fullState().context("live state")?;
        ensure!(
            saved == after,
            "an expired parameter changed the restored state"
        );
        let malformed = objc2_foundation::NSDictionary::new();
        unit.setFullState(Some(&malformed));
        ensure!(unit.fullState().context("state after malformed load")? == saved);
        let mut ids = std::collections::BTreeSet::new();
        for entry in rs_consolidated_catalog::entries() {
            use rs_consolidated::Parameters;
            select(entry.metadata.name)?;
            let preset = unit.currentPreset().context("preset number")?;
            ensure!(preset.number() >= 0 && ids.insert(preset.number()));
            let tree = unit.parameterTree().context("factory tree")?;
            ensure!(tree.allParameters().count() == entry.metadata.params.len() + 4);
            for i in 0..rs_consolidated::COUNT {
                let Some(label) = entry.label(i) else {
                    ensure!(tree.parameterWithAddress(i as u64).is_none());
                    continue;
                };
                let p = tree
                    .parameterWithAddress(i as u64)
                    .context("factory control")?;
                ensure!(p.displayName().to_string() == label);
                ensure!(
                    p.value() == entry.default_value(i),
                    "{} slot {i}",
                    entry.metadata.name
                );
            }
        }
        check_downloads(&unit)?;
        select("Galactic")?;
    }
    if std::env::args().any(|arg| arg == "--headless") {
        for &rate in input::RATES {
            check_layouts(&unit, rate)?;
        }
        println!("AUv3 factory, format and render checks passed.");
        return Ok(());
    }
    // SAFETY: The NSWindow is retained until the controller is released.
    let window = unsafe {
        let w = NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(main),
            NSRect::new(NSPoint::ZERO, NSSize::new(1200., 750.)),
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        );
        w.setReleasedWhenClosed(false);
        w
    };
    window.setContentViewController(Some(&controller));
    window.center();
    window.orderFrontRegardless();
    let run =
        || NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.2));
    run();
    let view = controller.view();
    let surface = view
        .subviews()
        .firstObject()
        .context("missing AUv3 editor")?;
    ensure!(CALayer::frame(&*surface.layer().context("missing Metal layer")?) == surface.bounds());
    // AppKit constrains the window to the controller's preferred size.
    // A window-only request can leave both views at the old dimensions.
    let requested = NSSize::new(992., 620.);
    controller.setPreferredContentSize(requested);
    window.setContentSize(requested);
    run();
    ensure!(
        view.bounds().size == requested,
        "requested {requested:?}, received {:?}",
        view.bounds().size
    );
    ensure!(surface.frame() == view.bounds(), "AUv3 view did not resize");
    ensure!(CALayer::frame(&*surface.layer().context("missing Metal layer")?) == surface.bounds());

    for &rate in input::RATES {
        check_layouts(&unit, rate)?;
    }
    run();
    window.setContentViewController(None);
    window.close();
    println!(
        "AUv3 controller, editor, resize and public render block passed at {} rates (planar f32).",
        input::RATES.len()
    );
    Ok(())
}

#[cfg(target_os = "macos")]
fn check_layouts(unit: &objc2_audio_toolbox::AUAudioUnit, rate: f64) -> anyhow::Result<()> {
    use rs_consolidated::Layout;
    for layout in [Layout::Stereo, Layout::MonoToStereo, Layout::Mono] {
        check(unit, rate, layout)?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "Run AudioToolbox render and resource checks")]
fn check(
    unit: &objc2_audio_toolbox::AUAudioUnit,
    rate: f64,
    layout: rs_consolidated::Layout,
) -> anyhow::Result<()> {
    use airwindows_dsp::Precision;
    use anyhow::{Context, ensure};
    use block2::RcBlock;
    use input::N;
    use rs_consolidated::{BYPASS, OUTPUT, Sample, Session, UNITY};
    let (ins, outs) = (layout.inputs(), layout.outputs());
    let reference = Session::default();
    let latency = reference.activate(rate, layout).context("clock")?;
    use objc2::{AnyThread, msg_send, rc::Retained};
    use objc2_audio_toolbox::AudioUnitRenderActionFlags as Flags;
    use objc2_avf_audio::AVAudioFormat;
    use objc2_core_audio_types::{
        AudioBuffer, AudioBufferList, AudioTimeStamp, AudioTimeStampFlags,
    };
    use objc2_foundation::NSError;
    use std::ptr::{NonNull, null_mut};

    let samples = input::samples().map(|ch| ch.map(|v| v as f32));
    // SAFETY: Change bus formats before allocating resources. AVAudioFormat is a
    // cross-framework type, so the bindings omit the bus setter.
    unsafe {
        let tree = unit.parameterTree().context("Galactic tree")?;
        tree.parameterWithAddress(OUTPUT as u64)
            .context("output trim")?
            .setValue(UNITY);
        for (buses, count) in [(unit.inputBusses(), ins), (unit.outputBusses(), outs)] {
            let fmt = AVAudioFormat::initStandardFormatWithSampleRate_channels(
                AVAudioFormat::alloc(),
                rate,
                count as u32,
            )
            .context("creating format")?;

            let bus = buses.objectAtIndexedSubscript(0);
            let result: Result<(), Retained<NSError>> =
                msg_send![&*bus, setFormat: &*fmt, error: _];
            result.map_err(|e| anyhow::anyhow!("setting {rate} Hz format: {e:?}"))?;
        }
    }
    let bytes = (N * size_of::<f32>()) as u32;
    #[repr(C)]
    struct Stereo {
        count: u32,
        buffers: [AudioBuffer; 2],
    }
    let pull = RcBlock::new(
        move |_: NonNull<Flags>,
              time: NonNull<AudioTimeStamp>,
              n: u32,
              _: isize,
              data: NonNull<AudioBufferList>| {
            // SAFETY: The unit lends a two-plane stack list, with one or both inputs enabled.
            let list = unsafe { data.cast::<Stereo>().as_mut() };
            if n as usize != N || list.count != ins as u32 {
                return -50;
            }
            // Exercise both normal and crossed planes with loaned buffers,
            // host buffers and bypass. The logical stereo pair stays the same.
            // SAFETY: The host below sets a valid sample time for every pull.
            if ins == 2 && unsafe { time.as_ref().mSampleTime } >= (4 * N) as f64 {
                list.buffers.swap(0, 1);
            }
            for (buffer, src) in list.buffers[..ins].iter_mut().zip(&samples) {
                if buffer.mData.is_null() || buffer.mDataByteSize < bytes {
                    return -50;
                }
                // SAFETY: The destination is writable for N samples on this synchronous pull.
                unsafe {
                    buffer
                        .mData
                        .cast::<f32>()
                        .copy_from_nonoverlapping(src.as_ptr(), N);
                }
            }
            0_i32
        },
    );
    // SAFETY: Keep the unit, storage and input block alive during synchronous
    // calls to the framework's public render block. Release after the last call.
    unsafe {
        unit.setMaximumFramesToRender(N as u32);
        unit.allocateRenderResourcesAndReturnError()
            .map_err(|e| anyhow::anyhow!("allocation {rate} Hz: {e:?}"))?;
        ensure!((unit.latency() - f64::from(latency) / rate).abs() < 1e-10);
        let schedule = unit
            .scheduleParameterBlock()
            .as_ref()
            .context("schedule block")?;
        let render = unit
            .renderBlock()
            .as_ref()
            .context("no public render block")?;
        let mut flags = Flags::empty();
        let mut time: AudioTimeStamp = std::mem::zeroed();
        time.mFlags = AudioTimeStampFlags::SampleTimeValid;
        for i in 0..8 {
            unit.setShouldBypassEffect(i >= 6);
            reference.set(BYPASS, f32::from(i >= 6));
            time.mSampleTime = (i * N) as f64;
            // A stepped trim and an eight-sample ramp across two callbacks.
            if i == 1 {
                schedule.call(((N + 23) as i64, 0, OUTPUT as u64, 0.25));
            }
            if i == 2 {
                schedule.call(((3 * N - 4) as i64, 8, OUTPUT as u64, 0.75));
            }

            let mut dest = [[0_f32; N]; 2];
            let mut buffers = Stereo {
                count: outs as u32,
                buffers: dest.each_mut().map(|b| AudioBuffer {
                    mNumberChannels: 1,
                    mDataByteSize: bytes,
                    mData: if i % 2 == 0 {
                        null_mut()
                    } else {
                        b.as_mut_ptr().cast()
                    },
                }),
            };
            let mut status = -1;
            let allocations = allocation_counter::measure(|| {
                status = render.call((
                    NonNull::from(&mut flags),
                    NonNull::from(&mut time),
                    N as u32,
                    0,
                    NonNull::from(&mut buffers).cast(),
                    RcBlock::as_ptr(&pull),
                ));
            });
            ensure!(status == 0, "AUv3 render failed with {status}");
            ensure!(
                allocations.count_total == 0 && allocations.count_current == 0,
                "Rust allocation during AUv3 render"
            );
            let [mut l, mut r] = samples.map(|channel| channel.map(Sample::input));
            let mut changes = Vec::new();
            if i == 1 {
                changes.push((23, OUTPUT, 0.25));
            }
            if i == 2 || i == 3 {
                for j in 1..=8 {
                    let time = 3 * N - 4 + j;
                    if time / N == i {
                        changes.push((time % N, OUTPUT, 0.25 + j as f32 / 16.));
                    }
                }
            }
            reference.block().context("reference")?.automate(
                Precision::Single,
                &mut l,
                &mut r,
                changes,
            );
            for (b, expected) in buffers.buffers[..outs].iter().zip([&l, &r]) {
                ensure!(!b.mData.is_null() && b.mDataByteSize == bytes);
                let output = std::slice::from_raw_parts(b.mData.cast::<f32>(), N);
                if let Some((j, &x)) = output
                    .iter()
                    .enumerate()
                    .find(|(j, x)| x.to_bits() != f32::output(expected[*j]).to_bits())
                {
                    anyhow::bail!(
                        "{layout:?} at {rate} Hz block {i} frame {j} returned {x}, expected {}",
                        expected[j]
                    );
                }
            }
        }
        unit.setShouldBypassEffect(false);
        unit.reset();
        unit.deallocateRenderResources();
    }
    Ok(())
}

#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "Read the published property lists and check AUv3 recall"
)]
fn check_downloads(unit: &objc2_audio_toolbox::AUAudioUnit) -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use objc2::runtime::AnyObject;
    use objc2_foundation::{
        NSData, NSDictionary, NSPropertyListReadOptions, NSPropertyListSerialization, NSString,
    };
    let files =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../site/public/presets/auv3");
    let mut count = 0;
    let data_key = NSString::from_str("data");
    for file in std::fs::read_dir(files)? {
        let path = file?.path();
        if path.extension().is_none_or(|ext| ext != "aupreset") {
            continue;
        }
        let data = NSData::with_bytes(&std::fs::read(&path)?);
        // SAFETY: Foundation borrows data for this parse. We do not ask for a format result.
        let plist = unsafe {
            NSPropertyListSerialization::propertyListWithData_options_format_error(
                &data,
                NSPropertyListReadOptions::empty(),
                std::ptr::null_mut(),
            )
        }
        .map_err(|e| anyhow::anyhow!("preset {path:?} {e:?}"))?;
        let dict = plist
            .downcast::<NSDictionary>()
            .ok()
            .context("preset dictionary")?;
        // SAFETY: The checked-in plist has string keys and NSObject values. The AU
        // setter validates the fourcc fields and the full payload before committing.
        unsafe {
            let dict: &NSDictionary<NSString, AnyObject> = dict.cast_unchecked();
            unit.setFullState(Some(dict));
            let current = unit.currentPreset().context("loaded preset")?.name();
            ensure!(
                path.file_name().and_then(|x| x.to_str())
                    == Some(&*format!("rs{current}-AUv3.aupreset"))
            );
            let loaded = unit.fullState().context("loaded state")?;
            let data = |d: &NSDictionary<NSString, AnyObject>| {
                d.objectForKey(&data_key)?.downcast::<NSData>().ok()
            };
            ensure!(
                data(&loaded).context("loaded payload")?
                    == data(dict).context("expected payload")?
            );
        }
        count += 1;
    }
    ensure!(count == 8);
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {}
