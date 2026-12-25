//! One CLAP identity and one selectable processor per instance. Clack
//! owns the ABI. The engine and the editor share normalized control slots.
mod audio;
mod controls;
mod edits;
mod gui;
mod ports;

use clack_extensions::{
    audio_ports::PluginAudioPorts,
    audio_ports_config::PluginAudioPortsConfig,
    gui::PluginGui,
    latency::{PluginLatency, PluginLatencyImpl},
    params::{HostParams, ParamRescanFlags, PluginParams},
    state::{HostState, PluginState, PluginStateImpl},
};
use clack_plugin::{
    plugin::features,
    prelude::*,
    stream::{InputStream, OutputStream},
};
use rs_consolidated::{Layout, STATE_SIZE, Session};
use rs_consolidated_product::{ID, NAME, VENDOR};
use std::{
    cell::Cell,
    io::{Read, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

struct Consolidated;
struct Shared {
    session: Session,
    edits: Arc<edits::Edits>,
    // Main-thread state changes and audio-thread automation may observe the
    // same delay transition. Request just one restart per activation.
    restarting: AtomicBool,
}
impl PluginShared<'_> for Shared {}
struct Main<'a> {
    host: HostMainThreadHandle<'a>,
    shared: &'a Shared,
    layout: Cell<Layout>,
    latency: Cell<u32>,
    setup: Cell<Option<usize>>,
    active: Cell<bool>,
    gui: gui::Gui,
}
impl Main<'_> {
    fn refresh(&self) {
        let s = &self.shared.session;
        let setup = s.entry().metadata.setup_parameter();
        let changed = self.setup.get() != setup;
        let restart = self.active.get() && (s.latency() != self.latency.get() || changed);
        let flags = if changed && !self.active.get() {
            self.setup.set(setup);
            ParamRescanFlags::ALL
        } else {
            ParamRescanFlags::VALUES | ParamRescanFlags::INFO | ParamRescanFlags::TEXT
        };
        if let Some(params) = self.host.get_extension::<HostParams>() {
            params.rescan(&self.host, flags);
        }
        if restart && !self.shared.restarting.swap(true, Relaxed) {
            self.host.request_restart();
        }
    }
}
impl<'a> PluginMainThread<'a, Shared> for Main<'a> {
    fn on_main_thread(&self) {
        if self.gui.changed.take() {
            self.refresh();
            if let Some(state) = self.host.get_extension::<HostState>() {
                state.mark_dirty(&self.host);
            }
        }
    }
}
impl Plugin for Consolidated {
    type Shared<'a> = Shared;
    type MainThread<'a> = Main<'a>;
    type AudioProcessor<'a> = audio::Processor<'a>;
    fn declare_extensions(builder: &mut PluginExtensions<'_, Self>, _: Option<&Shared>) {
        builder
            .register::<PluginAudioPorts>()
            .register::<PluginAudioPortsConfig>()
            .register::<PluginParams>()
            .register::<PluginState>()
            .register::<PluginLatency>()
            .register::<PluginGui>();
        #[cfg(target_os = "linux")]
        builder.register::<clack_extensions::timer::PluginTimer>();
    }
}
impl DefaultPluginFactory for Consolidated {
    fn get_descriptor() -> PluginDescriptor {
        PluginDescriptor::new(ID, NAME)
            .with_vendor(VENDOR)
            .with_version(env!("CARGO_PKG_VERSION_MAJOR"))
            .with_url(env!("CARGO_PKG_REPOSITORY"))
            .with_features([features::AUDIO_EFFECT, features::STEREO, features::MONO])
    }
    fn new_shared(_: HostSharedHandle<'_>) -> Result<Shared, PluginError> {
        let session = rs_consolidated_editor::session();
        Ok(Shared {
            edits: Arc::new(edits::Edits::new(session.clone())),
            session,
            restarting: AtomicBool::new(false),
        })
    }
    fn new_main_thread<'a>(
        host: HostMainThreadHandle<'a>,
        shared: &'a Shared,
    ) -> Result<Main<'a>, PluginError> {
        Ok(Main {
            host,
            shared,
            layout: Cell::default(),
            latency: Cell::new(shared.session.latency()),
            setup: Cell::new(shared.session.entry().metadata.setup_parameter()),
            active: Cell::new(false),
            gui: gui::Gui::default(),
        })
    }
}
impl PluginLatencyImpl for Main<'_> {
    fn get(&self) -> u32 {
        self.latency.get()
    }
}
impl PluginStateImpl for Main<'_> {
    fn save(&self, out: &mut OutputStream<'_>) -> Result<(), PluginError> {
        out.write_all(&self.shared.session.state())?;
        Ok(())
    }
    fn load(&self, input: &mut InputStream<'_>) -> Result<(), PluginError> {
        let mut bytes = [0; STATE_SIZE];
        input.read_exact(&mut bytes)?;
        self.shared
            .session
            .restore(&bytes)
            .ok_or(PluginError::Message("invalid Consolidated state"))?;
        self.restore_size(self.shared.session.size());
        self.refresh();
        if self.shared.edits.has_open_gesture() {
            if let Some(params) = self.host.get_extension::<HostParams>() {
                params.request_flush(&self.host);
            } else {
                self.host.request_process();
            }
        }
        Ok(())
    }
}
clack_export_entry!(SinglePluginEntry::<Consolidated>);
