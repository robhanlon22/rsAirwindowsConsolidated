//! The same graphite face, orange marks, blue accents and dials as the console windows.
use super::{
    Focus, Menu, Target, View,
    geometry::{FIRST, FOOT, LEFT, ROW, TOP},
};
use airwindows_editor::{Canvas, Rect, Type};
use airwindows_gpui::gpui::{PlatformAtlas, Scene};
use airwindows_manual::{Direction, Order};
use rs_consolidated::{BYPASS, INPUT, Layout, MONO, Parameters};

const SURFACE: u32 = 0x1b1f21;
const SIDEBAR: u32 = 0x15191b;
const SILK: u32 = 0xf1f0eb;
const SOFT: u32 = 0xb7bfc1;
const QUIET: u32 = 0x99a5a9;
const RULE: u32 = 0x596063;
const LINE: u32 = 0x363e41;
const ORANGE: u32 = 0xff913e;
const BLUE: u32 = 0x79d0f3;
const BLACK: u32 = 0x080b0c;
const HOVER: u32 = 0x293134;
const SELECTED: u32 = 0x343330;
const ERROR: u32 = 0xff927c;

fn left(c: &mut Canvas<'_>, text: &str, x: f32, y: f32, size: f32, strong: bool, ink: u32) {
    let w = c.width(text, size, strong);
    c.label(text, [x + w / 2., y], size, strong, ink);
}
fn right(c: &mut Canvas<'_>, text: &str, x: f32, y: f32, size: f32, strong: bool, ink: u32) {
    let w = c.width(text, size, strong);
    c.label(text, [x - w / 2., y], size, strong, ink);
}
fn fit(c: &mut Canvas<'_>, text: &str, width: f32, size: f32, strong: bool) -> String {
    if c.width(text, size, strong) <= width {
        return text.to_owned();
    }
    let mut s = text.to_owned();
    while !s.is_empty() && c.width(&s, size, strong) + c.width("…", size, strong) > width {
        s.pop();
    }
    s.push('…');
    s
}
fn caret(c: &mut Canvas<'_>, x: f32, y: f32, color: u32) {
    c.stroke(
        [[x - 4.5, y - 2.], [x, y + 2.5], [x + 4.5, y - 2.]],
        1.8,
        color,
    );
}
fn star(c: &mut Canvas<'_>, [x, y]: [f32; 2], radius: f32, ink: u32) {
    c.stroke(
        (0..=10).map(|i| {
            let a = std::f32::consts::PI * i as f32 / 5.;
            let r = if i % 2 == 0 { radius } else { radius * 0.49 };
            [x + r * a.sin(), y - r * a.cos()]
        }),
        1.7,
        ink,
    );
}
fn section(c: &mut Canvas<'_>, title: &str, x: f32, y: f32, w: f32) {
    let title = title.to_ascii_uppercase();
    let len = c.width(&title, 13., true);
    left(c, &title, x, y, 13., true, SILK);
    if w > len + 32. {
        c.line([x + len + 13., y], [x + w, y], 1., RULE);
    }
}

