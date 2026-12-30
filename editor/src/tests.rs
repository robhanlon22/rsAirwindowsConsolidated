use super::*;
use airwindows_gpui::baseview::{
    Event, MouseButton, MouseEvent, ScrollDelta, WindowEvent, dpi::PhysicalPosition,
};
use airwindows_gpui::gpui::WindowAppearance;
use keyboard_types::{Key, KeyState, KeyboardEvent, NamedKey};
use rs_consolidated::{Parameters, catalog::find};
fn view(name: &str) -> View {
    View::new(Session::new(find(name).unwrap()), None, None)
}
fn key(v: &mut View, k: Key) {
    assert!(
        v.event(
            &Event::Keyboard(KeyboardEvent {
                key: k,
                state: KeyState::Down,
                ..Default::default()
            }),
            1.
        )
        .handled
    );
}
fn back_tab(v: &mut View) {
    assert!(
        v.event(
            &Event::Keyboard(KeyboardEvent {
                key: Key::Named(NamedKey::Tab),
                state: KeyState::Down,
                modifiers: keyboard_types::Modifiers::SHIFT,
                ..Default::default()
            }),
            1.
        )
        .handled
    );
}
fn pointer(v: &mut View, x: f32, y: f32) -> bool {
    let response = v.event(
        &Event::Mouse(MouseEvent::CursorMoved {
            position: PhysicalPosition::new(x.into(), y.into()),
            modifiers: Default::default(),
        }),
        1.,
    );
    assert!(response.handled);
    response.redraw
}
fn down(v: &mut View) {
    v.event(
        &Event::Mouse(MouseEvent::ButtonPressed {
            button: MouseButton::Left,
            modifiers: Default::default(),
        }),
        1.,
    );
}
#[test]
fn motion_repaints_only_the_visible_highlight_and_keeps_the_latest_hit() {
    let mut v = view("PurestGain");
    let knob = v.geometry.knob(0, v.controls());
    let [x, y] = knob.mid();
    assert!(pointer(&mut v, x, y));
    assert!(!pointer(&mut v, x + 1., y));
    let [x, y] = airwindows_editor::Canvas::dial_value_center(knob);
    assert!(!pointer(&mut v, x, y));
    assert_eq!(v.target(), Target::Text(0));
    down(&mut v);
    assert!(v.typing.is_some());
    v.cancel();

    let [x, y] = v
        .geometry
        .widgets()
        .find(|(t, _)| *t == Target::Search)
        .unwrap()
        .1
        .mid();
    assert!(pointer(&mut v, x, y));
    let [x, y] = v.geometry.sidebar()[0].1.mid();
    assert!(pointer(&mut v, x, y));
    assert_eq!(v.target(), Target::Search);
    assert!(!pointer(&mut v, x + 2., y));
    key(&mut v, Key::Named(NamedKey::F10));
    assert!(v.menu_cursor.is_some());
    assert!(pointer(&mut v, x, y));
    assert!(!pointer(&mut v, x + 2., y));
    let [x, y] = v
        .geometry
        .menu_item(Menu::Options, 0, 4, v.controls())
        .mid();
    assert!(pointer(&mut v, x, y));
    assert!(!pointer(&mut v, x + 1., y));
    let leave = Event::Mouse(MouseEvent::CursorLeft);
    assert!(v.event(&leave, 1.).redraw);
    assert!(!v.event(&leave, 1.).redraw);
    v.session.select(find("Galactic").unwrap());
    assert!(v.event(&leave, 1.).redraw);
}

#[test]
fn guide_drains_console_history_but_only_visible_levels_trigger_a_paint() {
    let mut v = view("ConsoleX3");
    v.session
        .activate(48_000., rs_consolidated::Layout::Stereo)
        .unwrap();
    v.tick(1.);
    click(&mut v, Target::Read);
    assert!(v.read);
    let mut witness = v.session.panel().reader;
    let render = |session: &Session, level| {
        let mut l = [level; 4096];
        let mut r = l;
        session
            .block()
            .unwrap()
            .render(airwindows_dsp::Precision::Double, &mut l, &mut r, 0);
    };
    render(&v.session, 0.);
    let mut frames = 0;
    witness.drain(|_| frames += 1);
    assert!(frames > 0);
    assert!(!v.tick(1.));
    assert!(!v.desk.as_mut().unwrap().refresh());

    v.session.set(0, 0.37);
    assert!(!v.tick(1.));
    assert_eq!(v.values[0], v.session.value(0));
    v.session.set(INPUT, 0.25);
    assert!(v.tick(1.));
    render(&v.session, 0.4);
    assert!(v.tick(1.));
    click(&mut v, Target::Read);
    assert!(v.console());
    render(&v.session, 0.);
    assert!(v.desk.as_mut().unwrap().refresh());
}

