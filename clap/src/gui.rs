//! CLAP child editor and UI-thread lifetime. Hosts without the GUI or
//! parameter extension can still use normal host-supplied controls.
use crate::Main;
use airwindows_clap_core::{Child, preferred_api, supports};
use airwindows_panel::Edit;
use clack_extensions::{
    gui::{AspectRatioStrategy, GuiConfiguration, GuiResizeHints, GuiSize, PluginGuiImpl, Window},
    params::HostParams,
};
use clack_plugin::prelude::*;
use rs_consolidated::EditorSize as Size;
use rs_consolidated_editor::{Change, Editor};
use std::{cell::Cell, rc::Rc, sync::Arc};

#[cfg(target_os = "linux")]
use clack_extensions::timer::{HostTimer, PluginTimerImpl, TimerId};

const INVALID: PluginError = PluginError::Message("Invalid CLAP editor configuration or lifecycle");

#[derive(Default)]
pub(super) struct Gui {
    child: Child<Size, Editor>,
    // The session retains the physical size after the child is destroyed.
    scale: Cell<Option<f64>>,
    lifetime: Rc<()>,
    pub(super) changed: Rc<Cell<bool>>,
}

impl Main<'_> {
    pub(super) fn restore_size(&self, size: Size) {
        if !self.gui.child.is_created() {
            return;
        }
        if !self.gui.child.is_attached() {
            let _ = self.gui.child.set_size(size);
        } else if let Some(host) = self.host.get_extension::<clack_extensions::gui::HostGui>() {
            let _ = host.request_resize(&self.host, size.width, size.height);
        }
    }

    fn supports_child(&self) -> bool {
        // X11 input is delivered on a dedicated event loop. Before offering
        // an editor, ensure we can deliver gestures on the host's UI thread.
        #[cfg(target_os = "linux")]
        {
            self.host.get_extension::<HostTimer>().is_some()
        }
        #[cfg(not(target_os = "linux"))]
        {
            true
        }
    }
}
impl PluginGuiImpl for Main<'_> {
    fn is_api_supported(&self, config: GuiConfiguration<'_>) -> bool {
        supports(config) && self.supports_child()
    }

    fn get_preferred_api(&self) -> Option<GuiConfiguration<'_>> {
        preferred_api().filter(|_| self.supports_child())
    }

    fn create(&self, config: GuiConfiguration<'_>) -> Result<(), PluginError> {
        if !self.is_api_supported(config) {
            return Err(INVALID);
        }
        let size = || Ok(self.shared.session.size());
        #[cfg(target_os = "linux")]
        {
            self.gui.child.create_with_timer(&self.host, size)
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.gui.child.create(size)
        }
    }

    fn destroy(&self) {
        #[cfg(target_os = "linux")]
        self.gui.child.destroy_with_timer(&self.host);
        #[cfg(not(target_os = "linux"))]
        self.gui.child.destroy();
    }

    fn set_scale(&self, scale: f64) -> Result<(), PluginError> {
        if !scale.is_finite() || !(0.75..=4.).contains(&scale) || cfg!(target_os = "macos") {
            return Err(INVALID);
        }
        let current = self.gui.child.size().ok_or(INVALID)?;
        let ratio = scale / self.gui.scale.get().unwrap_or(1.);
        let Size { width, height } = Size {
            width: (f64::from(current.width) * ratio).round() as u32,
            height: (f64::from(current.height) * ratio).round() as u32,
        }
        .constrained();
        self.set_size(GuiSize { width, height })?;
        self.gui.scale.set(Some(scale));
        Ok(())
    }

    fn get_size(&self) -> Option<GuiSize> {
        self.gui
            .child
            .size()
            .map(|Size { width, height }| GuiSize { width, height })
    }

    fn can_resize(&self) -> bool {
        true
    }

    fn get_resize_hints(&self) -> Option<GuiResizeHints> {
        Some(GuiResizeHints {
            can_resize_horizontally: true,
            can_resize_vertically: true,
            strategy: AspectRatioStrategy::Disregard,
        })
    }

    fn adjust_size(&self, GuiSize { width, height }: GuiSize) -> Option<GuiSize> {
        let Size { width, height } = Size { width, height }.constrained();
        Some(GuiSize { width, height })
    }

    fn set_size(&self, requested: GuiSize) -> Result<(), PluginError> {
        let Some(size) = self.adjust_size(requested) else {
            return Err(INVALID);
        };
        if !self.gui.child.is_created()
            || size.width != requested.width
            || size.height != requested.height
        {
            return Err(INVALID);
        }
        let size = Size {
            width: requested.width,
            height: requested.height,
        };
        if let Ok(view) = self.gui.child.view()
            && !view.resize(size)
        {
            return Err(INVALID);
        }
        self.gui.child.set_size(size)?;
        self.shared.session.set_size(size);
        Ok(())
    }

    #[expect(
        unsafe_code,
        reason = "borrow the CLAP host only during a live UI callback"
    )]
    fn set_parent(&self, window: Window<'_, '_>) -> Result<(), PluginError> {
        self.gui.child.attach(window, |parent, size| {
            let edits = Arc::clone(&self.shared.edits);
            let changed = Rc::clone(&self.gui.changed);
            let session = self.shared.session.clone();
            session.set_size(size);
            let lifetime = Rc::downgrade(&self.gui.lifetime);
            let raw = std::ptr::NonNull::from(self.host.as_raw());
            let params = self.host.get_extension::<HostParams>();
            let notify = Rc::new(move |change| {
                if lifetime.strong_count() == 0 {
                    return;
                }
                // SAFETY: the sole lifetime token is held by Main, on this
                // thread. CLAP guarantees that its host outlives Main. Borrow
                // only for this call, even if a child retains its callback.
                let host = unsafe { HostSharedHandle::from_raw(raw) };
                match change {
                    Change::Gesture(edit) => {
                        if let Edit::Set(i, _) = edit
                            && session.entry().metadata.setup_parameter() == Some(i)
                        {
                            changed.set(true);
                            host.request_callback();
                        }
                        edits.send(edit);
                    }
                    Change::Selection => {
                        changed.set(true);
                        host.request_callback();
                        host.request_process();
                        return;
                    }
                    Change::Player(_) => return,
                }
                if let Some(params) = params {
                    params.request_flush(&host);
                } else {
                    host.request_process();
                }
            });
            let view = Editor::attach(&self.shared.session, parent, notify).map_err(|_| INVALID)?;
            Ok(Rc::new(view))
        })
    }

    fn set_transient(&self, _: Window<'_, '_>) -> Result<(), PluginError> {
        Err(INVALID)
    }

    fn show(&self) -> Result<(), PluginError> {
        self.gui.child.view()?.show().then_some(()).ok_or(INVALID)
    }

    fn hide(&self) -> Result<(), PluginError> {
        self.gui.child.view()?.hide().then_some(()).ok_or(INVALID)
    }
}

#[cfg(target_os = "linux")]
impl PluginTimerImpl for Main<'_> {
    fn on_timer(&self, id: TimerId) {
        if self.gui.child.timer_id() == Some(id)
            && let Ok(view) = self.gui.child.view()
        {
            view.poll();
        }
    }
}
