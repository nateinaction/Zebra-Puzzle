//! Enabled tile sets that cannot fill a board: working it out, and the panel
//! that says so and why.

use leptos::prelude::*;
use zebra_core::grid::MAX_CATEGORIES;
use zebra_core::params::MIN_CATEGORIES;
use zebra_core::tiles::{builtin_ids, builtin_sets, clashing_sets, largest_board, SetClash};
use zebra_text::Arg;

use crate::art::art_view;
use crate::i18n::I18n;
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

/// The most categories a board can have with these sets on.
#[must_use]
pub fn most_categories(enabled: &[String]) -> u8 {
    // The form asks this as the page opens, so do not build every tile to
    // answer for all the sets, which is what the largest board is.
    if enabled.len() == builtin_ids().len() {
        return MAX_CATEGORIES;
    }
    let ids: Vec<&str> = enabled.iter().map(String::as_str).collect();
    u8::try_from(largest_board(builtin_sets(), &ids))
        .map_or(MAX_CATEGORIES, |n| n.min(MAX_CATEGORIES))
}

/// Why `enabled` cannot fill a board with this many categories, or `None` when
/// it can. A number that no board can have is another problem, not this one.
#[must_use]
pub fn shortage(enabled: &[String], categories: u8) -> Option<Shortage> {
    let possible = (MIN_CATEGORIES..=MAX_CATEGORIES).contains(&categories);
    let most = most_categories(enabled);
    if !possible || categories <= most {
        return None;
    }
    let ids: Vec<&str> = enabled.iter().map(String::as_str).collect();
    Some(Shortage {
        needed: usize::from(categories),
        available: usize::from(most),
        clashes: clashing_sets(builtin_sets(), &ids),
    })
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
            let art = clash.shared.iter().map(|art| art_view(art)).collect_view();
            view! { <li><span>{pair}</span><span class="shortage-art" aria-hidden="true">{art}</span></li> }
        })
        .collect_view();
    let explained = (!short.clashes.is_empty()).then(|| {
        view! {
            <p>{say_text(i18n, "tileset-clash")}</p>
            <ul>{pairs}</ul>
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
    use super::{most_categories, shortage};
    use zebra_core::grid::MAX_CATEGORIES;
    use zebra_data::all_tile_sets;

    fn sets(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_string()).collect()
    }

    #[test]
    fn every_set_together_fills_the_largest_board() {
        let all = all_tile_sets();
        assert_eq!(most_categories(&all), MAX_CATEGORIES);
        assert_eq!(shortage(&all, MAX_CATEGORIES), None);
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
    fn a_board_of_an_impossible_size_is_not_a_shortage() {
        for categories in [0, 2, 42, u8::MAX] {
            assert_eq!(shortage(&[], categories), None, "{categories}");
        }
    }
}