#[test]
fn peak_decay_survives_quiet_and_clipped_frames_and_follows_device_pixels() {
    let mut v = view("Galactic");
    v.peaks = [2.; 4];
    assert!(!v.tick(1.));
    assert_eq!(v.peaks, [1.72; 4]);
    for _ in 0..3 {
        assert!(!v.tick(1.));
    }
    assert!(v.tick(1.));
    v.peaks = [0.0009; 4];
    for _ in 0..5 {
        assert!(!v.tick(1.));
    }
    assert_eq!(v.peaks, [0.; 4]);

    // Move the right edge a third of a point. The default trims are 142
    // points wide and start on integer coordinates.
    let at = |edge: f32| 10_f32.powf(3. * (edge / 142. - 1.));
    for channel in 0..4 {
        let before = [at(71.); 4];
        v.peaks = before;
        v.peaks[channel] = at(71.333);
        assert!(!v.levels_changed(before, 1.));
        assert!(v.levels_changed(before, 2.));
        v.peaks = [0.99999; 4];
        let below = v.peaks;
        v.peaks[channel] = 1.;
        assert!(v.levels_changed(below, 1.));
    }
}

#[test]
fn keyboard_search_empty_results_and_selection() {
    let mut v = view("Galactic");
    key(&mut v, Key::Character("/".into()));
    key(&mut v, Key::Character("not an effect".into()));
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.entry.metadata.name, "Galactic");
    key(&mut v, Key::Named(NamedKey::Delete));
    key(&mut v, Key::Character("purestgain".into()));
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.entry.metadata.name, "PurestGain");
    assert_eq!(v.changes, [Change::Selection]);
}
#[test]
fn drags_end_on_blur_and_typed_values_use_display_units() {
    let mut v = view("PurestGain");
    let [x, y] = v.geometry.knob(0, 2).mid();
    pointer(&mut v, x, y);
    down(&mut v);
    assert!(pointer(&mut v, x, y - 43.));
    v.event(&Event::Window(WindowEvent::Unfocused), 1.);
    assert_eq!(
        v.changes,
        [
            Change::Gesture(Edit::Begin(0)),
            Change::Gesture(Edit::Set(0, 0.75)),
            Change::Gesture(Edit::End(0))
        ]
    );
    key(&mut v, Key::Named(NamedKey::Tab));
    key(&mut v, Key::Character("-6".into()));
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.session.value(0), 0.425);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "Writes Metal previews to target/previews"]
fn previews() {
    use airwindows_dsp::Precision;
    use airwindows_editor::Type;
    use airwindows_gpui::gpui::{DevicePixels, size};
    use gpui_platform_apple::metal_renderer::MetalRenderer;
    let mut renderer = MetalRenderer::new_headless(Default::default()).expect("Metal");
    let mut fonts = Type::new().expect("text");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/previews");
    std::fs::create_dir_all(&dir).unwrap();
    for name in [
        "Galactic",
        "DCVoltage",
        "DitherFloat",
        "ToTape9",
        "PurestGain",
        "CStrip",
        "Pafnuty",
        "ClipOnly",
        "Ditherbox",
        #[cfg(feature = "plus")]
        "Madoggy",
    ]
    .into_iter()
    .chain(
        rs_consolidated::catalog::entries()
            .filter(|e| e.console)
            .map(|e| e.metadata.name),
    ) {
        let mut v = view(name);
        let mut window = v.session.size();
        if v.entry.console {
            // The manual compares the desks at a common size.
            window.height = 750;
            v.session.set_size(window);
            v.resize(window);
        }
        let pixels = size(
            DevicePixels(window.width as i32),
            DevicePixels(window.height as i32),
        );
        v.session
            .activate(48_000., rs_consolidated::Layout::Stereo)
            .unwrap();
        if name.starts_with("ConsoleX3") {
            v.session.set(15, 1. / 3.);
        }
        v.tick(1.);
        if name == "ConsoleXChannel" {
            v.geometry.browse = false;
            v.resize(v.session.size());
        }
        for i in 0..800 {
            let mut l: [f64; 256] = std::array::from_fn(|j| {
                let n = (i * 256 + j) as f64;
                (n * 0.023).sin() * 0.45 * (n * 0.00011).cos() + (n * 0.18).sin() * 0.12
            });
            let mut r = l.map(|x| x * 0.82);
            v.session
                .block()
                .unwrap()
                .render(Precision::Double, &mut l, &mut r, 0);
            if i % 6 == 0 {
                v.tick(1.);
            }
        }
        v.tick(1.);
        for (suffix, appearance) in [
            ("", WindowAppearance::Dark),
            ("-light", WindowAppearance::Light),
        ] {
            let mut capture = |v: &mut View, mode: &str| {
                let scene = v.scene(1., renderer.sprite_atlas().as_ref(), &mut fonts, appearance);
                let frame = renderer.render_scene_to_image(&scene, pixels).unwrap();
                frame
                    .save(dir.join(format!("{name}{mode}{suffix}.png")))
                    .unwrap();
            };
            capture(&mut v, "");
            if name == "Galactic" {
                if suffix.is_empty() {
                    assert!(v.notes.is_none());
                }
                key(&mut v, Key::Named(NamedKey::F7));
                capture(&mut v, "-guide");
                assert!(v.max_scroll > 0.);
                key(&mut v, Key::Named(NamedKey::Escape));
                v.cancel();
            }
        }
    }
}

