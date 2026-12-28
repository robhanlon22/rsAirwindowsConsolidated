//! The suite's GPUI controls, searchable directory and console desks.
//! Only native format adapters and the standalone application link this crate.
#![forbid(unsafe_code)]
mod geometry;
mod input;
mod paint;
mod preferences;
#[cfg(test)]
mod tests;
mod window;
pub use window::Editor;

use airwindows_editor::{Console, Rect};
use airwindows_manual::{Browser, Collection, Entry, Order};
use airwindows_panel::Edit;
use geometry::{Geometry, Menu, Target};
use rs_consolidated::{COUNT, INPUT, Session};
use std::{path::PathBuf, time::Instant};

/// Messages to the host UI thread, after the editor releases its mutable borrow.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// A normalized control gesture, already applied to the shared state.
    Gesture(Edit),
    /// The user picked an effect. Requery host control names, values and latency.
    Selection,
    /// A standalone audio command.
    Player(Command),
}

/// Standalone actions. Files and devices are opened outside the view and audio thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Prompt for a wave file.
    Open,
    /// Load a dropped wave file.
    File(PathBuf),
    /// Play or pause the current wave file.
    Play,
    /// Monitor the default audio input.
    Input,
    /// Stop playback or monitoring.
    Stop,
}
/// Status supplied to the optional standalone transport.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Playback {
    /// Current source, status or last error.
    pub label: String,
    /// Whether playback is running.
    pub playing: bool,
    /// Whether a WAV is available.
    pub file: bool,
    /// Whether input monitoring is active.
    pub monitoring: bool,
}

/// Construct a plug-in instance using the user's startup effect. Call off the audio thread.
pub fn session() -> Session {
    Session::new(preferences::startup())
}

#[derive(Debug)]
struct Drag {
    index: usize,
    raw: f32,
    started: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Focus {
    None,
    Search,
    Knob(usize),
    Button(Target),
    Console,
}

struct View {
    session: Session,
    geometry: Geometry,
    generation: u64,
    selection: u64,
    entry: &'static Entry,
    desk: Option<Console>,
    browser: Browser,
    list: Vec<&'static Entry>,
    row: usize,
    highlight: usize,
    menu: Option<Menu>,
    menu_targets: Vec<Target>,
    menu_cursor: Option<usize>,
    focus: Focus,
    cursor: [f32; 2],
    drag: Option<Drag>,
    click: Option<(Instant, usize)>,
    typing: Option<String>,
    invalid: bool,
    read: bool,
    notes: Option<paint::Notes>,
    scroll: f32,
    max_scroll: f32,
    custom: String,
    values: [f32; COUNT],
    peaks: [f32; 4],
    changes: Vec<Change>,
    player: Option<Playback>,
    warning: Option<&'static str>,
    config: Option<PathBuf>,
}

impl View {
    fn new(session: Session, player: Option<Playback>, config: Option<PathBuf>) -> Self {
        let entry = session.entry();
        let geometry = Geometry::new(session.size(), true, player.is_some());
        let mut browser = preferences::load(config.as_deref());
        let in_favorites = browser.collection == Collection::Favorites
            && browser.favorites.contains(entry.metadata.name);
        if entry.console && !in_favorites && !entry.belongs(browser.collection) {
            browser.collection = Collection::Desks;
        }
        let mut view = Self {
            generation: session.generation(),
            selection: session.selection(),
            entry,
            geometry,
            desk: None,
            browser,
            list: Vec::new(),
            row: 0,
            highlight: 0,
            menu: None,
            menu_targets: Vec::new(),
            menu_cursor: None,
            focus: Focus::None,
            cursor: [-1.; 2],
            drag: None,
            click: None,
            typing: None,
            invalid: false,
            read: false,
            notes: None,
            scroll: 0.,
            max_scroll: 0.,
            custom: String::new(),
            values: [0.; COUNT],
            peaks: [0.; 4],
            changes: Vec::new(),
            session,
            player,
            warning: None,
            config,
        };
        view.sync();
        view.filter(true);
        if view.selected_row().is_none() {
            view.browser.collection = Collection::All;
            view.filter(true);
        }
        view
    }

    fn sync(&mut self) {
        self.cancel();
        self.generation = self.session.generation();
        self.selection = self.session.selection();
        self.entry = self.session.entry();
        self.values = std::array::from_fn(|i| self.session.value(i));
        self.desk = self
            .entry
            .console
            .then(|| Console::new(self.session.panel()))
            .flatten();
        self.notes = None;
        self.custom = preferences::notes(self.config.as_deref(), self.entry.metadata.name);
        self.scroll = 0.;
        self.read = false;
    }

    fn selected_row(&self) -> Option<usize> {
        self.list
            .iter()
            .position(|e| e.index() == self.entry.index())
    }

