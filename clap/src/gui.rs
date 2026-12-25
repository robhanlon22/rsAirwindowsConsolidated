//! CLAP child editor and UI-thread lifetime. Hosts without the GUI or
//! parameter extension can still use normal host-supplied controls.
use crate::Main;
use airwindows_panel::Edit;
use clack_extensions::{
    gui::{
        AspectRatioStrategy, GuiApiType, GuiConfiguration, GuiResizeHints, GuiSize, PluginGuiImpl,
        Window,
    },
    params::HostParams,
};
use clack_plugin::prelude::*;
use raw_window_handle::HasWindowHandle;
use rs_consolidated::EditorSize as Size;
use rs_consolidated_editor::{Change, Editor};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

#[cfg(target_os = "linux")]
use clack_extensions::timer::{HostTimer, PluginTimerImpl, TimerId};

#[cfg(target_os = "macos")]
const API: GuiApiType<'_> = GuiApiType::COCOA;
#[cfg(target_os = "windows")]
const API: GuiApiType<'_> = GuiApiType::WIN32;
#[cfg(target_os = "linux")]
const API: GuiApiType<'_> = GuiApiType::X11;
const INVALID: PluginError = PluginError::Message("Invalid CLAP editor configuration or lifecycle");

#[derive(Default)]
pub(super) struct Gui {
    size: Cell<Option<Size>>,
    view: RefCell<Option<Rc<Editor>>>,
    lifetime: Rc<()>,
    pub(super) changed: Rc<Cell<bool>>,
    #[cfg(target_os = "linux")]
    timer: Cell<Option<TimerId>>,
}

impl Gui {
    fn view(&self) -> Result<Rc<Editor>, PluginError> {
        self.view.borrow().clone().ok_or(INVALID)
    }
}

impl Main<'_> {
    pub(super) fn restore_size(&self, size: Size) {
        if self.gui.size.get().is_none() {
            return;
        }
        if self.gui.view.borrow().is_none() {
            self.gui.size.set(Some(size));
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
        !config.is_floating && config.api_type == API && self.supports_child()
    }

    fn get_preferred_api(&self) -> Option<GuiConfiguration<'_>> {
        self.supports_child().then_some(GuiConfiguration {
            api_type: API,
            is_floating: false,
        })
    }

    fn create(&self, config: GuiConfiguration<'_>) -> Result<(), PluginError> {
        if self.gui.size.get().is_some() || !self.is_api_supported(config) {
            return Err(INVALID);
        }
        let size = self.shared.session.size();
        #[cfg(target_os = "linux")]
        {
            let host = self.host.get_extension::<HostTimer>().ok_or(INVALID)?;
            self.gui.timer.set(Some(
                host.register_timer(&self.host, 25).map_err(|_| INVALID)?,
            ));
        }
        self.gui.size.set(Some(size));
        Ok(())
    }

    fn destroy(&self) {
        self.gui.size.set(None);
        let view = self.gui.view.take();
        drop(view);
        #[cfg(target_os = "linux")]
        if let Some(id) = self.gui.timer.take()
            && let Some(host) = self.host.get_extension::<HostTimer>()
        {
            let _ = host.unregister_timer(&self.host, id);
        }
    }

    fn set_scale(&self, scale: f64) -> Result<(), PluginError> {
        if !scale.is_finite() || !(0.75..=4.).contains(&scale) || cfg!(target_os = "macos") {
            return Err(INVALID);
        }
        let size = Size::default();
        let Size { width, height } = Size {
            width: (f64::from(size.width) * scale).round() as u32,
            height: (f64::from(size.height) * scale).round() as u32,
        }
        .constrained();
        self.set_size(GuiSize { width, height })
    }

    fn get_size(&self) -> Option<GuiSize> {
        self.gui
            .size
            .get()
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
        if self.gui.size.get().is_none()
            || size.width != requested.width
            || size.height != requested.height
        {
            return Err(INVALID);
        }
        let size = Size {
            width: requested.width,
            height: requested.height,
        };
        if let Ok(view) = self.gui.view()
            && !view.resize(size)
        {
            return Err(INVALID);
        }
        self.shared.session.set_size(size);
        self.gui.size.set(Some(size));
        Ok(())
    }

    #[expect(
        unsafe_code,
        reason = "borrow the CLAP host only during a live UI callback"
    )]
    fn set_parent(&self, window: Window<'_, '_>) -> Result<(), PluginError> {
        if window.api_type() != API
            || window.as_generic_ptr().is_null()
            || self.gui.view.borrow().is_some()
        {
            return Err(INVALID);
        }
        let parent = window.window_handle().map_err(|_| INVALID)?;
        let size = self.gui.size.get().ok_or(INVALID)?;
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
        self.gui.view.replace(Some(Rc::from(view)));
        Ok(())
    }

    fn set_transient(&self, _: Window<'_, '_>) -> Result<(), PluginError> {
        Err(INVALID)
    }

    fn show(&self) -> Result<(), PluginError> {
        self.gui.view()?.show().then_some(()).ok_or(INVALID)
    }

    fn hide(&self) -> Result<(), PluginError> {
        self.gui.view()?.hide().then_some(()).ok_or(INVALID)
    }
}

#[cfg(target_os = "linux")]
impl PluginTimerImpl for Main<'_> {
    fn on_timer(&self, id: TimerId) {
        if self.gui.timer.get() == Some(id)
            && let Ok(view) = self.gui.view()
        {
            view.poll();
        }
    }
}