#[test]
fn search_can_expand_to_desks_and_recover_from_no_matches() {
    let mut v = view("Galactic");
    key(&mut v, Key::Character("/".into()));
    key(&mut v, Key::Character("consolex3".into()));
    assert!(v.list.is_empty());
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.browser.collection, Collection::All);
    assert_eq!(v.list.len(), 2);
    key(&mut v, Key::Named(NamedKey::Enter));
    assert!(v.console());
    assert_eq!(v.entry.metadata.name, "ConsoleX3");
    key(&mut v, Key::Character("/".into()));
    key(&mut v, Key::Character("xyz".into()));
    assert!(v.list.is_empty());
    let [x, y] = v.geometry.row(2).mid();
    pointer(&mut v, x, y);
    down(&mut v);
    assert!(v.browser.query.is_empty());
    assert_eq!(v.list.len(), rs_consolidated::catalog::entries().count());
}

#[test]
fn keyboard_browser_survives_restart_and_opens_the_guide() {
    let mut v = view("Galactic");
    key(&mut v, Key::Named(NamedKey::F4));
    key(&mut v, Key::Named(NamedKey::ArrowDown));
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.browser.collection, Collection::Basic);
    key(&mut v, Key::Character("/".into()));
    key(&mut v, Key::Character("tape".into()));
    v.session
        .activate(96_000., rs_consolidated::Layout::Stereo)
        .unwrap();
    key(&mut v, Key::Named(NamedKey::Backspace));
    assert_eq!(v.browser.query, "tap");
    key(&mut v, Key::Named(NamedKey::Escape));
    key(&mut v, Key::Named(NamedKey::F7));
    assert!(v.read);
    key(&mut v, Key::Named(NamedKey::Escape));
    assert!(!v.read);
}

fn click(view: &mut View, target: Target) {
    let [x, y] = view
        .geometry
        .widgets()
        .chain(view.geometry.sidebar())
        .find(|(t, _)| *t == target)
        .unwrap()
        .1
        .mid();
    pointer(view, x, y);
    down(view);
}

#[test]
fn selecting_a_visible_result_keeps_it_under_the_pointer() {
    use airwindows_gpui::baseview::ScrollDelta;
    for player in [None, Some(Playback::default())] {
        let mut v = View::new(Session::new(find("Galactic").unwrap()), player, None);
        let [x, y] = v.geometry.row(0).mid();
        pointer(&mut v, x, y);
        v.event(
            &Event::Mouse(MouseEvent::WheelScrolled {
                delta: ScrollDelta::Lines { x: 0., y: -5. },
                modifiers: Default::default(),
            }),
            1.,
        );
        let top = v.row;
        assert!(top > 0 && top < v.last_row());
        for slot in [0, v.geometry.rows() - 1, 1, 1] {
            let index = top + slot;
            let entry = v.list[index];
            let [x, y] = v.geometry.row(slot).mid();
            pointer(&mut v, x, y);
            down(&mut v);
            v.tick(1.);
            assert_eq!(v.entry.index(), entry.index());
            assert_eq!(v.row, top);
            assert_eq!(v.highlight, index);
            assert_eq!(v.target(), Target::Row(index));
        }
        click(&mut v, Target::Favorite);
        assert!(v.favorite());
        assert_eq!(v.row, top);
    }
}

#[test]
fn keyboard_jog_and_host_changes_scroll_only_past_the_visible_edges() {
    use airwindows_manual::Direction;
    for player in [None, Some(Playback::default())] {
        let mut v = View::new(Session::new(find("Galactic").unwrap()), player, None);
        key(&mut v, Key::Character("/".into()));
        key(&mut v, Key::Named(NamedKey::PageDown));
        let rows = v.geometry.rows();
        assert_eq!((v.highlight, v.row), (rows, 1));
        key(&mut v, Key::Named(NamedKey::Enter));
        assert_eq!(v.row, 1);
        click(&mut v, Target::Jog(Direction::Next));
        assert_eq!((v.highlight, v.row), (rows + 1, 2));
        click(&mut v, Target::Jog(Direction::Previous));
        assert_eq!((v.highlight, v.row), (rows, 2));
        v.session.select(v.list[1]);
        v.tick(1.);
        assert_eq!((v.highlight, v.row), (1, 1));
        v.session.select(v.list[v.list.len() - 1]);
        v.tick(1.);
        assert_eq!(v.row, v.last_row());
        click(&mut v, Target::Jog(Direction::Next));
        assert_eq!((v.highlight, v.row), (0, 0));
    }
}