// Keep typesetting off meter refreshes. Even a long Airwindopedia entry
// is wrapped once per width and only its visible lines enter the scene.
pub(super) struct Notes {
    width: f32,
    full: bool,
    lines: Vec<Line>,
    height: f32,
}
struct Line {
    text: String,
    x: f32,
    y: f32,
    ink: u32,
    heading: bool,
}
impl Notes {
    fn layout(view: &View, c: &mut Canvas<'_>, width: f32) -> Self {
        let mut notes = Self {
            width,
            full: view.read,
            lines: Vec::new(),
            height: 0.,
        };
        let mut x = 0.;
        let mut y = 18.;
        let mut add = |title: &str, text: &str, x: f32, y: &mut f32, ink| {
            if text.trim().is_empty() {
                return;
            }
            notes.lines.push(Line {
                text: title.into(),
                x,
                y: *y,
                ink: SILK,
                heading: true,
            });
            *y += 32.;
            let mut line = String::new();
            for p in text.lines().map(str::trim).filter(|p| !p.is_empty()) {
                for word in p.trim_start_matches("# ").split_whitespace() {
                    let saved = line.len();
                    if saved > 0 {
                        line.push(' ');
                    }
                    line.push_str(word);
                    if saved > 0 && c.width(&line, 16., false) > width {
                        line.truncate(saved);
                        notes.lines.push(Line {
                            text: std::mem::take(&mut line),
                            x,
                            y: *y,
                            ink,
                            heading: false,
                        });
                        *y += 23.;
                        line.push_str(word);
                    }
                    if c.width(&line, 16., false) > width {
                        // Also wrap a URL or unbroken text in a personal note.
                        let mut segment = String::new();
                        for ch in std::mem::take(&mut line).chars() {
                            segment.push(ch);
                            if c.width(&segment, 16., false) > width {
                                segment.pop();
                                notes.lines.push(Line {
                                    text: std::mem::take(&mut segment),
                                    x,
                                    y: *y,
                                    ink,
                                    heading: false,
                                });
                                *y += 23.;
                                segment.push(ch);
                            }
                        }
                        line = segment;
                    }
                }
                if !line.is_empty() {
                    notes.lines.push(Line {
                        text: std::mem::take(&mut line),
                        x,
                        y: *y,
                        ink,
                        heading: false,
                    });
                    *y += 35.;
                }
            }
            *y += 16.;
        };
        add("My notes", &view.custom, x, &mut y, SILK);
        add("Listening notes", view.entry.guide, x, &mut y, SILK);
        add("Signal path", view.entry.signal_path, x, &mut y, SOFT);
        let bottom = y;
        if !view.read {
            y = 18.;
            x += width + 46.;
        }
        add("Airwindopedia", view.entry.article, x, &mut y, SOFT);
        notes.height = bottom.max(y) - 13.;
        notes
    }
}

impl View {
    pub(super) fn scene(
        &mut self,
        scale: f32,
        atlas: &dyn PlatformAtlas,
        fonts: &mut Type,
    ) -> Scene {
        let root = self.geometry.root;
        let mut c = Canvas::new(root, scale, atlas, fonts);
        c.rect(root, SURFACE);
        let hover = self.target();
        if self.geometry.browse {
            self.sidebar(&mut c, hover);
        }
        self.strip(&mut c, hover);
        if let Some(desk) = self.desk.as_ref().filter(|_| self.console()) {
            desk.paint(&mut c, self.geometry.body);
            // Reflow can finish a drag during paint, before another event.
            self.drain_desk_edits();
        } else {
            self.standard(&mut c, hover);
        }
        self.footer(&mut c, hover);
        if let Some(menu) = self.menu {
            let items = self.menu_rows(menu);
            for (i, (target, text, chosen)) in items.iter().enumerate() {
                let r = self.geometry.menu_item(menu, i, items.len());
                let y = r.mid()[1];
                let highlighted = self.menu_cursor.map_or(hover == *target, |item| item == i);
                c.rect(Rect::new(r.x - 1., r.y - 1., r.w + 2., r.h + 2.), RULE);
                c.rect(r, if highlighted { 0x374347 } else { 0x202629 });
                let text = fit(&mut c, text, r.w - 40., 14., *chosen);
                left(
                    &mut c,
                    &text,
                    r.x + 12.,
                    y,
                    14.,
                    *chosen,
                    if *chosen { ORANGE } else { SILK },
                );
                if *chosen {
                    c.stroke(
                        [
                            [r.x + r.w - 25., y],
                            [r.x + r.w - 21., y + 4.],
                            [r.x + r.w - 13., y - 5.],
                        ],
                        1.7,
                        ORANGE,
                    );
                }
            }
        }
        c.finish()
    }

