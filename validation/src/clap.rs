//! CLAP descriptor, extensions, state streams, effect output, and editor lifecycle.
use crate::reference;
use crate::{N, RATES, samples};
use airwindows_host_kit::ClapTimers;
use anyhow::{Context, Result, ensure};
use clack_extensions::{
    audio_ports::{AudioPortFlags, AudioPortInfoBuffer, AudioPortType, PluginAudioPorts},
    audio_ports_config::{AudioPortsConfigBuffer, PluginAudioPortsConfig},
    gui::{AspectRatioStrategy, GuiSize, PluginGui},
    latency::PluginLatency,
    params::{ParamInfoBuffer, ParamInfoFlags, PluginParams},
    state::PluginState,
    timer::{HostTimer, PluginTimer},
};
use clack_host::{events::event_types::ParamValueEvent, prelude::*};
use rs_consolidated::{BYPASS, COUNT, EditorSize, Layout, MONO, OUTPUT, Session, UNITY};
use rs_consolidated_product::{ID, NAME, VENDOR};
use std::{
    path::Path,
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
};

struct Host;
#[derive(Default)]
struct Requests(AtomicUsize);
impl SharedHandler<'_> for Requests {
    fn request_restart(&self) {
        self.0.fetch_add(1, Relaxed);
    }
    fn request_process(&self) {}
    fn request_callback(&self) {}
}

impl HostHandlers for Host {
    type Shared<'a> = Requests;
    type MainThread<'a> = ClapTimers;
    fn declare_extensions(builder: &mut HostExtensions<'_, Self>, _: &Requests) {
        builder.register::<HostTimer>();
    }
    type AudioProcessor<'a> = ();
}