#[test]
fn compact_layout_keeps_the_highlight_visible_without_recentering() {
    use rs_consolidated::EditorSize;

    let mut v = view("Galactic");
    let large = EditorSize {
        width: 1200,
        height: 750,
    };
    v.resize(large);
    let full = v.geometry.rows();
    assert_eq!(v.geometry.root.w, 1200.);
    v.row = 3;
    v.highlight = v.row + full - 1;
    v.resize(EditorSize::MIN);
    assert!(v.geometry.root.w < 1200.);
    assert!(v.geometry.rows() < full);
    assert_eq!(v.row + v.geometry.rows() - 1, v.highlight);
    let top = v.row;
    v.resize(large);
    assert_eq!(v.row, top);
    // Scrolling past the selection is deliberate. Keep those results in view.
    v.highlight = 0;
    v.resize(EditorSize::MIN);
    assert_eq!(v.row, top);
}

#[test]
fn toolbar_and_readouts_follow_the_visible_controls() {
    use airwindows_editor::Canvas;
    use rs_consolidated::{EditorSize, INPUT, OUTPUT};

    for size in [
        EditorSize::MIN,
        EditorSize {
            width: 1120,
            height: 700,
        },
        EditorSize::default(),
        EditorSize {
            width: 1800,
            height: 560,
        },
    ] {
        let mut v = view("Galactic");
        v.session.set_size(size);
        v.resize(size);
        for browse in [true, false] {
            assert_eq!(v.geometry.browse, browse);
            let controls: Vec<_> = v.geometry.widgets().collect();
            for (target, rect) in controls {
                let [x, y] = rect.mid();
                pointer(&mut v, x, y);
                assert_eq!(v.target(), target);
                if matches!(target, Target::Knob(INPUT | OUTPUT)) {
                    // The number accepts typing, the meter underneath still drags.
                    pointer(&mut v, rect.x + rect.w - 12., rect.y + 14.);
                    down(&mut v);
                    assert_eq!(v.typing.as_deref(), Some(""));
                    v.cancel();
                    pointer(&mut v, rect.x + rect.w - 12., rect.y + 30.);
                    down(&mut v);
                    assert!(v.drag.is_some());
                    v.cancel();
                }
            }
            let r = v.geometry.knob(0, v.controls());
            let [x, y] = Canvas::dial_value_center(r);
            pointer(&mut v, x, y - 20.);
            assert_eq!(v.target(), Target::Knob(0));
            pointer(&mut v, x, y);
            down(&mut v);
            assert_eq!(v.typing.as_deref(), Some(""));
            v.cancel();
            if browse {
                click(&mut v, Target::Browse);
            }
        }
        click(&mut v, Target::Search);
        assert!(v.geometry.browse);
        assert_eq!(v.focus, Focus::Search);
    }
}

#[test]
fn controls_and_menus_fit_with_the_browser_and_playback_visible() {
    use rs_consolidated::EditorSize;
    for size in [
        EditorSize::MIN,
        EditorSize {
            width: 1024,
            height: 500,
        },
        EditorSize::default(),
        EditorSize {
            width: 1200,
            height: 750,
        },
        EditorSize::MAX,
    ] {
        for app in [true, false] {
            let g = Geometry::new(size, true, app);
            assert!(g.rows() >= 9);
            for entry in rs_consolidated::catalog::entries().filter(|e| !e.console) {
                let count = entry.metadata.params.len();
                let summary = g.summary_y(count);
                assert!(summary - 20. >= g.body.y && summary + 40. < g.bottom);
                for i in 0..count {
                    let dial = g.knob(i, count);
                    if let Some(menu) = entry.metadata.menu(i) {
                        let n = menu.labels.len();
                        for row in 0..n {
                            let item = g.menu_item(Menu::Choices(i), row, n, count);
                            assert!(item.y >= g.body.y && item.y + item.h <= g.bottom);
                            assert!(item.x >= 0. && item.x + item.w <= g.root.w);
                        }
                    }
                    assert!(
                        dial.y >= summary + 40.
                            && dial.y + dial.h <= g.bottom
                            && dial.x >= g.body.x
                            && dial.x + dial.w <= g.root.w,
                        "{} {i}",
                        entry.metadata.name
                    );
                }
            }
        }
    }
}

