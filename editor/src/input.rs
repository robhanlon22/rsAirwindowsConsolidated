//! Pointer, keyboard and gesture handling. Host callbacks run after this borrow ends.
use super::{
    Change, Command, Drag, Focus, Menu, Target, View,
    geometry::{LEFT, ROW, value_y},
    preferences::{self, Setting},
};
use airwindows_gpui::baseview::{
    DropData, Event, MouseButton, MouseEvent, ScrollDelta, WindowEvent,
};
use airwindows_manual::{Direction, Entry, Order};
use airwindows_panel::Edit;
use keyboard_types::{Key, KeyState, KeyboardEvent, NamedKey};
use rs_consolidated::{BYPASS, INPUT, Layout, MONO, OUTPUT, Parameters};
use std::time::{Duration, Instant};

impl View {
    pub(super) fn target(&self) -> Target {
        let g = &self.geometry;
        let point = self.cursor;
        if let Some(menu) = self.menu {
            let items = self.menu_rows(menu);
            for (i, (target, _, _)) in items.iter().enumerate() {
                if g.menu_item(menu, i, items.len()).contains(point) {
                    return *target;
                }
            }
            return Target::None;
        }
        if self.session.layout() == Layout::Mono && g.mono().contains(point) {
            return Target::Mono;
        }
        for (target, area) in g.widgets() {
            if area.contains(point) {
                return target;
            }
        }
        if g.app {
            for (target, area) in g.transport() {
                if area.contains(point) {
                    return target;
                }
            }
        }
        if g.browse {
            for (target, area) in g.sidebar() {
                if area.contains(point) {
                    return target;
                }
            }
            if self.list.is_empty() && g.row(2).contains(point) {
                return if self.filtered() {
                    Target::AllResults
                } else {
                    Target::Clear
                };
            }
            for i in 0..g.rows().min(self.list.len().saturating_sub(self.row)) {
                if g.row(i).contains(point) {
                    return Target::Row(i + self.row);
                }
            }
        }
        if !self.console() {
            let body = g.body;
            if body.contains(point) && point[1] < body.y + 48. && point[0] < body.x + 355. {
                return Target::Search;
            }
            if !self.read {
                for i in 0..self.controls() {
                    let r = g.knob(i, self.controls());
                    if r.contains(point) {
                        return if point[1] >= value_y(r) - 12. {
                            Target::Text(i)
                        } else {
                            Target::Knob(i)
                        };
                    }
                }
            }
            if self.article().contains(point) {
                return Target::Notes;
            }
        }
        Target::None
    }

    fn change(&mut self, edit: Edit) {
        if let Edit::Set(i, x) = edit {
            if !self.session.set_for_selection(self.selection, i, x) {
                return;
            }
            self.values[i] = x;
        }
        self.changes.push(Change::Gesture(edit));
    }
    fn set(&mut self, i: usize, value: f32) {
        if !value.is_finite() {
            return;
        }
        let meta = self.entry.metadata;
        let raw = value.clamp(0., 1.);
        let x = meta
            .menu_index(i, raw.into())
            .and_then(|n| meta.menu_value(i, n))
            .map_or(raw, |v| v as f32);
        if self.values[i] == x {
            return;
        }
        let held = self.drag.is_some();
        if !held || self.drag.as_ref().is_some_and(|d| !d.started) {
            self.change(Edit::Begin(i));
            if let Some(d) = &mut self.drag {
                d.started = true;
            }
        }
        self.change(Edit::Set(i, x));
        if !held {
            self.change(Edit::End(i));
        }
    }

