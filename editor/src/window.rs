//! Keep plug-in host callbacks on the host thread. AppKit and Win32 attach
//! synchronously. X11 forwards changes through the host's timer.
use crate::{Change, Playback, View, preferences};
use airwindows_editor::Type;
use airwindows_gpui::{
    Surface,
    baseview::{
        DropEffect, Event, EventStatus, HandlerError, MouseEvent, TimerHandle, WindowHandler,
        WindowSettings, WindowSize, dpi::NativeSize,
    },
    gpui::PlatformWindow,
};
use anyhow::{Context, Result};
use raw_window_handle::WindowHandle;
use rs_consolidated::{EditorSize, Session};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

type Notify = Rc<dyn Fn(Change)>;
type Status = Arc<Mutex<Playback>>;

struct Contents {
    view: View,
    fonts: Type,
    scale: f32,
}
impl Contents {
    fn resize(&mut self, size: WindowSize) {
        let native = size.to_native_size::<u32>();
        let size_points = EditorSize {
            width: native.width,
            height: native.height,
        };
        self.view.session.set_size(size_points);
        self.view.resize(size_points);
        self.scale = (size.physical.width as f32 / self.view.geometry.root.w)
            .min(size.physical.height as f32 / self.view.geometry.root.h);
    }
}

struct Handler {
    surface: Surface,
    contents: RefCell<Contents>,
    notify: Notify,
    status: Option<Status>,
}
impl Handler {
    fn new(
        surface: Surface,
        session: Session,
        notify: Notify,
        status: Option<Status>,
    ) -> Result<Self> {
        let mut content = Contents {
            view: View::new(
                session,
                status.as_ref().map(|_| Playback::default()),
                preferences::directory(),
            ),
            fonts: Type::new().context("no system font")?,
            scale: 1.,
        };
        content.resize(surface.size());
        Ok(Self {
            surface,
            contents: RefCell::new(content),
            notify,
            status,
        })
    }
    fn deliver(&self, changes: Vec<Change>) {
        for change in changes {
            (self.notify)(change);
        }
    }
}
impl Drop for Handler {
    fn drop(&mut self) {
        let view = &mut self.contents.get_mut().view;
        view.cancel();
        let changes = std::mem::take(&mut view.changes);
        self.deliver(changes);
    }
}
impl WindowHandler for Handler {
    fn draw(&self) -> Result<(), HandlerError> {
        if let Ok(mut content) = self.contents.try_borrow_mut() {
            let Contents { view, fonts, scale } = &mut *content;
            if *scale > 0. {
                let scene = view.scene(
                    *scale,
                    self.surface.sprite_atlas().as_ref(),
                    fonts,
                    self.surface.appearance(),
                );
                self.surface.draw(&scene);
            }
            let changes = std::mem::take(&mut content.view.changes);
            drop(content);
            self.deliver(changes);
        }
        Ok(())
    }
    fn resized(&self, size: WindowSize) -> Result<(), HandlerError> {
        if let Ok(mut c) = self.contents.try_borrow_mut() {
            c.resize(size);
        }
        self.surface.context().request_redraw();
        Ok(())
    }
    fn on_event(&self, event: Event) -> EventStatus {
        if self.status.is_some()
            && matches!(
                event,
                Event::Mouse(MouseEvent::DragEntered { .. } | MouseEvent::DragMoved { .. })
            )
        {
            return EventStatus::AcceptDrop(DropEffect::Copy);
        }
        let Ok(mut c) = self.contents.try_borrow_mut() else {
            return EventStatus::Ignored;
        };
        let scale = c.scale;
        if scale <= 0. {
            return EventStatus::Ignored;
        }
        let response = c.view.event(&event, scale);
        let changes = std::mem::take(&mut c.view.changes);
        drop(c);
        self.deliver(changes);
        if response.handled && matches!(event, Event::Mouse(MouseEvent::ButtonPressed { .. })) {
            let _ = self.surface.context().focus();
        }
        if response.redraw {
            self.surface.context().request_redraw();
        }
        if response.handled {
            EventStatus::Captured
        } else {
            EventStatus::Ignored
        }
    }
    fn on_timer(&self, _: &TimerHandle) {
        let Ok(mut c) = self.contents.try_borrow_mut() else {
            return;
        };
        let scale = c.scale;
        let mut dirty = c.view.tick(scale);
        if let Some(status) = &self.status
            && let Ok(state) = status.try_lock()
            && c.view.player.as_ref() != Some(&state)
        {
            c.view.player = Some(state.clone());
            dirty = true;
        }
        let changes = std::mem::take(&mut c.view.changes);
        drop(c);
        self.deliver(changes);
        if dirty {
            self.surface.context().request_redraw();
        }
    }
}