#[test]
fn reading_scrolls_instead_of_adjusting_hidden_controls_or_switching_effects() {
    for name in ["Galactic", "ClipOnly", "ConsoleX3"] {
        let mut v = view(name);
        let [x, y] = v.geometry.body.mid();
        pointer(&mut v, x, y);
        assert_ne!(v.target(), Target::Notes);
        key(&mut v, Key::Named(NamedKey::F7));
        assert_eq!(v.target(), Target::Notes);
        let repeat = KeyboardEvent {
            key: Key::Named(NamedKey::F7),
            state: KeyState::Down,
            repeat: true,
            ..Default::default()
        };
        assert!(v.event(&Event::Keyboard(repeat), 1.).handled);
        assert!(v.read);
        v.max_scroll = 2400.;
        let wheel = MouseEvent::WheelScrolled {
            delta: ScrollDelta::Lines { x: 0., y: -1. },
            modifiers: Default::default(),
        };
        assert!(v.event(&Event::Mouse(wheel), 1.).handled);
        assert!(v.scroll > 0.);
        key(&mut v, Key::Named(NamedKey::Home));
        key(&mut v, Key::Named(NamedKey::ArrowDown));
        assert!(v.scroll > 0.);
        key(&mut v, Key::Named(NamedKey::ArrowUp));
        assert_eq!(v.scroll, 0.);
        key(&mut v, Key::Named(NamedKey::PageDown));
        assert_eq!(v.scroll, v.geometry.article().h - 24.);
        key(&mut v, Key::Named(NamedKey::End));
        assert_eq!(v.scroll, 2400.);
        key(&mut v, Key::Named(NamedKey::Home));
        assert_eq!(v.scroll, 0.);
        key(&mut v, Key::Named(NamedKey::Escape));
        assert_eq!(v.focus, Focus::Button(Target::Read));
        assert!(!v.read);
        assert_ne!(v.target(), Target::Notes);
        assert!(v.changes.is_empty());
        assert_eq!(v.entry.metadata.name, name);
    }
}

#[test]
fn x11_drag_starts_on_replace_at_the_host_size() {
    let mut v = view("Galactic");
    v.resize(rs_consolidated::EditorSize {
        width: 960,
        height: 600,
    });
    let scale = 960. / v.geometry.root.w;
    pointer(&mut v, 329. / scale, 343. / scale);
    assert_eq!(v.target(), Target::Knob(0));
}

#[test]
fn offline_test_signals_keep_a_visible_warning() {
    assert!(
        paint::offline_warning("DCVoltage")
            .unwrap()
            .contains("Disconnect")
    );
    assert!(
        paint::offline_warning("DitherFloat")
            .unwrap()
            .contains("Mute monitoring")
    );
    assert!(paint::offline_warning("Galactic").is_none());
}

#[test]
fn choice_list_opens_at_the_value_and_clicks_match_its_rows() {
    let mut v = view("ADClip7");
    let [x, y] = airwindows_editor::Canvas::dial_value_center(v.geometry.knob(3, v.controls()));
    pointer(&mut v, x, y);
    down(&mut v);
    assert_eq!(v.menu, Some(Menu::Choices(3)));
    pointer(&mut v, x, y + 24.);
    assert_eq!(v.target(), Target::Choice(3, 0));
    pointer(&mut v, x, y + 53.);
    assert_eq!(v.target(), Target::Choice(3, 1));
    down(&mut v);
    assert_eq!(v.menu, None);
    assert_eq!(v.entry.metadata.menu_index(3, v.values[3].into()), Some(1));
}

#[test]
fn separate_windows_merge_favorites_and_keep_their_own_order() {
    let dir = tempfile::tempdir().unwrap();
    let make = |name: &str| {
        View::new(
            Session::new(find(name).unwrap()),
            None,
            Some(dir.path().to_owned()),
        )
    };
    let mut a = make("Galactic");
    let mut b = make("PurestGain");
    click(&mut a, Target::Favorite);
    click(&mut b, Target::Order);
    let saved = || preferences::load(Some(dir.path()));
    assert!(saved().favorites.contains("Galactic"));
    assert_eq!(saved().order, Order::Chris);
    click(&mut b, Target::Favorite);
    a.event(&Event::Window(WindowEvent::Focused), 1.);
    assert!(a.browser.favorites.contains("PurestGain"));
    assert_eq!(a.browser.order, Order::Alphabetical);
    click(&mut a, Target::Favorite);
    assert!(!saved().favorites.contains("Galactic"));
    assert!(saved().favorites.contains("PurestGain"));
    assert_eq!(saved().order, Order::Chris);
}

