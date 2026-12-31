//! Trying one branch of an Either clue: a reminder, for as long as the path
//! lasts, of what is being supposed, with an offer to place the second tile
//! once the first is placed.
//!
//! It says nothing when the two tiles cannot meet. Spotting that a path has
//! failed is the player's part (ADR 0009).

use leptos::prelude::*;
use zebra_core::clue::{Branch, Clue};
use zebra_core::grid::Tile;
use zebra_core::play::{Action, Meeting};
use zebra_core::tiles::Family;
use zebra_text::Arg;

use crate::art::tile_art;
use crate::dom::focus_soon;
use crate::game::cell_id;
use crate::i18n::I18n;
use crate::ui::{boxed_ev, boxed_fn, say_text};

/// A branch of an Either clue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BranchOf {
    /// Index of the clue in the puzzle's clue list.
    pub clue: usize,
    /// Which of its branches.
    pub branch: Branch,
}

/// What the reminder needs from the page.
#[derive(Clone, Copy)]
pub struct BranchTrial {
    /// The two tiles supposed to share a position, while a branch is tried.
    pub pair: Memo<Option<(Tile, Tile)>>,
    /// How far those two tiles are from sharing one.
    pub meeting: Memo<Option<Meeting>>,
    /// Tile families drawn for each category.
    pub families: StoredValue<Vec<Family>>,
    /// A clue's sentence, in the language in force.
    pub sentence: Callback<Clue, String>,
    /// A tile's name, in the language in force.
    pub name: Callback<Tile, String>,
    /// Makes a move.
    pub on_action: Callback<Action>,
}

/// Where the reminder sits. Both copies exist and the styles show one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Over the clues, where the rail has no caption (portrait, short landscape).
    Top,
    /// Under the caption of the clue rail.
    Caption,
}

impl Place {
    const fn attr(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Caption => "caption",
        }
    }
}

/// `a = b`, drawn. The words beside it say the same.
#[must_use]
pub fn equation(families: StoredValue<Vec<Family>>, a: Tile, b: Tile) -> impl IntoView {
    view! {
        <span class="equation" aria-hidden="true">
            <span class="branch-art">{tile_art(families, a)}</span>
            "="
            <span class="branch-art">{tile_art(families, b)}</span>
        </span>
    }
}

/// The reminder. Nothing while no branch is being tried.
#[must_use]
pub fn reminder(trial: BranchTrial, place: Place, i18n: I18n) -> impl IntoView {
    move || {
        trial.pair.get().map(|(a, b)| {
            let words = move || trial.sentence.run(Clue::Vertical(a, b));
            view! {
                <div class="branch-trial" data-at=place.attr()>
                    {equation(trial.families, a, b)}
                    <span class="branch-trial-words">
                        <strong>{say_text(i18n, "branch-trying")}</strong>
                        " "
                        <span class="branch-trial-sentence">{boxed_fn(Box::new(words))}</span>
                    </span>
                    {next_move(trial, i18n)}
                </div>
            }
        })
    }
}

fn next_move(trial: BranchTrial, i18n: I18n) -> impl IntoView {
    let note = move |id: &'static str| {
        view! { <span class="branch-trial-note">{say_text(i18n, id)}</span> }.into_any()
    };
    move || match trial.meeting.get() {
        Some(Meeting::Unplaced) => note("branch-unplaced"),
        Some(Meeting::Together) => note("branch-together"),
        None | Some(Meeting::Failed) => ().into_any(),
        Some(Meeting::Open { tile, cell }) => {
            let label = move || {
                let name = trial.name.run(tile);
                i18n.say(
                    "branch-place",
                    &[
                        ("tile", Arg::from(&name)),
                        ("position", Arg::from(cell.position + 1)),
                    ],
                )
            };
            let choose = Action::Choose {
                cell,
                tile: tile.index,
            };
            let place = move |_| {
                trial.on_action.run(choose);
                // The move takes this button away, so focus goes to the cell.
                focus_soon(cell_id(
                    usize::from(cell.category),
                    usize::from(cell.position),
                ));
            };
            view! {
                <button
                    type="button"
                    class="branch-place"
                    on:click=boxed_ev(Box::new(place))
                >
                    <span class="branch-art" aria-hidden="true">{tile_art(trial.families, tile)}</span>
                    <span>{boxed_fn(Box::new(label))}</span>
                </button>
            }
            .into_any()
        }
    }
}