    fn step(&mut self, i: usize, by: f32, fine: bool) {
        let meta = self.entry.metadata;
        if let Some(n) = meta.menu_index(i, self.values[i].into()) {
            let next = n.saturating_add_signed(by.signum() as isize);
            if let Some(v) = meta.menu_value(i, next) {
                self.set(i, v as f32);
            }
        } else {
            self.set(i, self.values[i] + by * if fine { 0.001 } else { 0.01 });
        }
    }
    fn release(&mut self) {
        if let Some(d) = self.drag.take()
            && d.started
        {
            self.change(Edit::End(d.index));
        }
    }
    pub(super) fn cancel(&mut self) {
        self.release();
        if let Some(desk) = &mut self.desk {
            desk.cancel();
        }
        self.drain_desk_edits();
        self.menu = None;
        self.menu_cursor = None;
        self.typing = None;
        self.invalid = false;
        self.focus = Focus::None;
        self.click = None;
    }
    fn choose(&mut self, e: &'static Entry) {
        self.cancel();
        if e.index() != self.entry.index() {
            self.session.select(e);
            self.sync();
            self.changes.push(Change::Selection);
        }
        self.highlight = self
            .list
            .iter()
            .position(|x| x.index() == e.index())
            .unwrap_or_default();
    }
    fn jog(&mut self, d: Direction) {
        if let Some(e) = self.browser.neighbor(self.entry, d) {
            self.choose(e);
        }
    }
    fn save_preferences(&mut self, change: Setting) {
        self.warning = preferences::save(self.config.as_deref(), &mut self.browser, change)
            .err()
            .map(|_| "Could not save browser preferences");
    }
    fn search(&mut self) {
        self.cancel();
        if !self.geometry.browse {
            self.geometry.browse = true;
            self.resize(self.session.size());
        }
        self.focus = Focus::Search;
        self.filter(false);
    }

    fn click_target(&mut self, target: Target, reset: bool) {
        let previous = self.click.take();
        self.cancel();
        self.warning = None;
        match target {
            Target::None | Target::Notes => {}
            Target::Search => self.search(),
            Target::AllResults => {
                self.browser.collection = airwindows_manual::Collection::All;
                self.browser.category = None;
                self.browser.mono_only = false;
                self.search();
            }
            Target::Clear => {
                self.browser.query.clear();
                self.search();
            }
            Target::Menu(menu) => self.menu = Some(menu),
            Target::Browse => {
                self.geometry.browse = !self.geometry.browse;
                self.resize(self.session.size());
            }
            Target::Row(i) => {
                if let Some(e) = self.list.get(i) {
                    self.choose(e);
                }
            }
            Target::Jog(d) => self.jog(d),
            Target::Read => {
                self.read = !self.read;
                self.scroll = 0.;
            }
            Target::Bypass => self.set(BYPASS, 1. - self.values[BYPASS]),
            Target::Mono => self.set(MONO, 1. - self.values[MONO]),
            Target::Knob(i) | Target::Text(i) => {
                let now = Instant::now();
                let twice = previous.is_some_and(|(then, j)| {
                    j == i && now.duration_since(then) < Duration::from_millis(400)
                });
                self.focus = Focus::Knob(i);
                if reset || twice {
                    self.set(i, self.entry.default_value(i));
                } else if matches!(target, Target::Text(_))
                    || matches!(i, INPUT | OUTPUT)
                        && self.cursor[0]
                            > self
                                .geometry
                                .widgets()
                                .find(|(t, _)| *t == target)
                                .map_or(f32::MAX, |(_, r)| r.x + r.w - 68.)
                {
                    if self.entry.metadata.menu(i).is_some() {
                        self.menu = Some(Menu::Choices(i));
                    } else {
                        self.typing = Some(String::new());
                    }
                } else {
                    self.click = Some((now, i));
                    self.drag = Some(Drag {
                        index: i,
                        raw: self.values[i],
                        started: false,
                    });
                }
            }
            Target::Choice(i, n) => {
                if let Some(x) = self.entry.metadata.menu_value(i, n) {
                    self.set(i, x as f32);
                }
                self.focus = Focus::Knob(i);
            }
            Target::Collection(c) => {
                self.browser.collection = c;
                self.browser.category = None;
                self.browser.query.clear();
                self.save_preferences(Setting::Collection);
                self.filter(true);
            }
            Target::Category(c) => {
                self.browser.category = c;
                self.filter(true);
            }
            Target::Order => {
                self.browser.order = match self.browser.order {
                    Order::Alphabetical => Order::Chris,
                    Order::Chris => Order::Alphabetical,
                };
                self.save_preferences(Setting::Order);
                self.filter(true);
            }
            Target::Favorite => {
                let name = self.entry.metadata.name;
                let add = !self.favorite();
                if add {
                    self.browser.favorites.insert(name.into());
                } else {
                    self.browser.favorites.remove(name);
                }
                self.save_preferences(Setting::Favorite(name));
                self.filter(true);
            }
            Target::Startup => {
                self.warning = Some(
                    if preferences::remember(self.config.as_deref(), self.entry.metadata.name)
                        .is_ok()
                    {
                        "Startup effect saved"
                    } else {
                        "Could not save startup effect"
                    },
                );
            }
            Target::MonoOnly => {
                self.browser.mono_only = !self.browser.mono_only;
                self.save_preferences(Setting::MonoOnly);
                self.filter(true);
            }
            Target::Reset => {
                for i in 0..self.controls() {
                    self.set(i, self.entry.default_value(i));
                }
            }
            Target::Play if self.player.as_ref().is_some_and(|p| p.file) => {
                self.changes.push(Change::Player(Command::Play))
            }
            Target::Play => self.changes.push(Change::Player(Command::Open)),
            Target::Stop => self.changes.push(Change::Player(Command::Stop)),
            Target::Input => self.changes.push(Change::Player(Command::Input)),
        }
    }