#[test]
fn document_recall_of_the_same_effect_cancels_the_old_drag() {
    let mut v = view("PurestGain");
    let saved = v.session.state();
    let [x, y] = v.geometry.knob(0, 2).mid();
    pointer(&mut v, x, y);
    down(&mut v);
    pointer(&mut v, x, y - 43.);
    v.session.restore(&saved).unwrap();
    pointer(&mut v, x, y - 50.);
    assert!(v.drag.is_none());
    assert_eq!(v.session.state(), saved);
    assert_eq!(v.changes.last(), Some(&Change::Gesture(Edit::End(0))));
}

#[test]
fn browser_saves_preserve_other_lines_and_leave_unreadable_or_busy_files_alone() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("browser.txt");
    let file = "favorite=Galactic\n# My notes\nfavorite=UnrecognizedEffect\nfavorite=Madoggy\n";
    std::fs::write(&path, file).unwrap();
    let mut v = View::new(Session::default(), None, Some(folder.path().to_owned()));
    assert_eq!(
        v.browser.favorites.contains("Madoggy"),
        cfg!(feature = "plus")
    );
    let lock = std::fs::File::create(folder.path().join("browser.lock")).unwrap();
    lock.lock().unwrap();
    click(&mut v, Target::Favorite);
    assert!(v.warning.is_some());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), file);
    drop(lock);
    click(&mut v, Target::Order);
    assert!(v.warning.is_none());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        format!("{file}order=chris\n")
    );
    for bytes in [vec![0xff, 0xfe], vec![b'x'; 65537]] {
        std::fs::write(&path, &bytes).unwrap();
        click(&mut v, Target::Order);
        assert!(v.warning.is_some());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn guide_reads_personal_notes_on_demand_from_its_own_directory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let notes = path.join("customDocs");
    std::fs::create_dir(&notes).unwrap();
    std::fs::write(notes.join("ToTape7.txt"), "Use gently on the return.").unwrap();
    preferences::remember(Some(path), "ToTape7").unwrap();
    let entry = preferences::startup_in(Some(path));
    let mut view = View::new(Session::new(entry), None, Some(path.to_owned()));
    assert_eq!(view.entry.metadata.name, "ToTape7");
    assert!(view.custom.is_empty());
    key(&mut view, Key::Named(NamedKey::F7));
    assert_eq!(view.custom, "Use gently on the return.");
    key(&mut view, Key::Named(NamedKey::Escape));
    std::fs::write(notes.join("ToTape7.txt"), "Check the return in mono.").unwrap();
    key(&mut view, Key::Named(NamedKey::F7));
    assert_eq!(view.custom, "Check the return in mono.");
    view.session.select(find("Galactic").unwrap());
    view.tick(1.);
    assert!(!view.read && view.custom.is_empty() && view.notes.is_none());
}

#[test]
fn every_desk_exposes_each_control_once_per_keyboard_pass() {
    use std::collections::BTreeSet;
    let mut count = 0;
    for entry in rs_consolidated::catalog::entries().filter(|e| e.console) {
        let mut view = view(entry.metadata.name);
        let n = view.controls();
        // ConsoleX3 also has a local scope control outside the host slots.
        let extra = usize::from(entry.metadata.name.starts_with("ConsoleX3"));
        let mut seen = BTreeSet::new();
        for _ in 0..n + extra {
            key(&mut view, Key::Named(NamedKey::Tab));
            key(&mut view, Key::Named(NamedKey::ArrowUp));
            key(&mut view, Key::Named(NamedKey::ArrowDown));
            let mut slot = None;
            for edits in view.changes.chunks(3) {
                let [
                    Change::Gesture(Edit::Begin(i)),
                    Change::Gesture(Edit::Set(j, x)),
                    Change::Gesture(Edit::End(k)),
                ] = edits
                else {
                    panic!("unbalanced desk edit on {}", entry.metadata.name)
                };
                assert_eq!(i, j);
                assert_eq!(i, k);
                assert!(*i < n && (0.0..=1.0).contains(x));
                assert_eq!(*slot.get_or_insert(*i), *i);
            }
            if let Some(i) = slot {
                assert!(seen.insert(i), "{} slot {i}", entry.metadata.name);
            }
            view.changes.clear();
        }
        assert_eq!(seen, (0..n).collect(), "{}", entry.metadata.name);
        key(&mut view, Key::Named(NamedKey::Tab));
        assert_eq!(view.focus, Focus::Knob(rs_consolidated::INPUT));
        back_tab(&mut view);
        assert_eq!(view.focus, Focus::Console);
        key(&mut view, Key::Named(NamedKey::Tab));
        assert_eq!(view.focus, Focus::Knob(rs_consolidated::INPUT));
        assert!(view.changes.is_empty());
        count += 1;
    }
    assert_eq!(count, 13);
}