    // Selecting a result doesn't change the list. Keep the row under the
    // pointer and scroll only as far as needed for an offscreen selection.
    fn reveal_selection(&mut self) {
        if let Some(row) = self.selected_row() {
            self.reveal(row);
        }
    }

    fn reveal(&mut self, row: usize) {
        self.highlight = row;
        self.row = self
            .row
            .min(row)
            .max((row + 1).saturating_sub(self.geometry.rows()));
    }

    fn filter(&mut self, reveal: bool) {
        self.list = self.browser.results();
        self.highlight = if reveal {
            self.selected_row().unwrap_or(0)
        } else {
            0
        };
        self.row = self
            .highlight
            .saturating_sub(self.geometry.rows() / 2)
            .min(self.last_row());
    }
    fn last_row(&self) -> usize {
        self.list.len().saturating_sub(self.geometry.rows())
    }
    fn refresh_selection(&mut self) -> bool {
        let generation = self.session.generation();
        if self.generation == generation {
            return false;
        }
        if self.selection == self.session.selection() {
            // Re-activation at a different sample rate must not dismiss a
            // search, close the guide or break a gesture on a setup menu.
            self.generation = generation;
        } else {
            self.sync();
            self.reveal_selection();
        }
        true
    }
    fn tick(&mut self, scale: f32) -> bool {
        let mut dirty = self.refresh_selection();
        // Drain every reading behind the Guide so reopening Controls
        // immediately shows the current history without replaying a backlog.
        let desk_changed = self.desk.as_mut().is_some_and(Console::refresh);
        dirty |= desk_changed && !self.read;
        for (i, value) in self.values.iter_mut().enumerate() {
            let x = self.session.value(i);
            if *value != x {
                *value = x;
                dirty |= !self.read || i >= INPUT;
            }
        }
        let before = self.peaks;
        for (value, instant) in self.peaks.iter_mut().zip(self.session.take_peaks()) {
            let x = instant.max(*value * 0.86);
            let x = if x < 0.000_5 { 0. } else { x };
            *value = x;
        }
        dirty || (before != self.peaks && scale > 0. && self.levels_changed(before, scale))
    }
    fn resize(&mut self, size: rs_consolidated::EditorSize) {
        let visible = (self.row..self.row + self.geometry.rows()).contains(&self.highlight);
        self.geometry = Geometry::new(size, self.geometry.browse, self.player.is_some());
        self.row = self.row.min(self.last_row());
        if visible {
            self.reveal(self.highlight);
        }
    }
    fn filtered(&self) -> bool {
        self.browser.collection != Collection::All
            || self.browser.category.is_some()
            || self.browser.mono_only
    }

    fn favorite(&self) -> bool {
        self.browser.favorites.contains(self.entry.metadata.name)
    }
    fn controls(&self) -> usize {
        self.entry.metadata.params.len()
    }
    fn console(&self) -> bool {
        self.desk.is_some() && !self.read
    }
    fn article(&self) -> Rect {
        self.geometry
            .article(if self.read { 0 } else { self.controls() })
    }
    fn menu_rows(&self, menu: Menu) -> Vec<(Target, String, bool)> {
        match menu {
            Menu::Collection => Collection::ALL
                .into_iter()
                .map(|c| {
                    (
                        Target::Collection(c),
                        c.label().into(),
                        self.browser.collection == c,
                    )
                })
                .collect(),
            Menu::Category => {
                let cats = airwindows_manual::entries()
                    .map(|e| e.category)
                    .collect::<std::collections::BTreeSet<_>>();
                std::iter::once((
                    Target::Category(None),
                    "All categories".into(),
                    self.browser.category.is_none(),
                ))
                .chain(cats.into_iter().map(|c| {
                    (
                        Target::Category(Some(c)),
                        c.into(),
                        self.browser.category == Some(c),
                    )
                }))
                .collect()
            }
            Menu::Options => vec![
                (
                    Target::Startup,
                    format!("Start with {}", self.entry.metadata.name),
                    false,
                ),
                (
                    Target::Order,
                    "Chris’s order".into(),
                    self.browser.order == Order::Chris,
                ),
                (
                    Target::MonoOnly,
                    "Mono-compatible only".into(),
                    self.browser.mono_only,
                ),
                (Target::Reset, "Reset effect controls".into(), false),
            ],
            Menu::Choices(i) => self.entry.metadata.menu(i).map_or_else(Vec::new, |m| {
                let choice = m.index(self.values[i]);
                m.labels
                    .iter()
                    .enumerate()
                    .map(|(n, &name)| (Target::Choice(i, n), name.into(), choice == n))
                    .collect()
            }),
        }
    }
}
