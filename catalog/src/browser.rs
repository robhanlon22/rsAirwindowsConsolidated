//! Browsing, filtering and wrapping navigation are shared by native views.
use crate::{Entry, entries};
use std::collections::BTreeSet;

/// Original collections plus the console desks and a user's favorites.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Collection {
    /// Every linked effect.
    All,
    /// Chris Johnson's starting selection.
    #[default]
    Recommended,
    /// A short selection of essentials.
    Basic,
    /// The Latest collection at the pinned revision.
    Latest,
    /// Effects that have a custom console editor.
    Desks,
    /// Canonical names selected by the user.
    Favorites,
}

impl Collection {
    /// Menu order.
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Recommended,
        Self::Basic,
        Self::Latest,
        Self::Desks,
        Self::Favorites,
    ];
    /// Stable label used in the menu and preferences.
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All effects",
            Self::Recommended => "Recommended",
            Self::Basic => "Basic",
            Self::Latest => "Latest",
            Self::Desks => "Console desks",
            Self::Favorites => "Favorites",
        }
    }
}
/// Within-category ordering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// Sort by canonical name.
    #[default]
    Alphabetical,
    /// Follow the Airwindopedia ranking.
    Chris,
}
/// Direction of a jog button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Move toward the beginning.
    Previous,
    /// Move toward the end.
    Next,
}
/// One window's browsing choices, independent of the current audio effect.
#[derive(Clone, Debug, Default)]
pub struct Browser {
    /// Visible set.
    pub collection: Collection,
    /// Optional category restriction.
    pub category: Option<&'static str>,
    /// Within-category order.
    pub order: Order,
    /// Case-insensitive search terms, matched against names, categories and controls.
    pub query: String,
    /// Saved effect names.
    pub favorites: BTreeSet<String>,
    /// Restrict results to processors suitable for a mono signal.
    pub mono_only: bool,
}

impl Browser {
    /// Return the visible list in jog order. Call on the UI thread.
    pub fn results(&self) -> Vec<&'static Entry> {
        let query = self.query.to_ascii_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        let mut list: Vec<_> = entries()
            .filter(|e| {
                if (self.mono_only && !e.mono) || self.category.is_some_and(|cat| e.category != cat)
                {
                    return false;
                }
                if self.collection == Collection::Favorites {
                    if !self.favorites.contains(e.metadata.name) {
                        return false;
                    }
                } else if !e.belongs(self.collection) {
                    return false;
                }
                if terms.is_empty() {
                    return true;
                }
                let name = e.metadata.plugin_name().to_ascii_lowercase();
                let category = e.category.to_ascii_lowercase();
                terms.iter().all(|&term| {
                    name.contains(term)
                        || category.contains(term)
                        || e.metadata
                            .params
                            .iter()
                            .any(|p| p.name.to_ascii_lowercase().contains(term))
                })
            })
            .collect();
        list.sort_by_key(|e| {
            (
                e.category,
                if self.order == Order::Chris {
                    e.order
                } else {
                    0
                },
                e.metadata.name,
            )
        });
        list
    }
    /// Move one step, wrapping inside the filter. Empty results keep the current sound.
    pub fn neighbor(&self, current: &Entry, direction: Direction) -> Option<&'static Entry> {
        let list = self.results();
        let pos = list.iter().position(|e| e.index == current.index);
        let index = match (direction, pos) {
            (Direction::Previous, Some(i)) if i > 0 => i - 1,
            (Direction::Previous, _) => list.len().checked_sub(1)?,
            (Direction::Next, Some(i)) if i + 1 < list.len() => i + 1,
            (Direction::Next, _) => 0,
        };
        list.get(index).copied()
    }
}