#[test]
fn fader_drags_end_outside_each_reflowed_desk_or_on_focus_loss() {
    use rs_consolidated::EditorSize;
    for entry in rs_consolidated::catalog::entries().filter(|e| e.console) {
        for (browse, width, height, scale) in [
            (true, 800, 700, 1.25),
            (false, 1600, 560, 1.5),
            (true, 960, 600, 0.8),
        ] {
            let mut view = view(entry.metadata.name);
            view.geometry.browse = browse;
            view.resize(EditorSize { width, height });
            let body = view.geometry.body;
            // The output block occupies the bottom-right of each reflow.
            let x = body.x + body.w - 32.;
            let y = body.y + body.h - 32.;
            let movement = |x: f32, y: f32| {
                Event::Mouse(MouseEvent::CursorMoved {
                    position: PhysicalPosition::new((x * scale) as f64, (y * scale) as f64),
                    modifiers: Default::default(),
                })
            };
            let cancel = if browse {
                Event::Mouse(MouseEvent::ButtonReleased {
                    button: MouseButton::Left,
                    modifiers: Default::default(),
                })
            } else {
                Event::Window(WindowEvent::Unfocused)
            };
            assert!(view.event(&movement(x, y), scale).redraw);
            assert!(!view.event(&movement(x + 0.5, y), scale).redraw);
            for event in [
                movement(x, y),
                Event::Mouse(MouseEvent::ButtonPressed {
                    button: MouseButton::Left,
                    modifiers: Default::default(),
                }),
                movement(x, y + 12.),
                movement(x, body.y - 36.),
                cancel,
            ] {
                assert!(
                    view.event(&event, scale).handled,
                    "{} {event:?}",
                    entry.metadata.name
                );
            }
            let i = view.controls() - 1;
            let edits = std::mem::take(&mut view.changes);
            assert_eq!(
                edits.first(),
                Some(&Change::Gesture(Edit::Begin(i))),
                "{}",
                entry.metadata.name
            );
            assert_eq!(edits.last(), Some(&Change::Gesture(Edit::End(i))));
            assert!(edits.len() >= 3);
            assert!(
                edits[1..edits.len() - 1]
                    .iter()
                    .all(|e| matches!(e,Change::Gesture(Edit::Set(j,_)) if *j==i))
            );
            assert_eq!(view.session.value(i), 1.);
            view.cancel();
            assert!(view.changes.is_empty());
        }
    }
}

#[test]
fn painting_a_reflowed_console_ends_the_active_gesture_once() {
    use airwindows_editor::Type;
    use airwindows_gpui::gpui::{
        AtlasKey, AtlasTextureId, AtlasTile, DevicePixels, PlatformAtlas, Size,
    };
    use std::borrow::Cow;

    // Build the actual scene without allocating GPU textures or opening a window.
    struct NoTextures;
    impl PlatformAtlas for NoTextures {
        fn get_or_insert_with<'a>(
            &self,
            _: AtlasKey,
            _: &mut dyn FnMut() -> anyhow::Result<Option<(Size<DevicePixels>, Cow<'a, [u8]>)>>,
        ) -> anyhow::Result<Option<AtlasTile>> {
            Ok(None)
        }
        fn remove(&self, _: &AtlasKey) {}
        fn remove_where(&self, _: &mut dyn FnMut(&AtlasKey) -> bool) {}
        fn texture_bytes(&self, _: AtlasTextureId) -> usize {
            0
        }
        fn take_glyphs_invalidated(&self) -> bool {
            false
        }
    }
    let mut fonts = Type::new().unwrap();
    let atlas = NoTextures;
    let mut v = view("ConsoleX3");
    v.scene(1., &atlas, &mut fonts, WindowAppearance::Dark);
    let body = v.geometry.body;
    let x = body.x + body.w - 32.;
    let y = body.y + body.h - 32.;
    pointer(&mut v, x, y);
    down(&mut v);
    pointer(&mut v, x, y - 12.);
    let i = v.controls() - 1;
    assert_eq!(v.changes.first(), Some(&Change::Gesture(Edit::Begin(i))));
    let before = v.session.value(i);
    v.changes.clear();
    v.resize(rs_consolidated::EditorSize {
        width: 1600,
        height: 560,
    });
    v.scene(1., &atlas, &mut fonts, WindowAppearance::Dark);
    assert_eq!(v.changes, [Change::Gesture(Edit::End(i))]);
    v.changes.clear();
    v.scene(1., &atlas, &mut fonts, WindowAppearance::Dark);
    assert!(v.changes.is_empty());
    assert_eq!(v.session.value(i), before);
}