pub(super) fn check(path: &Path, gui: bool) -> Result<()> {
    // SAFETY: Load only this workspace's locally built CLAP binary. Clack
    // retains the library until the last plug-in instance is destroyed.
    let entry = unsafe { PluginEntry::load(path) }?;
    #[cfg(windows)]
    airwindows_host_kit::verify_mapping(path, true)?;
    let factory = entry.get_plugin_factory().context("missing CLAP factory")?;
    let mut descriptors = factory.plugin_descriptors();
    let plugin = descriptors.next().context("missing CLAP descriptor")?;
    ensure!(descriptors.next().is_none());
    let id = plugin.id().context("no ID")?;
    ensure!(id.to_str()? == ID && plugin.name().context("no name")?.to_str()? == NAME);
    ensure!(plugin.vendor().context("no vendor")?.to_str()? == VENDOR);
    ensure!(plugin.version().context("no version")?.to_str()? == env!("CARGO_PKG_VERSION_MAJOR"));
    let info = HostInfo::new(
        "rsAirwindowsConsolidated verification",
        VENDOR,
        env!("CARGO_PKG_REPOSITORY"),
        "1",
    )?;
    let timers = ClapTimers::default();
    let mut instance = PluginInstance::<Host>::new(
        |()| Requests::default(),
        |_| timers.clone(),
        &entry,
        id,
        &info,
    )?;
    {
        let handle = instance.plugin_handle();
        let ports = handle
            .get_extension::<PluginAudioPorts>()
            .context("missing audio ports")?;
        let mut buffer = AudioPortInfoBuffer::new();
        for input in [true, false] {
            ensure!(ports.count(&handle, input) == 1);
            let port = ports
                .get(&handle, 0, input, &mut buffer)
                .context("missing port")?;
            ensure!(port.channel_count == 2 && port.port_type == Some(AudioPortType::STEREO));
            ensure!(port.in_place_pair == Some(ClapId::new(0)));
            ensure!(
                port.flags
                    .contains(AudioPortFlags::IS_MAIN | AudioPortFlags::SUPPORTS_64BITS)
            );
        }
        let state = handle
            .get_extension::<PluginState>()
            .context("missing state")?;
        let session = Session::default();
        session.set_size(EditorSize {
            width: 960,
            height: 600,
        });
        let params = handle
            .get_extension::<PluginParams>()
            .context("missing controls")?;
        ensure!(params.count(&handle) == COUNT as u32);
        let mut buffer = ParamInfoBuffer::default();
        for entry in rs_consolidated::catalog::entries() {
            session.select(entry);
            let bytes = session.state();
            state.load(&handle, &mut bytes.as_slice())?;
            let mut saved = Vec::new();
            state.save(&handle, &mut saved)?;
            ensure!(saved == bytes, "CLAP state {}", entry.metadata.name);
            for i in 0..COUNT {
                let p = params
                    .get_info(&handle, i as u32, &mut buffer)
                    .context("missing parameter")?;
                ensure!(p.id == ClapId::new(i as u32));
                ensure!(p.flags.contains(ParamInfoFlags::IS_BYPASS) == (i == BYPASS));
                ensure!(params.get_value(&handle, p.id) == Some(f64::from(session.value(i))));
                if let Some(name) = rs_consolidated::Parameters::label(entry, i) {
                    ensure!(p.name == name.as_bytes());
                    ensure!(!p.flags.contains(ParamInfoFlags::IS_HIDDEN));
                } else {
                    ensure!(p.flags.contains(ParamInfoFlags::IS_HIDDEN));
                }
            }
        }
        session.select(rs_consolidated::catalog::GALACTIC);
        let bytes = session.state();
        state.load(&handle, &mut bytes.as_slice())?;
        eprintln!("CLAP rejection test. The next read deliberately supplies a truncated state.");
        ensure!(state.load(&handle, &mut &bytes[..12]).is_err());
        let editor = handle.get_extension::<PluginGui>().context("missing GUI")?;
        let api = editor.get_preferred_api(&handle).context("no window API")?;
        ensure!(editor.is_api_supported(&handle, api) && !api.is_floating);
        editor.create(&handle, api)?;
        timers.verify(true)?;
        let small = GuiSize {
            width: 960,
            height: 600,
        };
        ensure!(editor.can_resize(&handle) && editor.adjust_size(&handle, small) == Some(small));
        editor.set_size(&handle, small)?;
        let hints = editor.get_resize_hints(&handle).context("resize hints")?;
        ensure!(hints.can_resize_horizontally && hints.can_resize_vertically);
        ensure!(matches!(hints.strategy, AspectRatioStrategy::Disregard));
        #[cfg(not(target_os = "macos"))]
        {
            editor.set_size(
                &handle,
                GuiSize {
                    width: 1000,
                    height: 600,
                },
            )?;
            let scaled = GuiSize {
                width: 1250,
                height: 750,
            };
            for _ in 0..2 {
                editor.set_scale(&handle, 1.25)?;
                ensure!(editor.get_size(&handle) == Some(scaled));
            }
            // Destroying the native child does not discard the session's
            // retained physical dimensions or the scale applied to them.
            editor.destroy(&handle);
            timers.verify(false)?;
            editor.create(&handle, api)?;
            timers.verify(true)?;
            editor.set_scale(&handle, 1.25)?;
            ensure!(editor.get_size(&handle) == Some(scaled));
            editor.set_scale(&handle, 1.)?;
            ensure!(
                editor.get_size(&handle)
                    == Some(GuiSize {
                        width: 1000,
                        height: 600
                    })
            );
            editor.set_size(&handle, small)?;
        }
        let mut bytes = Vec::new();
        state.save(&handle, &mut bytes)?;
        ensure!(bytes.len() == rs_consolidated::STATE_SIZE);
        editor.set_size(
            &handle,
            GuiSize {
                width: 1200,
                height: 750,
            },
        )?;
        state.load(&handle, &mut bytes.as_slice())?;
        ensure!(editor.get_size(&handle) == Some(small));
        editor.destroy(&handle);
        timers.verify(false)?;
    }
    let mut buffer = AudioPortsConfigBuffer::new();
    for (config, layout, effect) in [
        (1, Layout::Mono, "BitShiftPan"),
        (2, Layout::MonoToStereo, "ConsoleX3"),
        #[cfg(feature = "plus")]
        (0, Layout::Stereo, "TexturePhase"),
        #[cfg(feature = "plus")]
        (0, Layout::Stereo, "TextureKalman"),
        #[cfg(feature = "plus")]
        (0, Layout::Stereo, "SpectralRuin"),
        (0, Layout::Stereo, "Galactic"),
    ] {
        let handle = instance.plugin_handle();
        let layouts = handle
            .get_extension::<PluginAudioPortsConfig>()
            .context("no port configurations")?;
        ensure!(layouts.count(&handle) == 3);
        let info = layouts
            .get(&handle, config, &mut buffer)
            .context("missing port arrangement")?;
        ensure!(info.main_input.context("no input")?.channel_count == layout.inputs() as u32);
        ensure!(info.main_output.context("no output")?.channel_count == layout.outputs() as u32);
        layouts.select(&handle, info.id)?;
        let entry = rs_consolidated::catalog::find(effect).context("missing test effect")?;
        let session = Session::new(entry);
        session.set_size(EditorSize {
            width: 960,
            height: 600,
        });
        if layout == Layout::Mono {
            session.set(1, 0.25);
            session.set(MONO, 1.);
        }
        #[cfg(feature = "plus")]
        if matches!(effect, "TexturePhase" | "TextureKalman") {
            // Neutral gains would only test the delay line.
            session.set(3, 0.25);
        } else if effect == "SpectralRuin" {
            session.set(0, 1.);
            session.set(5, 0.875);
        }
        let state = handle.get_extension::<PluginState>().context("no state")?;
        state.load(&handle, &mut session.state().as_slice())?;
        for &rate in RATES {
            process(&mut instance, rate, &session, layout)?;
        }
    }
    if gui {
        eprintln!("CLAP attaching the editor twice");
        let mut window = crate::parent_window()?;
        for (_pass, rate) in [(0, 44100.), (1, 192000.)] {
            let handle = instance.plugin_handle();
            let editor = handle.get_extension::<PluginGui>().context("missing GUI")?;
            let api = editor.get_preferred_api(&handle).context("no window API")?;
            editor.create(&handle, api)?;
            timers.verify(true)?;
            // SAFETY: Window and parent stay alive until after destroy.
            unsafe {
                editor.set_parent(&handle, window.clap())?;
            }
            editor.show(&handle)?;
            window.verify_child()?;
            for (width, height) in [(880, 550), (960, 600)] {
                let size = GuiSize { width, height };
                editor.set_size(&handle, size)?;
                ensure!(editor.get_size(&handle) == Some(size));
                window.resize_and_verify(width as u16, height as u16)?;
            }
            if let Some(id) = timers.active() {
                let timer = handle
                    .get_extension::<PluginTimer>()
                    .context("missing CLAP timer extension")?;
                timer.on_timer(&handle, id);
            }
            #[cfg(target_os = "linux")]
            let before = window.plot(crate::REDRAW)?;
            process(&mut instance, rate, &Session::default(), Layout::Stereo)?;
            #[cfg(target_os = "linux")]
            window.verify_update(crate::REDRAW, &before)?;
            #[cfg(target_os = "linux")]
            if crate::gesture::enabled() {
                if _pass == 0 {
                    drag(&mut instance, &window, &timers, Finish::Release)?;
                } else {
                    drag(&mut instance, &window, &timers, Finish::Blur)?;
                    drag(&mut instance, &window, &timers, Finish::Destroy)?;
                    timers.verify(false)?;
                    window.detached()?;
                    continue;
                }
            }
            let handle = instance.plugin_handle();
            let editor = handle.get_extension::<PluginGui>().context("missing GUI")?;
            editor.hide(&handle)?;
            editor.destroy(&handle);
            timers.verify(false)?;
            window.detached()?;
        }
    }
    host_clocks(&mut instance)?;
    println!(
        "CLAP passed all three layouts and automation at {} native rates in both precisions, plus converted clocks. Window checks {gui}",
        RATES.len()
    );
    Ok(())
}

