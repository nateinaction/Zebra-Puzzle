//! Enabled tile sets that cannot fill a board: working it out, and the panel
//! that says so and why.

use std::sync::OnceLock;

use leptos::prelude::*;
use zebra_core::params::MIN_CATEGORIES;
use zebra_core::tiles::{
    builtin_ids, builtin_sets, clashing_sets, largest_board, max_positions, Art, SetClash,
};
use zebra_data::{all_tile_sets, PlayerData};
use zebra_text::Arg;

use crate::art::art_view;
use crate::i18n::I18n;
use crate::storage::{commit, Notice};
use crate::ui::say_text;

/// The most pairs the panel lists; past that the reason is clear enough.
const MAX_LISTED: usize = 6;

/// Too few enabled families can share a board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortage {
    /// How many categories the board has.
    pub needed: usize,
    /// How many the enabled sets can fill.
    pub available: usize,
    /// The enabled sets that cannot be on one board.
    pub clashes: Vec<SetClash<'static>>,
}

impl Shortage {
    /// The other enabled sets that `id` cannot be on a board with.
    pub fn clashing_with<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'static str> + 'a {
        self.clashes.iter().filter_map(move |clash| {
            if clash.first == id {
                Some(clash.second)
            } else if clash.second == id {
                Some(clash.first)
            } else {
                None
            }
        })
    }
}

/// True when `enabled` contains every built-in set id exactly once.
fn is_all_builtin(enabled: &[String]) -> bool {
    let all = builtin_ids();
    enabled.len() == all.len() && all.iter().all(|id| enabled.iter().any(|e| e == id))
}

/// Cached maximum categories when every built-in set is enabled.
fn all_sets_max_categories() -> u8 {
    static MAX: OnceLock<u8> = OnceLock::new();
    *MAX.get_or_init(|| {
        u8::try_from(largest_board(builtin_sets(), builtin_ids())).unwrap_or(u8::MAX)
    })
}

/// Cached maximum positions when every built-in set is enabled.
fn all_sets_max_positions() -> u8 {
    static MAX: OnceLock<u8> = OnceLock::new();
    *MAX.get_or_init(|| max_positions(builtin_sets(), builtin_ids()))
}

/// The most categories a board can have with these sets on.
#[must_use]
pub fn most_categories(enabled: &[String]) -> u8 {
    if is_all_builtin(enabled) {
        return all_sets_max_categories();
    }
    let ids: Vec<&str> = enabled.iter().map(String::as_str).collect();
    u8::try_from(largest_board(builtin_sets(), &ids)).unwrap_or(u8::MAX)
}

/// The most positions a board can have with these sets on.
#[must_use]
pub fn most_positions(enabled: &[String]) -> u8 {
    if is_all_builtin(enabled) {
        return all_sets_max_positions();
    }
    let ids: Vec<&str> = enabled.iter().map(String::as_str).collect();
    max_positions(builtin_sets(), &ids)
}

/// Why `enabled` cannot fill a board with this many categories, or `None` when
/// it can. Fewer than [`MIN_CATEGORIES`] is another problem, not this one.
#[must_use]
pub fn shortage(enabled: &[String], categories: u8) -> Option<Shortage> {
    let most = most_categories(enabled);
    if categories < MIN_CATEGORIES || categories <= most {
        return None;
    }
    let ids: Vec<&str> = enabled.iter().map(String::as_str).collect();
    Some(Shortage {
        needed: usize::from(categories),
        available: usize::from(most),
        clashes: clashing_sets(builtin_sets(), &ids),
    })
}

/// Parses a categories text field using the single shared rule across screens.
#[must_use]
pub fn parse_categories(text: &str) -> Option<u8> {
    text.trim().parse::<u8>().ok()
}

/// Turns every built-in tile set on or off and saves the player's data.
pub fn set_all_sets(data: RwSignal<PlayerData>, notice: RwSignal<Option<Notice>>, on: bool) {
    let mut next = data.get_untracked();
    next.tile_sets.enabled = if on { all_tile_sets() } else { Vec::new() };
    commit(data, notice, next);
}