#[test]
fn keyboard_crosses_the_toolbar_and_returns_to_the_menu_button() {
    use rs_consolidated::{BYPASS, INPUT, OUTPUT};
    let mut v = View::new(
        Session::new(find("Galactic").unwrap()),
        Some(Playback::default()),
        None,
    );
    let tab = Key::Named(NamedKey::Tab);
    for slot in (0..v.controls()).chain([INPUT, OUTPUT]) {
        key(&mut v, tab.clone());
        assert_eq!(v.focus, Focus::Knob(slot));
    }
    key(&mut v, tab.clone());
    assert_eq!(v.focus, Focus::Button(Target::Bypass));
    assert!(v.changes.is_empty());
    key(&mut v, Key::Character(" ".into()));
    assert_eq!(v.session.value(BYPASS), 1.);
    key(&mut v, tab.clone());
    let options = Focus::Button(Target::Menu(Menu::Options));
    assert_eq!(v.focus, options);
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.menu, Some(Menu::Options));
    assert!(v.menu_cursor.is_some());
    assert!(
        v.event(
            &Event::Keyboard(KeyboardEvent {
                key: Key::Named(NamedKey::Enter),
                state: KeyState::Down,
                repeat: true,
                ..Default::default()
            }),
            1.
        )
        .handled
    );
    assert_eq!(v.menu, Some(Menu::Options));
    key(&mut v, Key::Named(NamedKey::Escape));
    assert_eq!(v.focus, options);
    key(&mut v, Key::Named(NamedKey::F10));
    key(&mut v, tab.clone());
    assert_eq!(v.menu, None);
    assert_eq!(v.focus, Focus::Button(Target::Play));
    v.changes.clear();
    for command in [Command::Open, Command::Input, Command::Stop] {
        key(&mut v, Key::Named(NamedKey::Enter));
        assert_eq!(v.changes.pop(), Some(Change::Player(command)));
        key(&mut v, tab.clone());
    }
    assert_eq!(v.focus, Focus::Button(Target::Browse));
    key(&mut v, Key::Named(NamedKey::Enter));
    assert!(!v.geometry.browse);
    key(&mut v, tab);
    assert_eq!(v.focus, Focus::Button(Target::Search));
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.focus, Focus::Search);
    assert!(v.geometry.browse);
}

#[test]
fn texture_search_and_jog_follow_the_linked_catalog() {
    let mut v = view("Galactic");
    key(&mut v, Key::Character("/".into()));
    key(&mut v, Key::Character("rstexture".into()));
    assert!(
        v.list.is_empty(),
        "Recommended retains the original membership"
    );
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.browser.collection, Collection::All);
    if !cfg!(feature = "plus") {
        assert!(v.list.is_empty());
        return;
    }
    assert_eq!(v.list.len(), 2);
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.entry.metadata.name, "TextureKalman");
    assert_eq!(v.controls(), 4);
    click(&mut v, Target::Jog(airwindows_manual::Direction::Next));
    assert_eq!(v.entry.metadata.name, "TexturePhase");
    assert_eq!(v.session.entry().metadata.name, "TexturePhase");
    key(&mut v, Key::Named(NamedKey::F7));
    assert!(v.read);
    assert!(v.entry.guide.contains("Texture"));
    assert!(v.entry.signal_path.contains("Memory"));
}

#[test]
fn spectral_ruin_search_opens_the_plus_listening_guide() {
    let mut v = view("Galactic");
    key(&mut v, Key::Character("/".into()));
    key(&mut v, Key::Character("rsspectralruin".into()));
    assert!(v.list.is_empty());
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.browser.collection, Collection::All);
    if !cfg!(feature = "plus") {
        assert!(v.list.is_empty());
        assert_eq!(v.session.entry().metadata.name, "Galactic");
        return;
    }
    assert_eq!(v.list.len(), 1);
    key(&mut v, Key::Named(NamedKey::Enter));
    assert_eq!(v.entry.metadata.name, "SpectralRuin");
    assert_eq!(v.session.entry().metadata.name, "SpectralRuin");
    assert_eq!(v.controls(), 6);
    assert_eq!(v.entry.label(4), Some("Restore"));
    assert_eq!(v.entry.label(5), Some("Link"));
    assert_eq!(v.session.value(4), 1.);
    assert_eq!(v.session.value(5), 0.36);
    key(&mut v, Key::Named(NamedKey::F7));
    assert!(v.read);
    assert!(v.entry.guide.contains("187.5 Hz"));
    assert!(v.entry.guide.contains("Restore"));
    assert!(v.entry.signal_path.contains("Drive"));
    assert!(v.entry.signal_path.contains("Link"));
    assert!(v.entry.article.is_empty());
}