    fn strip(&self, c: &mut Canvas<'_>, hover: Target) {
        let g = &self.geometry;
        let w = g.root.w;
        for i in 0..3 {
            let x = 22. + 10. * i as f32;
            c.line([x, 43.], [x + 11., 21.], 5.6, ORANGE);
        }
        left(c, "Consolidated", 68., 31., 28., true, SILK);
        let x = 68. + c.width("Consolidated", 28., true);
        c.line([x + 15., 20.], [x + 15., 43.], 1., SOFT);
        left(c, "rsAirwindows", x + 31., 32., 15., false, SOFT);
        c.line([16., TOP - 1.], [w - 16., TOP - 1.], 1., SOFT);
        c.line(
            [g.body.x + 16., g.body.y - 1.],
            [w - 16., g.body.y - 1.],
            1.,
            LINE,
        );
        let info_x = g.body.x + if g.browse { 97. } else { 140. };
        left(c, self.entry.category, info_x, TOP + 25., 16., true, SILK);
        if let Some(i) = self
            .list
            .iter()
            .position(|e| e.index() == self.entry.index())
        {
            let x = info_x + c.width(self.entry.category, 16., true);
            let place = format!("{} of {}", i + 1, self.list.len());
            left(c, &place, x + 16., TOP + 25., 14., false, SOFT);
        }
        for (target, r) in g.widgets() {
            let [x, y] = r.mid();
            let active = target == hover;
            let ink = if active { ORANGE } else { SILK };
            if active && !matches!(target, Target::Knob(_)) {
                c.rect(r, HOVER);
            }
            match target {
                Target::Browse => {
                    for j in -1..=1 {
                        let y = y + j as f32 * 6.;
                        c.line([x - 9., y], [x + 9., y], 1.8, ink);
                    }
                }
                Target::Jog(dir) => {
                    let dx = if dir == Direction::Next { 1. } else { -1. };
                    c.stroke(
                        [
                            [x - 3. * dx, y - 6.],
                            [x + 3. * dx, y],
                            [x - 3. * dx, y + 6.],
                        ],
                        2.,
                        if self.list.is_empty() { RULE } else { ink },
                    );
                }
                Target::Favorite => {
                    star(c, [x, y], 10.5, if self.favorite() { ORANGE } else { ink })
                }
                Target::Read => {
                    let text = if self.read {
                        "Controls"
                    } else if self.entry.console {
                        "Guide"
                    } else {
                        "Read more"
                    };
                    c.label(text, [x, y], 14., true, if self.read { BLUE } else { ink });
                }
                Target::Menu(Menu::Options) => {
                    for i in -1..=1 {
                        c.rect(Rect::new(x + i as f32 * 6. - 1.5, y - 1.5, 3., 3.), ink);
                    }
                }
                Target::Knob(i) => self.trim(c, i, r, active),
                Target::Bypass => {
                    let bypass = self.values[BYPASS] > 0.;
                    c.rect(
                        r,
                        if bypass {
                            ORANGE
                        } else if active {
                            RULE
                        } else {
                            HOVER
                        },
                    );
                    c.label(
                        "BYPASS",
                        [x, y],
                        13.,
                        true,
                        if bypass { BLACK } else { SILK },
                    );
                }
                _ => {}
            }
        }
    }

    fn trim(&self, c: &mut Canvas<'_>, i: usize, r: Rect, hover: bool) {
        let start = if i == INPUT { 0 } else { 2 };
        let x = r.x;
        let active = hover || self.focus == Focus::Knob(i);
        left(
            c,
            if i == INPUT { "INPUT" } else { "OUTPUT" },
            x,
            r.y + 14.,
            12.,
            true,
            if active { ORANGE } else { SOFT },
        );
        let (text, color) = self.readout(i);
        right(c, &text, x + r.w, r.y + 14., 14., true, color);
        let width = r.w;
        for channel in 0..2 {
            let a = self.peaks[start + channel];
            let f = (1. + a.log10() / 3.).clamp(0., 1.);
            let y = r.y + 29. + 5. * channel as f32;
            c.rect(Rect::new(x, y, width, 3.), BLACK);
            c.rect(
                Rect::new(x, y, width * f, 3.),
                if a >= 1. { ERROR } else { BLUE },
            );
        }
        let x = x + width * self.values[i];
        c.line([x, r.y + 26.], [x, r.y + 40.], 2., ORANGE);
        if active {
            c.line([r.x, r.y + 44.], [r.x + r.w, r.y + 44.], 1., RULE);
        }
    }