/// Shared reactive view of how big a board the enabled tile sets can fill, and
/// whether they fall short of the currently chosen category count.
#[derive(Clone, Copy)]
pub struct TileAvailability {
    wanted_categories: RwSignal<Option<u8>>,
    short: Memo<Option<Shortage>>,
    most_categories: Memo<u8>,
    most_positions: Memo<u8>,
}

impl TileAvailability {
    /// Builds the shared memos against `data` for an initial category count.
    #[must_use]
    pub fn new(data: RwSignal<PlayerData>, initial_categories: Option<u8>) -> Self {
        let wanted_categories = RwSignal::new(initial_categories);
        let short = Memo::new(move |_| {
            let wanted = wanted_categories.get()?;
            data.with(|d| shortage(&d.tile_sets.enabled, wanted))
        });
        let max_cats = Memo::new(move |_| data.with(|d| most_categories(&d.tile_sets.enabled)));
        let max_pos = Memo::new(move |_| data.with(|d| most_positions(&d.tile_sets.enabled)));
        Self {
            wanted_categories,
            short,
            most_categories: max_cats,
            most_positions: max_pos,
        }
    }

    /// Updates the target category count from a parsed number.
    pub fn set_wanted_categories(self, categories: Option<u8>) {
        self.wanted_categories.set(categories);
    }

    /// Parses a raw form text input and updates the target category count.
    pub fn set_wanted_from_text(self, text: &str) {
        self.wanted_categories.set(parse_categories(text));
    }

    /// Active tile shortage for the target category count, if any.
    #[must_use]
    pub const fn short(self) -> Memo<Option<Shortage>> {
        self.short
    }

    /// Maximum categories the currently enabled tile sets can fill.
    #[must_use]
    pub const fn most_categories(self) -> Memo<u8> {
        self.most_categories
    }

    /// Maximum positions the currently enabled tile sets can fill.
    #[must_use]
    pub const fn most_positions(self) -> Memo<u8> {
        self.most_positions
    }
}

/// The message id of a set's name.
#[must_use]
pub fn name_key(id: &str) -> String {
    if id == "shapes" {
        "tileset-shapes".to_string()
    } else {
        format!("family-{id}")
    }
}

/// Accessible names of the shared tiles in a clash, in the active language, so
/// screen-reader users learn which tiles collide (ADR 0001 / ADR 0013).
fn shared_tile_names(i18n: I18n, set_id: &str, shared: &[&Art]) -> String {
    let lang = i18n.language();
    let Some(set) = builtin_sets().iter().find(|s| s.id == set_id) else {
        return String::new();
    };
    let names: Vec<&str> = shared
        .iter()
        .filter_map(|art| {
            set.families
                .iter()
                .flat_map(|f| &f.tiles)
                .find(|t| &t.art == *art)
                .map(|t| t.names.get(lang).text.as_str())
        })
        .collect();
    if names.is_empty() {
        String::new()
    } else {
        format!(": {}", names.join(", "))
    }
}

/// What is wrong, and which sets share which tiles.
#[must_use]
pub fn shortage_view(i18n: I18n, short: &Shortage) -> impl IntoView {
    let counts = [
        ("needed", Arg::from(short.needed)),
        ("available", Arg::from(short.available)),
    ];
    let pairs = short
        .clashes
        .iter()
        .take(MAX_LISTED)
        .map(|clash| {
            let names = [clash.first, clash.second].map(|id| i18n.say(&name_key(id), &[]));
            let [first, second] = names;
            let pair = i18n.say(
                "tileset-pair",
                &[("first", Arg::from(first)), ("second", Arg::from(second))],
            );
            let tile_names = shared_tile_names(i18n, clash.first, &clash.shared);
            let art = clash.shared.iter().map(|art| art_view(art)).collect_view();
            view! {
                <li>
                    <span>{pair}<span class="visually-hidden">{tile_names}</span></span>
                    <span class="shortage-art" aria-hidden="true">{art}</span>
                </li>
            }
        })
        .collect_view();
    let extra = short.clashes.len().saturating_sub(MAX_LISTED);
    let more = (extra > 0).then(|| {
        view! {
            <p class="help">{i18n.say("tileset-clash-more", &[("count", Arg::from(extra))])}</p>
        }
    });
    let explained = (!short.clashes.is_empty()).then(|| {
        view! {
            <p>{say_text(i18n, "tileset-clash")}</p>
            <ul>{pairs}</ul>
            {more}
        }
    });
    view! {
        <p class="shortage-title">{say_text(i18n, "tileset-short-title")}</p>
        <p>{i18n.say("setup-error-tiles", &counts)}</p>
        {explained}
    }
}

