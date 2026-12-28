//! Browser, effect controls and the console desks share a single toolbar.
use super::{
    Focus, Menu, Target, View,
    geometry::{BAR, FIRST, FOOT, ROW},
};
use airwindows_editor::{Canvas, Palette, Rect, Type};
use airwindows_gpui::gpui::{PlatformAtlas, Scene, WindowAppearance};
use airwindows_manual::{Direction, Order};
use rs_consolidated::{BYPASS, INPUT, Layout, MONO, Parameters};

#[derive(PartialEq)]
struct Level {
    width: f32,
    clip: bool,
}

// Snap the right edge in device pixels, including the trim's fractional
// origin. The clip marker can light even if the bar already looks full.
fn levels(peaks: [f32; 4], i: usize, r: Rect, scale: f32) -> [Level; 2] {
    let start = if i == INPUT { 0 } else { 2 };
    std::array::from_fn(|channel| {
        let peak = peaks[start + channel];
        let fraction = (1. + peak.log10() / 3.).clamp(0., 1.);
        let end = ((r.x + r.w * fraction) * scale).round();
        let width = if end <= (r.x * scale).round() {
            0.
        } else {
            (end / scale - r.x).min(r.w)
        };
        Level {
            width,
            clip: peak >= 1.,
        }
    })
}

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
    secondary: bool,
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
        let mut add = |title: &str, text: &str, x: f32, y: &mut f32, secondary| {
            if text.trim().is_empty() {
                return;
            }
            notes.lines.push(Line {
                text: title.into(),
                x,
                y: *y,
                secondary: false,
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
                            secondary,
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
                                    secondary,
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
                        secondary,
                        heading: false,
                    });
                    *y += 35.;
                }
            }
            *y += 16.;
        };
        add("My notes", &view.custom, x, &mut y, false);
        add("Listening notes", view.entry.guide, x, &mut y, false);
        add("Signal path", view.entry.signal_path, x, &mut y, true);
        let bottom = y;
        if !view.read {
            y = 18.;
            x += width + 46.;
        }
        add("Airwindopedia", view.entry.article, x, &mut y, true);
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
        appearance: WindowAppearance,
    ) -> Scene {
        let root = self.geometry.root;
        let colors = Palette::plum(appearance);
        let mut c = Canvas::new(root, scale, atlas, fonts, colors);
        c.rect(root, colors.surface);
        let hover = self.hover();
        if self.geometry.browse {
            self.sidebar(&mut c, hover);
        }
        self.strip(&mut c, hover, scale);
        if let Some(desk) = self.desk.as_ref().filter(|_| self.console()) {
            desk.paint(&mut c, self.geometry.body);
            // Reflow can finish a drag during paint, before another event.
            self.drain_desk_edits();
        } else {
            self.standard(&mut c, hover);
        }
        self.footer(&mut c, hover);
        if let Focus::Button(target) = self.focus {
            let g = &self.geometry;
            let focused = g
                .widgets()
                .chain(g.sidebar())
                .chain(g.transport())
                .chain([(Target::Mono, g.mono()), (Target::AllResults, g.row(2))])
                .find(|&(item, _)| item == target);
            if let Some((_, r)) = focused {
                let [x, y] = r.mid();
                let (a, b) = (r.w / 2. - 2., r.h / 2. - 2.);
                let on = (target == Target::Bypass && self.values[BYPASS] > 0.)
                    || (target == Target::Favorite && self.favorite());
                c.stroke(
                    [
                        [x - a, y - b],
                        [x + a, y - b],
                        [x + a, y + b],
                        [x - a, y + b],
                        [x - a, y - b],
                    ],
                    2.5,
                    if on { colors.on_selected } else { colors.focus },
                );
            }
        }
        if let Some(menu) = self.menu {
            let items = self.menu_rows(menu);
            for (i, (target, text, chosen)) in items.iter().enumerate() {
                let r = self
                    .geometry
                    .menu_item(menu, i, items.len(), self.controls());
                let y = r.mid()[1];
                let highlighted = self.menu_cursor.map_or(hover == *target, |item| item == i);
                c.rect(
                    Rect::new(r.x - 1., r.y - 1., r.w + 2., r.h + 2.),
                    colors.track,
                );
                c.rect(
                    r,
                    if highlighted {
                        colors.hover
                    } else {
                        colors.button
                    },
                );
                if highlighted {
                    c.rect(Rect::new(r.x, r.y, 4., r.h), colors.focus);
                }
                let text = fit(&mut c, text, r.w - 40., 14., *chosen);
                left(
                    &mut c,
                    &text,
                    r.x + 12.,
                    y,
                    14.,
                    *chosen,
                    if *chosen { colors.accent } else { colors.ink },
                );
                if *chosen {
                    c.stroke(
                        [
                            [r.x + r.w - 25., y],
                            [r.x + r.w - 21., y + 4.],
                            [r.x + r.w - 13., y - 5.],
                        ],
                        1.7,
                        colors.accent,
                    );
                }
            }
        }
        c.finish()
    }

    pub(super) fn levels_changed(&self, before: [f32; 4], scale: f32) -> bool {
        self.geometry.widgets().any(|(target, r)| {
            matches!(target, Target::Knob(i) if levels(before, i, r, scale) != levels(self.peaks, i, r, scale))
        })
    }

    fn strip(&self, c: &mut Canvas<'_>, hover: Target, scale: f32) {
        let colors = c.colors;
        let g = &self.geometry;
        let w = g.root.w;
        c.line([g.body.x, BAR - 1.], [w, BAR - 1.], 1., colors.line);
        for (target, r) in g.widgets() {
            let [x, y] = r.mid();
            let active = target == hover && r.contains(self.cursor);
            let ink = if active { colors.accent } else { colors.ink };
            if active && !matches!(target, Target::Knob(_) | Target::Search) {
                c.rect(r, colors.hover);
            }
            match target {
                Target::Browse => {
                    c.stroke(
                        [
                            [x - 10., y - 8.],
                            [x + 10., y - 8.],
                            [x + 10., y + 8.],
                            [x - 10., y + 8.],
                            [x - 10., y - 8.],
                        ],
                        1.5,
                        ink,
                    );
                    if g.browse {
                        c.rect(Rect::new(x - 8., y - 6., 5., 12.), ink);
                    } else {
                        c.line([x - 3., y - 8.], [x - 3., y + 8.], 1.5, ink);
                    }
                }
                Target::Search => {
                    let title = self.entry.metadata.name;
                    let mut size = 22.;
                    while size > 14. && c.width(title, size, true) > r.w - 4. {
                        size -= 1.;
                    }
                    let name = fit(c, title, r.w - 4., size, true);
                    left(c, &name, r.x, y, size, true, ink);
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
                        if self.list.is_empty() {
                            colors.track
                        } else {
                            ink
                        },
                    );
                }
                Target::Favorite => {
                    if self.favorite() {
                        c.rect(r, colors.selected);
                        star(c, [x, y], 10.5, colors.on_selected);
                    } else {
                        star(c, [x, y], 10.5, ink);
                    }
                }
                Target::Read => {
                    let text = if self.read { "Controls" } else { "Guide" };
                    c.label(
                        text,
                        [x, y],
                        14.,
                        true,
                        if self.read { colors.accent } else { ink },
                    );
                }
                Target::Menu(Menu::Options) => {
                    for i in -1..=1 {
                        c.rect(Rect::new(x + i as f32 * 6. - 1.5, y - 1.5, 3., 3.), ink);
                    }
                }
                Target::Knob(i) => self.trim(c, i, r, active, scale),
                Target::Bypass => {
                    let bypass = self.values[BYPASS] > 0.;
                    c.rect(
                        r,
                        if bypass {
                            colors.selected
                        } else if active {
                            colors.hover
                        } else {
                            colors.button
                        },
                    );
                    c.label(
                        if bypass { "Bypassed" } else { "Bypass" },
                        [x, y],
                        13.,
                        true,
                        if bypass {
                            colors.on_selected
                        } else {
                            colors.ink
                        },
                    );
                }
                _ => {}
            }
        }
    }

    fn trim(&self, c: &mut Canvas<'_>, i: usize, r: Rect, hover: bool, scale: f32) {
        let colors = c.colors;
        let x = r.x;
        let active = hover || self.focus == Focus::Knob(i);
        left(
            c,
            if i == INPUT { "Input" } else { "Output" },
            x,
            r.y + 14.,
            13.,
            true,
            if active {
                colors.accent
            } else {
                colors.secondary
            },
        );
        let (text, color) = self.readout(i, colors);
        c.clip(Rect::new(x + 52., r.y, r.w - 52., 26.), |c| {
            right(c, &text, x + r.w, r.y + 14., 14., true, color);
        });
        let width = r.w;
        for (channel, level) in levels(self.peaks, i, r, scale).into_iter().enumerate() {
            let y = r.y + 29. + 5. * channel as f32;
            c.rect(Rect::new(x, y, width, 3.), colors.well);
            c.rect(
                Rect::new(x, y, level.width, 3.),
                if level.clip {
                    colors.error
                } else {
                    colors.fill
                },
            );
            if level.clip {
                c.rect(Rect::new(x + width + 3., y, 4., 3.), colors.ink);
            }
        }
        let x = x + width * self.values[i];
        c.line([x, r.y + 26.], [x, r.y + 40.], 2., colors.ink);
        if active {
            c.line([r.x, r.y + 44.], [r.x + r.w, r.y + 44.], 3., colors.focus);
        }
    }

    fn sidebar(&self, c: &mut Canvas<'_>, hover: Target) {
        let colors = c.colors;
        let g = &self.geometry;
        c.rect(Rect::new(0., 0., g.rail, g.bottom), colors.rail);
        c.line([g.rail, 0.], [g.rail, g.bottom], 1., colors.line);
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
                colors.accent
            } else {
                colors.ink
            },
        );
        caret(c, collection.x + collection.w - 11., cy, colors.secondary);
        let active = self.focus == Focus::Search;
        let field = Rect::new(search.x, search.y, g.rail - 30., search.h);
        c.rect(field, colors.well);
        c.line(
            [field.x, field.y + field.h],
            [field.x + field.w, field.y + field.h],
            1.,
            if active { colors.accent } else { colors.track },
        );
        let x = search.x + 16.;
        let y = search.mid()[1] - 1.;
        c.stroke(
            (0..=20).map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 20.;
                [x + a.sin() * 5.5, y + a.cos() * 5.5]
            }),
            1.5,
            colors.secondary,
        );
        c.line([x + 4., y + 4.], [x + 9., y + 9.], 1.5, colors.secondary);
        let mut query = self.browser.query.clone();
        if active {
            query.push('▏');
        }
        if query.is_empty() {
            // The hint can use the clear button's space.
            query.push_str("Search effects or controls");
        } else {
            while query.len() > 1 && c.width(&query, 14., false) > search.w - 36. {
                query.remove(0);
            }
        }
        left(
            c,
            &query,
            x + 17.,
            y + 1.,
            14.,
            false,
            if active || !self.browser.query.is_empty() {
                colors.ink
            } else {
                colors.muted
            },
        );
        if !self.browser.query.is_empty() {
            let [a, b] = clear.mid();
            for d in [-5., 5.] {
                c.line([a - 5., b - d], [a + 5., b + d], 1.5, colors.secondary);
            }
        }
        let category_text = self.browser.category.unwrap_or("All categories");
        let color = if hover == Target::Menu(Menu::Category) {
            colors.accent
        } else {
            colors.secondary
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
            if hover == Target::Order {
                colors.accent
            } else {
                colors.ink
            },
        );
        if self.list.is_empty() {
            left(c, "No matches", 19., FIRST + 30., 17., true, colors.ink);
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
                    colors.accent
                } else {
                    colors.ink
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
                    colors.secondary,
                );
            }
        }
        for (j, e) in self.list.iter().skip(self.row).take(g.rows()).enumerate() {
            let r = g.row(j);
            let y = r.mid()[1];
            let selected = e.index() == self.entry.index();
            let over = if active {
                self.highlight == j + self.row
            } else {
                hover == Target::Row(j + self.row)
            };
            if selected || over {
                c.rect(
                    r,
                    if selected {
                        colors.selected
                    } else {
                        colors.hover
                    },
                );
            }
            if active && self.highlight == j + self.row {
                c.rect(
                    Rect::new(r.x, r.y, 4., r.h),
                    if selected {
                        colors.on_selected
                    } else {
                        colors.focus
                    },
                );
            }
            let title_ink = if selected {
                colors.on_selected
            } else {
                colors.ink
            };
            // Keep names like PurestConsole2Channel and PurestConsole3Channel
            // distinguishable when the sidebar narrows.
            let category_w = c.width(e.category, 13., false);
            let show_category = c.width(e.metadata.name, 15., selected) + category_w + 36. <= r.w;
            let room = r.w - 36. - if show_category { category_w } else { 0. };
            let title = fit(c, e.metadata.name, room, 15., selected);
            left(c, &title, r.x + 10., y, 15., selected, title_ink);
            if self.browser.favorites.contains(e.metadata.name) {
                let x = r.x + 21. + c.width(&title, 15., selected);
                star(
                    c,
                    [x, y],
                    5.,
                    if selected {
                        colors.on_selected
                    } else {
                        colors.accent
                    },
                );
            }
            if !show_category {
                continue;
            }
            right(
                c,
                e.category,
                r.x + r.w - 10.,
                y,
                13.,
                false,
                if selected {
                    colors.on_selected
                } else {
                    colors.muted
                },
            );
        }
        if self.last_row() > 0 {
            let full = g.rows() as f32 * ROW;
            let h = (full * g.rows() as f32 / self.list.len() as f32).max(22.);
            let y = FIRST + (full - h) * self.row as f32 / self.last_row() as f32;
            c.rect(Rect::new(g.rail - 7., y, 3., h), colors.track);
        }
    }

    fn readout(&self, i: usize, colors: Palette) -> (String, u32) {
        if let Some(text) = &self.typing
            && self.focus == Focus::Knob(i)
        {
            return (
                format!("{text}▏{}", if self.invalid { " !" } else { "" }),
                if self.invalid {
                    colors.error
                } else {
                    colors.focus
                },
            );
        }
        (self.entry.display(i, self.values[i]), colors.ink)
    }

    fn standard(&mut self, c: &mut Canvas<'_>, hover: Target) {
        let colors = c.colors;
        let body = self.geometry.body;
        let x = body.x + 25.;
        let y = body.y;
        let meta = self.entry.metadata;
        let summary = self.entry.summary;
        let width = body.w - 50.;
        if c.width(summary, 16., false) <= width {
            left(c, summary, x, y + 24., 16., false, colors.secondary);
        } else {
            // Wrap inside the existing gap above the first row of controls.
            let split = summary
                .match_indices(' ')
                .map(|(i, _)| i)
                .min_by_key(|&i| i.abs_diff(summary.len() / 2))
                .unwrap_or(summary.len());
            let (first, last) = summary.split_at(split);
            for (line, dy) in [(first, 14.), (last.trim_start(), 32.)] {
                let text = fit(c, line, width, 15., false);
                left(c, &text, x, y + dy, 15., false, colors.secondary);
            }
        }
        if !self.read {
            let n = self.controls();
            for (i, p) in meta.params.iter().enumerate() {
                let r = self.geometry.knob(i, n);
                let active = hover == Target::Knob(i) || self.focus == Focus::Knob(i);
                let (text, ink) = self.readout(i, colors);
                let menu = meta.menu(i).is_some();
                let width = r.w - 9.;
                let label = if c.width(p.name, 13., true) > width {
                    p.short_name
                } else {
                    p.name
                };
                let label = fit(c, label, width, 13., true);
                let editing = self.typing.is_some() && self.focus == Focus::Knob(i);
                let value = if editing {
                    // Keep the latest digit and the caret visible while typing.
                    let mut visible = text;
                    while !visible.is_empty() && c.width(&visible, 14., true) > width {
                        visible.remove(0);
                    }
                    visible
                } else {
                    fit(c, &text, if menu { width - 32. } else { width }, 14., true)
                };
                c.dial(
                    r,
                    &label,
                    if editing { "" } else { &value },
                    self.values[i],
                    active,
                );
                let [cx, cy] = Canvas::dial_value_center(r);
                if editing {
                    c.label(&value, [cx, cy], 14., true, ink);
                }
                if active {
                    let focused = self.focus == Focus::Knob(i);
                    let w = if focused { 52. } else { 28. };
                    c.line(
                        [cx - w / 2., cy + 12.],
                        [cx + w / 2., cy + 12.],
                        if focused { 3. } else { 1.5 },
                        colors.focus,
                    );
                }
                if menu {
                    let dx = c.width(&value, 14., true) / 2. + 10.;
                    caret(c, cx + dx, cy, colors.muted);
                }
            }
        }
        self.notes(c);
    }

    fn notes(&mut self, c: &mut Canvas<'_>) {
        let colors = c.colors;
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
                    left(c, &line.text, x + line.x, y, 15., true, colors.ink);
                } else {
                    left(
                        c,
                        &line.text,
                        x + line.x,
                        y,
                        16.,
                        false,
                        if line.secondary {
                            colors.secondary
                        } else {
                            colors.ink
                        },
                    );
                }
            }
        });
        if self.max_scroll > 0. {
            let h = (area.h * area.h / (area.h + self.max_scroll)).max(18.);
            let y = area.y + (area.h - h) * self.scroll / self.max_scroll;
            c.rect(Rect::new(area.x + area.w + 14., y, 3., h), colors.track);
        }
    }

    fn footer(&self, c: &mut Canvas<'_>, hover: Target) {
        let colors = c.colors;
        let g = &self.geometry;
        let w = g.root.w;
        if let Some(player) = &self.player {
            c.line([0., g.bottom], [w, g.bottom], 1., colors.track);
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
                    Target::Input => (
                        if player.monitoring {
                            "Stop input"
                        } else {
                            "Monitor input"
                        },
                        player.monitoring,
                    ),
                    _ => ("Stop", false),
                };
                c.rect(
                    r,
                    if hover == target {
                        colors.hover
                    } else {
                        colors.button
                    },
                );
                c.label(
                    label,
                    r.mid(),
                    14.,
                    true,
                    if on { colors.accent } else { colors.ink },
                );
            }
            let label = fit(c, &player.label, w - 368., 15., false);
            left(
                c,
                &label,
                342.,
                g.bottom + 22.,
                15.,
                false,
                colors.secondary,
            );
        }
        let y = g.root.h - FOOT / 2.;
        c.rect(Rect::new(0., g.root.h - FOOT, w, FOOT), colors.rail);
        c.line([0., y - FOOT / 2.], [w, y - FOOT / 2.], 1., colors.line);
        let total = self.list.len();
        let mut count = match self
            .list
            .iter()
            .position(|e| e.index() == self.entry.index())
        {
            Some(i) => format!("{}    {} of {total}", self.entry.category, i + 1),
            None if total == 1 => "1 effect".to_owned(),
            None => format!("{total} effects"),
        };
        if self.browser.mono_only {
            count.push_str("    Mono only");
        }
        left(c, &count, 20., y, 13., false, colors.secondary);
        let active = self
            .drag
            .as_ref()
            .map(|d| d.index)
            .or(match hover {
                Target::Knob(i) => Some(i),
                _ => None,
            })
            .or(match self.focus {
                Focus::Knob(i) => Some(i),
                _ => None,
            });
        if self.invalid && self.typing.is_some() {
            left(c, "Invalid value", g.rail + 22., y, 14., true, colors.error);
        } else if let Some(i) = active {
            let text = format!(
                "{}    {}",
                self.entry.label(i).unwrap_or(""),
                self.entry.display(i, self.values[i])
            );
            left(c, &text, g.rail + 22., y, 14., true, colors.accent);
        } else if let Some(text) = self.warning {
            left(c, text, g.rail + 22., y, 14., false, colors.error);
        } else if self.controls() == 0 {
            left(
                c,
                "No effect controls",
                g.rail + 22.,
                y,
                13.,
                false,
                colors.secondary,
            );
        }
        let mode = match self.session.layout() {
            Layout::Stereo => "Stereo".into(),
            Layout::MonoToStereo => "Mono to stereo".into(),
            Layout::Mono => format!("Mono    {}", self.entry.display(MONO, self.values[MONO])),
        };
        right(
            c,
            &mode,
            g.mono().x + g.mono().w - 8.,
            y,
            13.,
            false,
            if hover == Target::Mono {
                colors.accent
            } else {
                colors.secondary
            },
        );
        let rate = format!("{} kHz", self.session.rate() / 1000.);
        let delay = format!("{} samples", self.session.latency());
        right(c, &rate, w - 203., y, 13., false, colors.secondary);
        right(c, &delay, w - 105., y, 13., false, colors.secondary);
        right(
            c,
            concat!("Build ", env!("CARGO_PKG_VERSION_MAJOR")),
            w - 16.,
            y,
            13.,
            false,
            colors.muted,
        );
    }
}
