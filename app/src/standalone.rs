//! GPUI owns the application menu, file chooser and window. The native
//! child uses the exact same scene and controls as a hosted plug-in.
use crate::audio::Player;
use gpui::{
    App, Bounds, Context, ExternalPaths, FocusHandle, KeyBinding, Menu, MenuItem,
    PathPromptOptions, Render, TitlebarOptions, Window, WindowBounds, WindowOptions, actions, div,
    prelude::*, px, rgb, size,
};
use raw_window_handle::HasWindowHandle;
use rs_consolidated::{EditorSize, Session};
use rs_consolidated_editor::{Change, Command, Editor};
use rs_consolidated_product::NAME;
use std::{
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

actions!(
    consolidated,
    [
        /// Choose a WAV.
        OpenWav,
        /// Stop playback or monitoring.
        Stop,
        /// Close the window.
        Close,
        /// Exit the application.
        Quit,
    ]
);

struct Standalone {
    focus: FocusHandle,
    child: Option<Editor>,
    commands: mpsc::Receiver<Command>,
    player: Player,
    error: String,
}
fn native(window: &Window) -> EditorSize {
    let size = window.viewport_size();
    let scale = if cfg!(target_os = "macos") {
        1.
    } else {
        window.scale_factor()
    };
    EditorSize {
        width: (f32::from(size.width) * scale).round() as u32,
        height: (f32::from(size.height) * scale).round() as u32,
    }
    .constrained()
}

impl Standalone {
    fn new(
        session: Session,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let status = Arc::new(Mutex::default());
        let mut player = Player::new(session.clone(), Arc::clone(&status));
        if let Some(path) = path {
            player.command(Command::File(path));
        }
        let (tx, commands) = mpsc::channel();
        session.set_size(native(window));
        let start = || -> anyhow::Result<Editor> {
            let parent = HasWindowHandle::window_handle(window)?;
            let child = Editor::standalone(
                &session,
                parent,
                Rc::new(move |change| {
                    if let Change::Player(command) = change {
                        let _ = tx.send(command);
                    }
                }),
                status,
            )?;
            anyhow::ensure!(child.show(), "Cannot show editor");
            Ok(child)
        };
        let (child, error) = match start() {
            Ok(child) => (Some(child), String::new()),
            Err(e) => (None, format!("Cannot open editor. {e:#}")),
        };
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        cx.observe_window_bounds(window, |this, window, _| {
            if let Some(child) = &this.child {
                child.resize(native(window));
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(25))
                    .await;
                if this.update(cx, Self::tick).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            focus,
            child,
            commands,
            player,
            error,
        }
    }
    fn tick(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(child) = &self.child {
            child.poll();
        }
        while let Ok(cmd) = self.commands.try_recv() {
            if cmd == Command::Open {
                self.open(cx);
            } else {
                self.player.command(cmd);
            }
        }
        self.player.tick();
    }
    fn open(&mut self, cx: &mut Context<'_, Self>) {
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open WAV".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = files.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |app, _| app.player.command(Command::File(path)));
            }
        })
        .detach();
    }
}
impl Render for Standalone {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let colors = airwindows_gpui::Palette::plum(window.appearance());
        div()
            .size_full()
            .bg(rgb(colors.surface))
            .text_color(rgb(colors.ink))
            .track_focus(&self.focus)
            .on_action(cx.listener(|app, _: &OpenWav, _, cx| app.open(cx)))
            .on_action(cx.listener(|app, _: &Stop, _, _| app.player.command(Command::Stop)))
            .on_action(|_: &Close, window, _| window.remove_window())
            .on_drop(cx.listener(|app, data: &ExternalPaths, _, _| {
                if let Some(path) = data.paths().first() {
                    app.player.command(Command::File(path.clone()));
                }
            }))
            .child(self.error.clone())
    }
}

pub(super) fn run(session: Session, path: Option<PathBuf>, check: bool) {
    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_action(|_: &Quit, cx| cx.quit());
        let (open, close, quit) = if cfg!(target_os = "macos") {
            ("cmd-o", "cmd-w", "cmd-q")
        } else {
            ("ctrl-o", "ctrl-w", "ctrl-q")
        };
        cx.bind_keys([
            KeyBinding::new(open, OpenWav, None),
            KeyBinding::new(close, Close, None),
            KeyBinding::new(quit, Quit, None),
        ]);
        cx.set_menus([
            Menu::new(NAME).items([MenuItem::action("Quit rsAirwindowsConsolidated", Quit)]),
            Menu::new("File").items([
                MenuItem::action("Open WAV…", OpenWav),
                MenuItem::action("Stop", Stop),
                MenuItem::action("Close", Close),
            ]),
        ]);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let editor = session.size();
        let mut initial = size(px(editor.width as f32), px(editor.height as f32));
        if let Some(screen) = cx.primary_display() {
            let available = screen.visible_bounds().size;
            initial.width = initial.width.min(available.width * 0.95);
            initial.height = initial.height.min(available.height * 0.90);
        }
        let bounds = Bounds::centered(None, initial, cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(
                    px(EditorSize::MIN.width as f32),
                    px(EditorSize::MIN.height as f32),
                )),
                titlebar: Some(TitlebarOptions {
                    title: Some(NAME.into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| {
                let app = cx.new(|cx| Standalone::new(session, path, window, cx));
                if check {
                    let result = app.read(cx);
                    if result.child.is_none() {
                        eprintln!("{}", result.error);
                        std::process::exit(1);
                    }
                    cx.spawn(async move |cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(780))
                            .await;
                        cx.update(|cx| {
                            println!("Standalone editor attached and running.");
                            cx.quit();
                        });
                    })
                    .detach();
                }
                app
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