#[cfg(target_os = "linux")]
enum Finish {
    Release,
    Blur,
    Destroy,
}

#[cfg(target_os = "linux")]
fn drag(
    instance: &mut PluginInstance<Host>,
    window: &crate::Window,
    timers: &ClapTimers,
    finish: Finish,
) -> Result<()> {
    use crate::gesture::{RAISED, REPLACE};
    use clack_host::events::{
        event_types::{ParamGestureBeginEvent, ParamGestureEndEvent},
        io::EventBuffer,
    };
    let mut handle = instance
        .inactive_plugin_handle()
        .context("CLAP still active")?;
    let timer = handle
        .get_extension::<PluginTimer>()
        .context("CLAP timer")?;
    let id = timers.active().context("no poll timer")?;
    let params = handle
        .get_extension::<PluginParams>()
        .context("CLAP parameters")?;
    let state = handle
        .get_extension::<PluginState>()
        .context("CLAP state")?;
    let mut initial = Vec::new();
    state.save(&handle, &mut initial)?;
    let control = ClapId::new(0);
    let before = params.get_value(&handle, control);
    let mut events = EventBuffer::new();
    let editor = handle.get_extension::<PluginGui>().context("missing GUI")?;
    let mut closed = false;
    let pass = usize::from(matches!(finish, Finish::Blur));
    window.drag(REPLACE, RAISED, pass, || {
        if !closed {
            timer.on_timer(&handle, id);
        }
        params.flush(&mut handle, &InputEvents::empty(), &mut events.as_output());
        let count = events.len() as usize;
        // Close while XTest still holds the mouse. The editor must finish
        // the gesture before returning, with no further timer callbacks.
        if count == 2 && matches!(finish, Finish::Destroy) && !closed {
            editor.destroy(&handle);
            closed = true;
        }
        (
            count,
            count > 0
                && events[count - 1]
                    .as_event::<ParamGestureEndEvent>()
                    .is_some(),
        )
    })?;
    ensure!(events.len() == 3, "expected one CLAP gesture");
    let begin = events[0]
        .as_event::<ParamGestureBeginEvent>()
        .context("gesture begin")?;
    let value = events[1]
        .as_event::<ParamValueEvent>()
        .context("gesture value")?;
    let end = events[2]
        .as_event::<ParamGestureEndEvent>()
        .context("gesture end")?;
    ensure!([begin.param_id(), value.param_id(), end.param_id()] == [Some(control); 3]);
    ensure!(
        before != Some(value.value()) && params.get_value(&handle, control) == Some(value.value())
    );
    state.load(&handle, &mut initial.as_slice())?;
    Ok(())
}

