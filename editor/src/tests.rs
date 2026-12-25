use super::*;
use airwindows_gpui::baseview::{
    Event, MouseButton, MouseEvent, WindowEvent, dpi::PhysicalPosition,
};
use keyboard_types::{Key, KeyState, KeyboardEvent, NamedKey};
use rs_consolidated_catalog::find;
fn view(name: &str) -> View {
    View::new(Session::new(find(name).unwrap()), None, None)
}
fn key(v: &mut View, k: Key) {
    assert!(v.event(
        &Event::Keyboard(KeyboardEvent {
            key: k,
            state: KeyState::Down,
            ..Default::default()
        }),
        1.
    ));
}
fn pointer(v: &mut View, x: f32, y: f32) {
    v.event(
        &Event::Mouse(MouseEvent::CursorMoved {
            position: PhysicalPosition::new(x.into(), y.into()),
            modifiers: Default::default(),
        }),
        1.,
    );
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
    pointer(&mut v, x, y - 43.);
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
        "ToTape9",
        "PurestGain",
        "CStrip",
        "Pafnuty",
        "ClipOnly",
        "Ditherbox",
        "Madoggy",
    ]
    .into_iter()
    .chain(
        rs_consolidated_catalog::entries()
            .filter(|e| e.console)
            .map(|e| e.metadata.name),
    ) {
        let mut v = view(name);
        v.session
            .activate(48_000., rs_consolidated::Layout::Stereo)
            .unwrap();
        v.tick();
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
                v.tick();
            }
        }
        v.tick();
        let scene = v.scene(1., renderer.sprite_atlas().as_ref(), &mut fonts);
        let frame = renderer
            .render_scene_to_image(&scene, size(DevicePixels(1200), DevicePixels(750)))
            .unwrap();
        frame.save(dir.join(format!("{name}.png"))).unwrap();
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
    assert_eq!(v.list.len(), rs_consolidated_catalog::entries().len());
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