    fn key(&mut self, event: &KeyboardEvent) -> bool {
        use NamedKey::{
            ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Backspace, Delete, End, Enter, Escape, Home,
            PageDown, PageUp, Tab,
        };
        if event.state != KeyState::Down || self.drag.is_some() {
            return false;
        }
        let key = &event.key;
        let fine = event.modifiers.shift();
        if event.modifiers.ctrl() || event.modifiers.meta() {
            if matches!(key,Key::Character(ch) if ch.eq_ignore_ascii_case("f")) {
                self.search();
                return true;
            }
            return false;
        }
        if *key == Key::Named(Escape)
            && (self.focus == Focus::Search
                || self.menu.is_some()
                || self.typing.is_some()
                || self.read)
        {
            if self.focus == Focus::Search {
                self.browser.query.clear();
                self.filter(true);
            } else if self.menu.is_none() && self.typing.is_none() {
                self.read = false;
                self.scroll = 0.;
            }
            self.cancel();
            return true;
        }
        if let Some(menu) = self.menu {
            let rows = self.menu_rows(menu);
            let n = rows.len();
            if n == 0 {
                return false;
            }
            let current = self
                .menu_cursor
                .or_else(|| rows.iter().position(|row| row.2))
                .unwrap_or(0);
            match key {
                Key::Named(ArrowUp | ArrowLeft) => self.menu_cursor = Some((current + n - 1) % n),
                Key::Named(ArrowDown | ArrowRight) => self.menu_cursor = Some((current + 1) % n),
                Key::Named(Home) => self.menu_cursor = Some(0),
                Key::Named(End) => self.menu_cursor = Some(n - 1),
                Key::Named(Enter) => self.click_target(rows[current].0, false),
                _ => return false,
            }
            return true;
        }
        if self.typing.is_none() {
            let target = match key {
                Key::Named(NamedKey::F4) => Some(Target::Menu(Menu::Collection)),
                Key::Named(NamedKey::F6) => Some(Target::Menu(Menu::Category)),
                Key::Named(NamedKey::F7) => Some(Target::Read),
                Key::Named(NamedKey::F10) => Some(Target::Menu(Menu::Options)),
                _ => None,
            };
            if let Some(target) = target {
                if matches!(target, Target::Menu(Menu::Collection | Menu::Category))
                    && !self.geometry.browse
                {
                    self.geometry.browse = true;
                    self.resize(self.session.size());
                }
                self.click_target(target, false);
                return true;
            }
        }
        if self.focus == Focus::Search {
            match key {
                Key::Named(ArrowUp | ArrowDown | PageUp | PageDown | Home | End) => {
                    let rows = self.geometry.rows();
                    let last = self.list.len().saturating_sub(1);
                    self.highlight = match key {
                        Key::Named(Home) => 0,
                        Key::Named(End) => last,
                        Key::Named(ArrowUp) => self.highlight.saturating_sub(1),
                        Key::Named(PageUp) => self.highlight.saturating_sub(rows),
                        Key::Named(PageDown) => (self.highlight + rows).min(last),
                        _ => (self.highlight + 1).min(last),
                    };
                    self.row = self
                        .row
                        .min(self.highlight)
                        .max((self.highlight + 1).saturating_sub(rows));
                }
                Key::Named(Enter) => {
                    if let Some(e) = self.list.get(self.highlight) {
                        self.choose(e);
                    } else if self.filtered() {
                        self.click_target(Target::AllResults, false);
                    }
                }
                Key::Named(Backspace) => {
                    self.browser.query.pop();
                    self.filter(false);
                }
                Key::Named(Delete) => {
                    self.browser.query.clear();
                    self.filter(false);
                }
                Key::Character(text) if self.browser.query.len() < 64 => {
                    self.browser.query.push_str(text);
                    self.filter(false);
                }
                Key::Named(Tab) => self.focus = Focus::None,
                _ => return false,
            }
            if *key != Key::Named(Tab) {
                return true;
            }
        }
        if matches!(key,Key::Character(ch) if ch=="/") && self.typing.is_none() {
            self.search();
            return true;
        }
        if self.console() && !matches!(self.focus, Focus::Knob(_)) {
            self.focus = Focus::Console;
            return self.route_desk(&Event::Keyboard(event.clone()), 1.);
        }
        if *key == Key::Named(Tab) {
            self.typing = None;
            let n = if self.read || self.console() {
                0
            } else {
                self.controls()
            };
            let ids = (0..n).chain([INPUT, OUTPUT]).collect::<Vec<_>>();
            let next = match (ids.iter().position(|&i| self.focus == Focus::Knob(i)), fine) {
                (None, true) => ids.len() - 1,
                (None, false) => 0,
                (Some(i), true) => (i + ids.len() - 1) % ids.len(),
                (Some(i), false) => (i + 1) % ids.len(),
            };
            self.focus = Focus::Knob(ids[next]);
            return true;
        }
        if let Focus::Knob(i) = self.focus {
            match key {
                Key::Named(ArrowUp | ArrowRight) => self.step(i, 1., fine),
                Key::Named(ArrowDown | ArrowLeft) => self.step(i, -1., fine),
                Key::Named(Home | Delete) => self.set(i, self.entry.default_value(i)),
                Key::Named(Enter) => {
                    if let Some(text) = &self.typing {
                        if text.is_empty() {
                            self.set(i, self.entry.default_value(i));
                        } else if let Some(x) = self.entry.parse(i, text) {
                            self.set(i, x);
                        } else {
                            self.invalid = true;
                            return true;
                        }
                        self.typing = None;
                    } else {
                        self.typing = Some(String::new());
                    }
                }
                Key::Named(Backspace) => {
                    self.typing.get_or_insert_default().pop();
                }
                Key::Character(s) => {
                    let text = self.typing.get_or_insert_default();
                    if text.len() < 30 {
                        text.push_str(s);
                    }
                }
                _ => return false,
            }
            self.invalid = false;
            return true;
        }
        match key {
            Key::Named(ArrowUp | ArrowLeft) => self.jog(Direction::Previous),
            Key::Named(ArrowDown | ArrowRight) => self.jog(Direction::Next),
            Key::Named(PageDown) => {
                self.scroll = (self.scroll + self.article().h - 24.).min(self.max_scroll)
            }
            Key::Named(PageUp) => self.scroll = (self.scroll - self.article().h + 24.).max(0.),
            _ => return false,
        }
        true
    }