// Exercise the actual CLAP latency extension. A unity BitShiftGain should
// reproduce an in-band tone at the reported delay. The bypassed samples
// must be the original host samples, including content above the DSP band.
fn host_clocks(instance: &mut PluginInstance<Host>) -> Result<()> {
    let handle = instance.plugin_handle();
    let state = handle.get_extension::<PluginState>().context("no state")?;
    let effect =
        Session::new(rs_consolidated::catalog::find("BitShiftGain").context("missing effect")?);
    state.load(&handle, &mut effect.state().as_slice())?;
    let latency = handle
        .get_extension::<PluginLatency>()
        .context("no latency")?;
    for rate in [8_000., 768_000., 12_345.678, 384_000., 22_050., 48_000.] {
        let mut processor = instance
            .activate(
                |_, _| (),
                PluginAudioConfiguration {
                    sample_rate: rate,
                    min_frames_count: 1,
                    max_frames_count: N as u32,
                },
            )?
            .start_processing()
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let delay = latency.get(&instance.plugin_handle()) as usize;
        ensure!(
            delay < N / 3 && (delay == 0) == (rate == 48_000.),
            "{rate} Hz latency {delay}"
        );
        let mut signal = [1., -0.5].map(|gain| {
            (0..N)
                .map(|i| gain * (0.05 * i as f64).sin())
                .collect::<Vec<_>>()
        });
        let bypass = N - 129..N - 10;
        signal[0][bypass.start - delay + 1] += 0.125;
        let events = [(bypass.start, 1.), (bypass.end, 0.)].map(|(at, value)| {
            ParamValueEvent::new(
                at as u32,
                ClapId::new(BYPASS as u32),
                Pckn::match_all(),
                value,
            )
        });
        let actual = stereo_block(
            &mut processor,
            &mut signal,
            &InputEvents::from_buffer(&events),
        )?;
        for (input, output) in signal.iter().zip(actual) {
            ensure!(output.iter().all(|x| x.is_finite()));
            for i in (2 * delay)..(bypass.start - delay) {
                ensure!(
                    (output[i] - input[i - delay]).abs() < 0.0001,
                    "{rate} Hz alignment at {i}"
                );
            }
            for i in bypass.clone() {
                ensure!(output[i] == input[i - delay], "{rate} Hz bypass at {i}");
            }
        }
        ensure!(
            instance.access_shared_handler(|r| r.0.load(Relaxed)) == 0,
            "spurious CLAP restart"
        );
        instance.deactivate(processor.stop_processing());
    }
    Ok(())
}

