//! The mono-in, stereo-out configuration cannot be paired in place.
use crate::Main;
use clack_extensions::{
    audio_ports::{
        AudioPortFlags, AudioPortInfo, AudioPortInfoWriter, AudioPortType, PluginAudioPortsImpl,
    },
    audio_ports_config::{
        AudioPortConfigWriter, AudioPortsConfiguration, MainPortInfo, PluginAudioPortsConfigImpl,
    },
};
use clack_plugin::prelude::*;
use rs_consolidated::Layout;

const CONFIGS: [(Layout, &[u8]); 3] = [
    (Layout::Stereo, b"Stereo"),
    (Layout::Mono, b"Mono"),
    (Layout::MonoToStereo, b"Mono to Stereo"),
];
fn port(n: usize) -> MainPortInfo<'static> {
    MainPortInfo {
        channel_count: n as u32,
        port_type: Some(if n == 1 {
            AudioPortType::MONO
        } else {
            AudioPortType::STEREO
        }),
    }
}
impl PluginAudioPortsConfigImpl for Main<'_> {
    fn count(&self) -> u32 {
        CONFIGS.len() as u32
    }
    fn get(&self, index: u32, writer: &mut AudioPortConfigWriter<'_>) {
        if let Some(&(layout, name)) = CONFIGS.get(index as usize) {
            writer.write(&AudioPortsConfiguration {
                id: ClapId::new(index),
                name,
                input_port_count: 1,
                output_port_count: 1,
                main_input: Some(port(layout.inputs())),
                main_output: Some(port(layout.outputs())),
            });
        }
    }
    fn select(&self, id: ClapId) -> Result<(), PluginError> {
        let Some(&(layout, _)) = CONFIGS
            .get(id.get() as usize)
            .filter(|_| !self.active.get())
        else {
            return Err(PluginError::Message("invalid CLAP port configuration"));
        };
        self.layout.set(layout);
        Ok(())
    }
}
impl PluginAudioPortsImpl for Main<'_> {
    fn count(&self, _: bool) -> u32 {
        1
    }
    fn get(&self, index: u32, input: bool, writer: &mut AudioPortInfoWriter<'_>) {
        if index != 0 {
            return;
        }
        let layout = self.layout.get();
        let p = port(if input {
            layout.inputs()
        } else {
            layout.outputs()
        });
        writer.set(&AudioPortInfo {
            id: ClapId::new(0),
            name: if input { b"Input" } else { b"Output" },
            channel_count: p.channel_count,
            flags: AudioPortFlags::IS_MAIN
                | AudioPortFlags::SUPPORTS_64BITS
                | AudioPortFlags::REQUIRES_COMMON_SAMPLE_SIZE,
            port_type: p.port_type,
            in_place_pair: (layout != Layout::MonoToStereo).then_some(ClapId::new(0)),
        });
    }
}