    fn route_desk(&mut self, event: &Event, scale: f32) -> bool {
        if !self.console() {
            return false;
        }
        let Some(desk) = &mut self.desk else {
            return false;
        };
        let handled = desk.event(event, scale, self.geometry.body);
        self.drain_desk_edits();
        handled
    }

    pub(super) fn drain_desk_edits(&mut self) {
        if let Some(desk) = &mut self.desk {
            for edit in desk.edits() {
                self.change(edit);
            }
        }
    }

    pub(super) fn event(&mut self, event: &Event, scale: f32) -> bool {
        self.refresh_selection();
        match event {
            Event::Window(WindowEvent::Unfocused | WindowEvent::WillClose) => self.cancel(),
            Event::Window(WindowEvent::Focused) => {
                if self.config.is_some() {
                    let favorites = preferences::load(self.config.as_deref()).favorites;
                    if self.browser.favorites != favorites {
                        self.browser.favorites = favorites;
                        if self.browser.collection == airwindows_manual::Collection::Favorites {
                            self.filter(true);
                        }
                    }
                }
            }
            Event::Keyboard(k) => return self.key(k),
            Event::Mouse(MouseEvent::CursorMoved {
                position,
                modifiers,
            }) => {
                let next = [position.x as f32 / scale, position.y as f32 / scale];
                let prev = std::mem::replace(&mut self.cursor, next);
                if next != prev {
                    self.menu_cursor = None;
                }
                if let Some(drag) = &mut self.drag {
                    let speed = if modifiers.shift() { 0.1 } else { 1. };
                    let delta = (next[0] - prev[0] + prev[1] - next[1]) * speed / 172.;
                    if delta != 0. {
                        self.click = None;
                    }
                    drag.raw = (drag.raw + delta).clamp(0., 1.);
                    let (i, x) = (drag.index, drag.raw);
                    self.set(i, x);
                } else if self.menu.is_none() {
                    self.route_desk(event, scale);
                }
            }
            Event::Mouse(MouseEvent::ButtonPressed {
                button: MouseButton::Left,
                modifiers,
            }) => {
                if self.menu.is_none() && self.console() && self.geometry.body.contains(self.cursor)
                {
                    self.release();
                    self.typing = None;
                    self.focus = Focus::Console;
                    return self.route_desk(event, scale);
                }
                self.click_target(self.target(), modifiers.alt());
            }
            Event::Mouse(MouseEvent::ButtonReleased {
                button: MouseButton::Left,
                ..
            }) => {
                self.release();
                self.route_desk(event, scale);
            }
            Event::Mouse(MouseEvent::CursorLeft) => {
                if self.drag.is_none() {
                    self.cursor = [-1.; 2];
                }
                self.route_desk(event, scale);
            }
            Event::Mouse(MouseEvent::WheelScrolled { delta, modifiers })
                if self.menu.is_none() && self.drag.is_none() =>
            {
                let by = match delta {
                    ScrollDelta::Lines { y, .. } => *y,
                    ScrollDelta::Pixels { y, .. } => *y / 24.,
                };
                if by == 0. || !by.is_finite() {
                    return false;
                }
                if self.geometry.browse && self.cursor[0] < LEFT {
                    let rows = by.abs().ceil().min(600.) as usize;
                    self.row = if by > 0. {
                        self.row.saturating_sub(rows)
                    } else {
                        (self.row + rows).min(self.last_row())
                    };
                } else if self.console() && self.geometry.body.contains(self.cursor) {
                    return self.route_desk(event, scale);
                } else {
                    match self.target() {
                        Target::Knob(i) | Target::Text(i) => self.step(i, by, modifiers.shift()),
                        Target::Notes => {
                            self.scroll = (self.scroll - by * ROW).clamp(0., self.max_scroll)
                        }
                        _ => return false,
                    }
                }
            }
            Event::Mouse(MouseEvent::DragDropped {
                data: DropData::Files(files),
                ..
            }) if self.player.is_some() => {
                if let Some(path) = files.first() {
                    self.changes
                        .push(Change::Player(Command::File(path.clone())));
                }
            }
            _ => return false,
        }
        true
    }
}