fn process(
    instance: &mut PluginInstance<Host>,
    rate: f64,
    reference: &Session,
    layout: Layout,
) -> Result<()> {
    let mut processor = instance
        .activate(
            |_, _| (),
            PluginAudioConfiguration {
                sample_rate: rate,
                min_frames_count: 1,
                max_frames_count: N as u32,
            },
        )?
        .start_processing()
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    ensure!(instance.access_shared_handler(|r| r.0.load(Relaxed)) == 0);
    let handle = instance.plugin_handle();
    let latency = handle
        .get_extension::<PluginLatency>()
        .context("missing latency")?;
    let delay = reference.activate(rate, layout).context("bad rate")?;
    ensure!(latency.get(&handle) == delay);
    // Two writes at one offset, a sub-block bypass and an end-of-block reset.
    let changes = [
        (19, OUTPUT, 0.75),
        (19, OUTPUT, 0.43),
        (349, BYPASS, 1.),
        (743, BYPASS, 0.),
        (N - 1, OUTPUT, UNITY),
    ];
    let events = changes.map(|(time, i, x)| {
        ParamValueEvent::new(
            time as u32,
            ClapId::new(i as u32),
            Pckn::match_all(),
            x.into(),
        )
    });
    for double in [false, true] {
        let mut inputs = AudioPorts::with_capacity(2, 1);
        let mut outputs = AudioPorts::with_capacity(2, 1);
        let mut f64_input = samples(|x| x);
        let mut f32_input = samples(|x| x as f32);
        let mut f64_out = std::array::from_fn(|_| vec![f64::NAN; N]);
        let mut f32_out = std::array::from_fn(|_| vec![f32::NAN; N]);
        let (source, mut destination) = if double {
            let source = inputs.with_input_buffers([AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f64_input_only(
                    f64_input[..layout.inputs()]
                        .iter_mut()
                        .map(|c| InputChannel::variable(&mut c[..])),
                ),
            }]);
            let destination = outputs.with_output_buffers([AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f64_output_only(
                    f64_out[..layout.outputs()].iter_mut().map(|c| &mut c[..]),
                ),
            }]);
            (source, destination)
        } else {
            let source = inputs.with_input_buffers([AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_input_only(
                    f32_input[..layout.inputs()]
                        .iter_mut()
                        .map(|c| InputChannel::variable(&mut c[..])),
                ),
            }]);
            let destination = outputs.with_output_buffers([AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_output_only(
                    f32_out[..layout.outputs()].iter_mut().map(|c| &mut c[..]),
                ),
            }]);
            (source, destination)
        };
        processor.process(
            &source,
            &mut destination,
            &InputEvents::from_buffer(&events),
            &mut OutputEvents::void(),
            None,
            None,
        )?;
        if double {
            reference::automated(reference, f64_out, &changes)?;
        } else {
            reference::automated(reference, f32_out, &changes)?;
        }
    }
    if rate == 48_000. && layout == Layout::Stereo {
        // Exercise a latency increase from SpectralRuin as well as a drop
        // to zero from the delayed effects. Keep the old timing until restart.
        let immediate = reference.entry().metadata.name == "SpectralRuin";
        ensure!((delay == 0) == immediate && (delay as usize) < N);
        if immediate {
            // Reset the history and automate Restore to zero at the first sample.
            // The 375 Hz cosine must reproduce the original driven DFT even at high Link.
            processor.reset();
            let restore = ParamValueEvent::new(0, ClapId::new(4), Pckn::match_all(), 0.);
            let mut tone = [1., -0.5].map(|gain| {
                (0..N)
                    .map(|i| gain * (std::f64::consts::TAU * i as f64 / 128.).cos() / 1024.)
                    .collect()
            });
            let [left, right] = stereo_block(
                &mut processor,
                &mut tone,
                &InputEvents::from_buffer(&restore),
            )?;
            for (i, expected) in [(0, 64. / 1024.), (256, 2. / 256.)] {
                ensure!(
                    (left[i] - expected).abs() < 1e-7 && (right[i] + expected * 0.5).abs() < 1e-7,
                    "SpectralRuin driven DFT at frame {i}"
                );
            }
        }
        let state = handle.get_extension::<PluginState>().context("no state")?;
        let replacement = if immediate { "Galactic" } else { "PurestGain" };
        let other =
            Session::new(rs_consolidated::catalog::find(replacement).context("missing effect")?);
        state.load(&handle, &mut other.state().as_slice())?;
        ensure!(latency.get(&handle) == delay);
        let mut dry = samples(|x| x);
        let actual = stereo_block(&mut processor, &mut dry, &InputEvents::empty())?;
        for (input, output) in dry.iter().zip(actual) {
            let skip = delay as usize;
            ensure!(
                output[..skip].iter().all(|x| *x == 0.) && output[skip..] == input[..N - skip],
                "unaligned dry signal during host restart"
            );
        }
        ensure!(
            instance.access_shared_handler(|r| r.0.swap(0, Relaxed)) == 1,
            "expected exactly one host restart"
        );
        instance.deactivate(processor.stop_processing());
        let handle = instance.plugin_handle();
        state.load(&handle, &mut reference.state().as_slice())?;
    } else {
        instance.deactivate(processor.stop_processing());
    }
    Ok(())
}

fn stereo_block(
    processor: &mut StartedPluginAudioProcessor<Host>,
    signal: &mut [Vec<f64>; 2],
    events: &InputEvents<'_>,
) -> Result<[Vec<f64>; 2]> {
    let mut inputs = AudioPorts::with_capacity(2, 1);
    let mut outputs = AudioPorts::with_capacity(2, 1);
    let mut actual = [(); 2].map(|_| vec![f64::NAN; N]);
    let source = inputs.with_input_buffers([AudioPortBuffer {
        latency: 0,
        channels: AudioPortBufferType::f64_input_only(
            signal
                .iter_mut()
                .map(|c| InputChannel::variable(&mut c[..])),
        ),
    }]);
    let mut destination = outputs.with_output_buffers([AudioPortBuffer {
        latency: 0,
        channels: AudioPortBufferType::f64_output_only(actual.iter_mut().map(|c| &mut c[..])),
    }]);
    processor.process(
        &source,
        &mut destination,
        events,
        &mut OutputEvents::void(),
        None,
        None,
    )?;
    Ok(actual)
}