    fn sidebar(&self, c: &mut Canvas<'_>, hover: Target) {
        let g = &self.geometry;
        c.rect(Rect::new(0., TOP, LEFT, g.bottom - TOP), SIDEBAR);
        c.line([LEFT, TOP], [LEFT, g.bottom], 1., LINE);
        let [
            (_, search),
            (_, clear),
            (_, collection),
            (_, category),
            (_, order),
        ] = g.sidebar();
        let cy = collection.mid()[1];
        let label = self.browser.collection.label();
        left(
            c,
            label,
            collection.x + 5.,
            cy,
            17.,
            true,
            if hover == Target::Menu(Menu::Collection) {
                ORANGE
            } else {
                SILK
            },
        );
        caret(c, collection.x + collection.w - 11., cy, SOFT);
        let active = self.focus == Focus::Search;
        let field = Rect::new(search.x, search.y, LEFT - 30., search.h);
        c.rect(field, BLACK);
        c.line(
            [field.x, field.y + field.h],
            [field.x + field.w, field.y + field.h],
            1.,
            if active { BLUE } else { RULE },
        );
        let x = search.x + 16.;
        let y = search.mid()[1] - 1.;
        c.stroke(
            (0..=20).map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 20.;
                [x + a.sin() * 5.5, y + a.cos() * 5.5]
            }),
            1.5,
            SOFT,
        );
        c.line([x + 4., y + 4.], [x + 9., y + 9.], 1.5, SOFT);
        let mut query = self.browser.query.clone();
        if active {
            query.push('▏');
        }
        if query.is_empty() {
            query.push_str("Search effects or controls");
        }
        while query.len() > 1 && c.width(&query, 14., false) > search.w - 36. {
            query.remove(0);
        }
        left(
            c,
            &query,
            x + 17.,
            y + 1.,
            14.,
            false,
            if active || !self.browser.query.is_empty() {
                SILK
            } else {
                QUIET
            },
        );
        if !self.browser.query.is_empty() {
            let [a, b] = clear.mid();
            for d in [-5., 5.] {
                c.line([a - 5., b - d], [a + 5., b + d], 1.5, SOFT);
            }
        }
        let category_text = self.browser.category.unwrap_or("All categories");
        let color = if hover == Target::Menu(Menu::Category) {
            ORANGE
        } else {
            SOFT
        };
        left(
            c,
            category_text,
            category.x + 4.,
            category.mid()[1],
            14.,
            true,
            color,
        );
        let dx = c.width(category_text, 14., true);
        caret(c, category.x + dx + 18., category.mid()[1], color);
        right(
            c,
            if self.browser.order == Order::Chris {
                "Chris"
            } else {
                "A–Z"
            },
            order.x + order.w - 4.,
            order.mid()[1],
            14.,
            true,
            if hover == Target::Order { ORANGE } else { BLUE },
        );
        if self.list.is_empty() {
            left(c, "No matches", 19., FIRST + 30., 17., true, SILK);
            let y = g.row(2).mid()[1];
            left(
                c,
                if self.filtered() {
                    "Search all effects"
                } else {
                    "Clear search"
                },
                19.,
                y,
                15.,
                true,
                if matches!(hover, Target::AllResults | Target::Clear) {
                    ORANGE
                } else {
                    BLUE
                },
            );
            if self.filtered() {
                left(
                    c,
                    "Enter to search all effects.",
                    19.,
                    y + 27.,
                    14.,
                    false,
                    SOFT,
                );
            }
        }
        for (j, e) in self.list.iter().skip(self.row).take(g.rows()).enumerate() {
            let r = g.row(j);
            let y = r.mid()[1];
            let selected = e.index() == self.entry.index();
            let over =
                hover == Target::Row(j + self.row) || active && self.highlight == j + self.row;
            if selected || over {
                c.rect(r, if selected { SELECTED } else { HOVER });
            }
            if selected {
                c.rect(Rect::new(r.x, r.y, 3., r.h), ORANGE);
            }
            let category_w = c.width(e.category, 12., false);
            let title = fit(c, e.metadata.name, r.w - category_w - 36., 14., selected);
            left(
                c,
                &title,
                r.x + 10.,
                y,
                14.,
                selected,
                if selected { ORANGE } else { SILK },
            );
            if self.browser.favorites.contains(e.metadata.name) {
                let x = r.x + 21. + c.width(&title, 14., selected);
                star(c, [x, y], 5., ORANGE);
            }
            right(
                c,
                e.category,
                r.x + r.w - 10.,
                y,
                12.,
                false,
                if selected { SILK } else { QUIET },
            );
        }
        if self.last_row() > 0 {
            let full = g.rows() as f32 * ROW;
            let h = (full * g.rows() as f32 / self.list.len() as f32).max(22.);
            let y = FIRST + (full - h) * self.row as f32 / self.last_row() as f32;
            c.rect(Rect::new(LEFT - 7., y, 3., h), RULE);
        }
    }

    fn readout(&self, i: usize) -> (String, u32) {
        if let Some(text) = &self.typing
            && self.focus == Focus::Knob(i)
        {
            return (format!("{text}▏"), if self.invalid { ERROR } else { BLUE });
        }
        (self.entry.display(i, self.values[i]), ORANGE)
    }

    fn standard(&mut self, c: &mut Canvas<'_>, hover: Target) {
        let body = self.geometry.body;
        let x = body.x + 25.;
        let y = body.y;
        let meta = self.entry.metadata;
        let title = meta.name;
        left(
            c,
            title,
            x,
            y + 26.,
            27.,
            true,
            if hover == Target::Search && self.cursor[1] >= body.y {
                ORANGE
            } else {
                SILK
            },
        );
        let subtitle = fit(c, self.entry.summary, body.w - 50., 16., false);
        left(c, &subtitle, x, y + 57., 16., false, SOFT);
        if !self.read {
            let n = self.controls();
            for (i, p) in meta.params.iter().enumerate() {
                let r = self.geometry.knob(i, n);
                let active = hover == Target::Text(i)
                    || hover == Target::Knob(i)
                    || self.focus == Focus::Knob(i);
                let (text, ink) = self.readout(i);
                let width = r.w - 9.;
                let label = if c.width(&p.name.to_uppercase(), 12., true) > width {
                    p.short_name
                } else {
                    p.name
                };
                let label = fit(c, label, width, 12., true);
                let value = fit(c, &text, width, 14., true);
                c.dial(
                    r,
                    &label,
                    if ink == ORANGE { &value } else { "" },
                    self.values[i],
                    active,
                );
                let cx = r.mid()[0];
                if ink != ORANGE {
                    c.label(&value, [cx, super::geometry::value_y(r)], 14., true, ink);
                }
                if active {
                    c.line(
                        [cx - 14., super::geometry::value_y(r) + 14.],
                        [cx + 14., super::geometry::value_y(r) + 14.],
                        1.6,
                        BLUE,
                    );
                }
                if meta.menu(i).is_some() {
                    caret(c, cx + width * 0.42, super::geometry::value_y(r), QUIET);
                }
            }
        }
        self.notes(c);
    }

    fn notes(&mut self, c: &mut Canvas<'_>) {
        let area = self.article();
        let full = self.read;
        let col = if full {
            (area.w - 80.).min(750.)
        } else {
            (area.w - 46.) * 0.5
        };
        let x = if full {
            area.mid()[0] - col / 2.
        } else {
            area.x
        };
        if self
            .notes
            .as_ref()
            .is_none_or(|n| n.width != col || n.full != full)
        {
            self.notes = Some(Notes::layout(self, c, col));
        }
        let Some(notes) = &self.notes else {
            return;
        };
        self.max_scroll = (notes.height - area.h).max(0.);
        self.scroll = self.scroll.min(self.max_scroll);
        c.clip(area, |c| {
            for line in &notes.lines {
                let y = area.y + line.y - self.scroll;
                if y < area.y - 12. || y > area.y + area.h + 12. {
                    continue;
                }
                if line.heading {
                    section(c, &line.text, x + line.x, y, col);
                } else {
                    left(c, &line.text, x + line.x, y, 16., false, line.ink);
                }
            }
        });
        if self.max_scroll > 0. {
            let h = (area.h * area.h / (area.h + self.max_scroll)).max(18.);
            let y = area.y + (area.h - h) * self.scroll / self.max_scroll;
            c.rect(Rect::new(area.x + area.w + 14., y, 3., h), RULE);
        }
    }

    fn footer(&self, c: &mut Canvas<'_>, hover: Target) {
        let g = &self.geometry;
        let w = g.root.w;
        if let Some(player) = &self.player {
            c.line([0., g.bottom], [w, g.bottom], 1., RULE);
            for (target, r) in g.transport() {
                let (label, on) = match target {
                    Target::Play => (
                        if player.playing {
                            "Pause"
                        } else if player.file {
                            "Loop WAV"
                        } else {
                            "Open WAV"
                        },
                        player.playing,
                    ),
                    Target::Input => ("Monitor input", player.monitoring),
                    _ => ("Stop", false),
                };
                c.rect(r, if hover == target { RULE } else { HOVER });
                c.label(label, r.mid(), 14., true, if on { ORANGE } else { SILK });
            }
            let label = fit(c, &player.label, w - 368., 15., false);
            left(c, &label, 342., g.bottom + 22., 15., false, SOFT);
        }
        let y = g.root.h - FOOT / 2.;
        c.rect(Rect::new(0., g.root.h - FOOT, w, FOOT), SIDEBAR);
        c.line([0., y - FOOT / 2.], [w, y - FOOT / 2.], 1., LINE);
        let count = format!(
            "{} {}{}",
            self.list.len(),
            if self.list.len() == 1 {
                "effect"
            } else {
                "effects"
            },
            if self.browser.mono_only {
                "   Mono only"
            } else {
                ""
            }
        );
        left(c, &count, 20., y, 13., false, SOFT);
        let active = self
            .drag
            .as_ref()
            .map(|d| d.index)
            .or(match hover {
                Target::Knob(i) | Target::Text(i) => Some(i),
                _ => None,
            })
            .or(match self.focus {
                Focus::Knob(i) => Some(i),
                _ => None,
            });
        if let Some(i) = active {
            let text = format!(
                "{}    {}",
                self.entry.label(i).unwrap_or(""),
                self.readout(i).0
            );
            left(c, &text, LEFT + 22., y, 14., true, BLUE);
        } else if let Some(text) = self.warning {
            left(c, text, LEFT + 22., y, 14., false, ORANGE);
        } else if self.controls() == 0 {
            left(c, "No effect controls", LEFT + 22., y, 13., false, SOFT);
        }
        let mode = match self.session.layout() {
            Layout::Stereo => "Stereo".into(),
            Layout::MonoToStereo => "Mono to stereo".into(),
            Layout::Mono => format!("Mono    {}", self.entry.display(MONO, self.values[MONO])),
        };
        right(
            c,
            &mode,
            w - 254.,
            y,
            13.,
            false,
            if hover == Target::Mono { ORANGE } else { SOFT },
        );
        let rate = format!("{} kHz", self.session.rate() / 1000.);
        let delay = format!("{} samples", self.session.latency());
        right(c, &rate, w - 161., y, 13., false, SOFT);
        right(c, &delay, w - 68., y, 13., false, SOFT);
        right(
            c,
            env!("CARGO_PKG_VERSION_MAJOR"),
            w - 16.,
            y,
            12.,
            false,
            QUIET,
        );
    }
}