/// Native child view. Drop on the main thread before destroying the parent.
pub struct Editor {
    window: Option<airwindows_gpui::Editor>,
    session: Session,
    #[cfg(target_os = "linux")]
    events: std::sync::mpsc::Receiver<Change>,
    #[cfg(target_os = "linux")]
    notify: Notify,
}
impl std::fmt::Debug for Editor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Editor")
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}
fn native(size: EditorSize) -> NativeSize<u32> {
    NativeSize::new(size.width, size.height)
}

impl Editor {
    /// Attach to a live parent. The caller owns sizing, visibility and host gestures.
    ///
    /// # Errors
    /// Returns the window or renderer error when native initialization fails.
    pub fn attach(
        session: &Session,
        parent: WindowHandle<'_>,
        notify: Rc<dyn Fn(Change)>,
    ) -> Result<Self> {
        // Native hosts receive a status code. Keep the renderer's reason
        // available to the host log on this UI thread.
        Self::open(session, parent, notify, None).inspect_err(|error| {
            use std::io::{self, Write};
            let _ = writeln!(
                io::stderr(),
                "{} editor could not open ({error:#})",
                rs_consolidated_product::NAME
            );
        })
    }
    /// Attach with a transport for file playback and input monitoring.
    ///
    /// # Errors
    /// Returns the window or renderer error when native initialization fails.
    pub fn standalone(
        session: &Session,
        parent: WindowHandle<'_>,
        notify: Rc<dyn Fn(Change)>,
        status: Arc<Mutex<Playback>>,
    ) -> Result<Self> {
        Self::open(session, parent, notify, Some(status))
    }
    fn open(
        session: &Session,
        parent: WindowHandle<'_>,
        notify: Notify,
        status: Option<Status>,
    ) -> Result<Self> {
        let settings = WindowSettings::new()
            .with_title(rs_consolidated_product::NAME)
            .with_size(native(session.size()))
            .with_min_size(native(EditorSize::MIN))
            .with_max_size(native(EditorSize::MAX));
        let model = session.clone();
        #[cfg(target_os = "linux")]
        let (sender, events) = std::sync::mpsc::channel();
        #[cfg(not(target_os = "linux"))]
        let _restore = local::set(notify);
        let window = airwindows_gpui::Editor::attach_scene(
            parent,
            settings,
            Duration::from_millis(33),
            move |surface| {
                #[cfg(target_os = "linux")]
                let callback: Notify = Rc::new(move |edit| {
                    let _ = sender.send(edit);
                });
                #[cfg(not(target_os = "linux"))]
                let callback = local::take().context("wrong editor thread")?;
                Handler::new(surface, model, callback, status)
            },
        )?;
        Ok(Self {
            session: session.clone(),
            window: Some(window),
            #[cfg(target_os = "linux")]
            events,
            #[cfg(target_os = "linux")]
            notify,
        })
    }
    /// Drain X11 edits on the host thread. Call from a registered timer.
    pub fn poll(&self) {
        #[cfg(target_os = "linux")]
        for change in self.events.try_iter() {
            (self.notify)(change);
        }
    }
    /// Show the child and resume its refresh timer.
    pub fn show(&self) -> bool {
        self.window
            .as_ref()
            .is_some_and(airwindows_gpui::Editor::show)
    }
    /// Hide the child and suspend refresh.
    pub fn hide(&self) -> bool {
        self.window
            .as_ref()
            .is_some_and(airwindows_gpui::Editor::hide)
    }
    /// Request a negotiated native size.
    pub fn resize(&self, size: EditorSize) -> bool {
        if size != size.constrained()
            || !self.window.as_ref().is_some_and(|w| w.resize(native(size)))
        {
            return false;
        }
        self.session.set_size(size);
        true
    }
}
impl Drop for Editor {
    fn drop(&mut self) {
        drop(self.window.take());
        self.poll();
    }
}

#[cfg(not(target_os = "linux"))]
mod local {
    use super::{Notify, RefCell};
    // The portable closure must be Send. Pass the UI-only callback to the
    // synchronous child builder without asserting Send on a host pointer.
    thread_local! {static BUILD:RefCell<Option<Notify>>=const{RefCell::new(None)};}
    pub(super) struct Restore(Option<Notify>);
    impl Drop for Restore {
        fn drop(&mut self) {
            BUILD.set(self.0.take());
        }
    }
    pub(super) fn set(notify: Notify) -> Restore {
        Restore(BUILD.replace(Some(notify)))
    }
    pub(super) fn take() -> Option<Notify> {
        BUILD.take()
    }
}