#[cfg(test)]
mod tests {
    use super::{most_categories, most_positions, shortage};
    use zebra_core::tiles::{builtin_ids, builtin_sets, largest_board, MIN_FAMILY_SIZE};
    use zebra_data::all_tile_sets;

    fn sets(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_string()).collect()
    }

    #[test]
    fn every_set_together_fills_the_largest_board() {
        let all = all_tile_sets();
        let expected_cats =
            u8::try_from(largest_board(builtin_sets(), builtin_ids())).expect("fits u8");
        assert_eq!(most_categories(&all), expected_cats);
        assert_eq!(shortage(&all, expected_cats), None);
        assert_eq!(
            most_positions(&all),
            u8::try_from(MIN_FAMILY_SIZE).expect("fits u8")
        );
    }

    #[test]
    fn duplicate_or_unknown_ids_never_spoof_the_all_sets_fast_path() {
        let bogus = vec!["music".to_string(); builtin_ids().len()];
        assert_eq!(most_categories(&bogus), 1);
    }

    #[test]
    fn the_most_categories_follows_the_sets_that_are_on() {
        assert_eq!(most_categories(&[]), 0);
        assert_eq!(most_categories(&sets(&["music", "sports"])), 2);
        // Two that share a tile count once, and the shapes fill six by color.
        assert_eq!(most_categories(&sets(&["ungulates", "herbivores"])), 1);
        assert_eq!(most_categories(&sets(&["music", "shapes"])), 7);
    }

    #[test]
    fn a_shortage_names_the_sets_that_clash() {
        let on = sets(&["ungulates", "herbivores", "music"]);
        let short = shortage(&on, 3).expect("only two can share a board");
        assert_eq!((short.needed, short.available), (3, 2));
        let with: Vec<&str> = short.clashing_with("herbivores").collect();
        assert_eq!(with, ["ungulates"]);
        assert_eq!(short.clashing_with("music").count(), 0);
    }

    #[test]
    fn too_few_sets_is_a_shortage_without_a_clash() {
        let short = shortage(&sets(&["music"]), 4).expect("one is too few");
        assert!(short.clashes.is_empty());
        assert_eq!(shortage(&[], 4).map(|s| s.available), Some(0));
    }

    #[test]
    fn many_clashes_leave_a_positive_overflow_count_past_max_listed() {
        let short = shortage(&all_tile_sets(), 42).expect("42 exceeds 41");
        assert!(short.clashes.len() > super::MAX_LISTED);
    }

    #[test]
    fn parse_categories_trims_valid_numbers_and_returns_none_for_blank_input() {
        assert_eq!(super::parse_categories("4"), Some(4));
        assert_eq!(super::parse_categories(" 12 "), Some(12));
        assert_eq!(super::parse_categories(""), None);
        assert_eq!(super::parse_categories("   "), None);
        assert_eq!(super::parse_categories("abc"), None);
    }

    #[test]
    fn below_minimum_categories_is_not_a_tile_shortage() {
        for categories in [0, 1, 2] {
            assert_eq!(shortage(&[], categories), None, "{categories}");
        }
        // Any category count at or above MIN_CATEGORIES beyond what the sets
        // supply is a shortage rather than a hardcoded engine ceiling.
        assert_eq!(
            shortage(&all_tile_sets(), 42).map(|s| s.available),
            Some(41)
        );
    }
}
