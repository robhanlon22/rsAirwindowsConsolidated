//! Preallocate both planes. Capture both inputs before writing any host output.
use crate::{Main, Shared, controls::changes};
use airwindows_dsp::Precision;
use clack_extensions::{latency::HostLatency, params::PluginAudioProcessorParams};
use clack_plugin::{
    prelude::*,
    process::{ConstantMask, audio::PairedChannels},
};
use rs_consolidated::{Layout, MAX_FRAMES, Sample};
use std::fmt;

const INVALID_PORTS: PluginError =
    PluginError::Message("expected negotiated input and output ports at a common precision");

/// Per-instance memory, reserved once on the main thread.
pub(super) struct Processor<'a> {
    host: HostAudioProcessorHandle<'a>,
    shared: &'a Shared,
    layout: Layout,
    latency: u32,
    left: Vec<f64>,
    right: Vec<f64>,
    failed: bool,
}

impl fmt::Debug for Processor<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Processor")
            .field("name", &self.shared.session.entry().metadata.name)
            .field("rate", &self.shared.session.rate())
            .finish_non_exhaustive()
    }
}

impl<'a> PluginAudioProcessor<'a, Shared, Main<'a>> for Processor<'a> {
    fn activate(
        host: HostAudioProcessorHandle<'a>,
        main: &Main<'a>,
        shared: &'a Shared,
        config: PluginAudioConfiguration,
    ) -> Result<Self, PluginError> {
        let rate = config.sample_rate;
        let frames = config.max_frames_count as usize;
        if !(1..=MAX_FRAMES).contains(&frames)
            || !(1..=config.max_frames_count).contains(&config.min_frames_count)
        {
            return Err(PluginError::Message("invalid CLAP block size"));
        }
        let layout = main.layout.get();
        let latency = shared
            .session
            .activate(rate, layout)
            .ok_or(PluginError::Message("invalid sample rate"))?;
        let processor = Self {
            host,
            shared,
            layout,
            latency,
            left: vec![0.; frames],
            right: vec![0.; frames],
            failed: false,
        };
        shared
            .restarting
            .store(false, std::sync::atomic::Ordering::Relaxed);
        main.active.set(true);
        if main.latency.replace(latency) != latency
            && let Some(extension) = main.host.get_extension::<HostLatency>()
        {
            extension.changed(&main.host);
        }
        Ok(processor)
    }

    fn deactivate(self, main: &Main<'a>) {
        main.active.set(false);
        if main.setup.get() != self.shared.session.entry().metadata.setup_parameter() {
            main.refresh();
        }
    }

    fn reset(&mut self) {
        self.failed = true;
        if let Some(mut block) = self.shared.session.block() {
            block.reset();
        }
        self.failed = false;
    }

    fn process(
        &mut self,
        _: Process<'_>,
        mut audio: Audio<'_>,
        events: Events<'_>,
    ) -> Result<ProcessStatus, PluginError> {
        if self.failed || audio.frames_count() as usize > self.left.len() {
            return Err(PluginError::Message(
                "CLAP processor needs reset or reconfiguration",
            ));
        }
        if audio.frames_count() == 0 {
            self.flush(events.input, events.output);
            return Ok(ProcessStatus::Continue);
        }
        if audio.input_port_count() != 1 || audio.output_port_count() != 1 {
            return Err(INVALID_PORTS);
        }
        let mut ports = audio.port_pair(0).ok_or(INVALID_PORTS)?;
        ports
            .output()
            .ok_or(INVALID_PORTS)?
            .set_constant_mask(ConstantMask::from_bits(0));
        match ports.channels().map_err(|_| INVALID_PORTS)? {
            SampleType::F32(channels) => self.transfer(channels, events.input, events.output)?,
            SampleType::F64(channels) => self.transfer(channels, events.input, events.output)?,
            SampleType::Both(..) => return Err(INVALID_PORTS),
        }
        // Tails and generators can remain audible with silent input.
        Ok(ProcessStatus::Continue)
    }
}

impl PluginAudioProcessorParams for Processor<'_> {
    fn flush(&mut self, input: &InputEvents<'_>, output: &mut OutputEvents<'_>) {
        if let Some(mut block) = self.shared.session.block() {
            block.automate(Precision::Double, &mut [], &mut [], changes(input));
        }
        self.shared.edits.flush(output);
        self.check_latency();
    }
}

impl Processor<'_> {
    fn check_latency(&mut self) {
        if self.latency != self.shared.session.latency()
            && !self
                .shared
                .restarting
                .swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            self.host.request_restart();
        }
    }
    fn transfer<S: Sample>(
        &mut self,
        mut channels: PairedChannels<'_, S>,
        events: &InputEvents<'_>,
        output: &mut OutputEvents<'_>,
    ) -> Result<(), PluginError> {
        if channels.input_channel_count() != self.layout.inputs()
            || channels.output_channel_count() != self.layout.outputs()
        {
            return Err(INVALID_PORTS);
        }
        let frames = channels.frames_count() as usize;
        let left = capture(
            channels.channel_pair(0).ok_or(INVALID_PORTS)?,
            &mut self.left,
        )?;
        let right = match self.layout {
            Layout::Mono => None,
            Layout::MonoToStereo => match channels.channel_pair(1) {
                Some(ChannelPair::OutputOnly(out)) => Some(out),
                _ => return Err(INVALID_PORTS),
            },
            Layout::Stereo => Some(capture(
                channels.channel_pair(1).ok_or(INVALID_PORTS)?,
                &mut self.right,
            )?),
        };
        self.failed = true;
        let mut block = self.shared.session.block().ok_or(INVALID_PORTS)?;
        block.hold_latency();
        self.shared.edits.flush(output);
        let precision = if S::SINGLE {
            Precision::Single
        } else {
            Precision::Double
        };
        block.automate(
            precision,
            &mut self.left[..frames],
            &mut self.right[..frames],
            changes(events),
        );
        drop(block);
        self.failed = false;
        self.check_latency();
        for (out, plane) in [(Some(left), &self.left), (right, &self.right)] {
            if let Some(out) = out {
                for (sample, &x) in out.iter_mut().zip(plane) {
                    *sample = S::output(x);
                }
            }
        }
        Ok(())
    }
}
fn capture<'a, S: Sample>(
    pair: ChannelPair<'a, S>,
    buffer: &mut [f64],
) -> Result<&'a mut [S], PluginError> {
    let (input, output) = match pair {
        ChannelPair::InputOutput(input, output) => (Some(input), output),
        ChannelPair::InPlace(samples) => (None, samples),
        _ => return Err(INVALID_PORTS),
    };
    for (slot, x) in buffer.iter_mut().zip(input.unwrap_or(output).iter()) {
        *slot = x.input();
    }
    Ok(output)
}
