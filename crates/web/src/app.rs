//! The page: a `role=grid` board with roving focus, a popover per tile, a
//! live-region announcer and the clue list.
//!
//! The board's structure never changes during play: Cell and candidate nodes
//! are updated in place, never moved or rebuilt, because the browser drops
//! focus from a node that moves (see the spike).

use std::time::Duration;

use leptos::prelude::*;
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::JsCast;
use zebra_core::clue::Clue;
use zebra_core::generate::{generate, GenerateError};
use zebra_core::grid::Tile;
use zebra_core::params::Params;
use zebra_core::play::{Action, CellContent, CellId, CellView, Failure, Outcome, Play, Status};
use zebra_core::tiles::{builtin_sets, draw_families, Family, Name};

use zebra_data::{record, record_time, time_key, ClueView, GameResult, PlayerData};
use zebra_text::Arg;

use crate::art::art_view;
use crate::clue_dock::ClueDock;
use crate::clues::{self, Mode};
use crate::config::{parse_query, seed_hex, Config};
use crate::data_panel::DataPanel;
use crate::dom::{focus_id, focus_soon, is_portrait};
use crate::feedback::Feedback;
use crate::game;
use crate::game::{
    candidate_id, cell_id, parse_id, reach_attr, step_cell, tile_status, Focused, Step, TileStatus,
};
use crate::i18n::{initial_language, I18n, Texts};
use crate::settings::SettingsScreen;
use crate::setup::{family_key, Planned};
use crate::setup_screen::SetupScreen;
use crate::sound::{self, Cue};
use crate::storage::{self, commit, Notice};
use crate::teach::{Topic, NOTE_BOARD, NOTE_WARNING};
use crate::teach_view::{Explainer, HelpPage, Note};
use crate::timer::{self, clock};
use crate::toast::{Toaster, Toasts};
use crate::toolbar::{apply_to_document, Screen, TopBar};

/// Everything chosen before the first frame.
struct Setup {
    config: Config,
    play: Play,
    families: Vec<Family>,
}

/// An index as the core's `u8`; boards are far smaller than 256, so the
/// saturating fallback is never reached and could only fail to match.
fn small(n: usize) -> u8 {
    u8::try_from(n).unwrap_or(u8::MAX)
}

/// A boolean as the `"true"`/`"false"` string ARIA and our styles expect.
/// The cell, and for a hide the tile, of a move that lost the puzzle.
fn lost_at(action: Action) -> Option<(usize, usize, Option<usize>)> {
    match action {
        Action::Choose { cell, .. } => {
            Some((usize::from(cell.category), usize::from(cell.position), None))
        }
        Action::Hide { cell, tile } => Some((
            usize::from(cell.category),
            usize::from(cell.position),
            Some(usize::from(tile)),
        )),
        Action::Restore { .. } | Action::Clear { .. } => None,
    }
}

/// The sound cue for a single move outcome, or `None` when the move stays
/// silent (under `Quiet`, for a refusal, or when taking a move back).
const fn move_cue(action: Action, outcome: Outcome, failure: Failure) -> Option<Cue> {
    match outcome {
        Outcome::Applied => {
            let judged = matches!(action, Action::Choose { .. } | Action::Hide { .. });
            if judged && !matches!(failure, Failure::Quiet) {
                Some(Cue::Correct)
            } else {
                None
            }
        }
        Outcome::Warning { .. } => Some(Cue::Wrong),
        Outcome::Refused(_) => None,
        Outcome::Won => Some(Cue::Win),
        Outcome::Lost { .. } => Some(Cue::Loss),
    }
}

const fn bool_attr(on: bool) -> &'static str {
    if on {
        "true"
    } else {
        "false"
    }
}

fn random_seed() -> Result<[u8; 32], String> {
    let crypto = web_sys::window()
        .ok_or("no window")?
        .crypto()
        .map_err(|e| format!("no crypto: {e:?}"))?;
    let mut bytes = [0u8; 32];
    crypto
        .get_random_values_with_u8_array(&mut bytes)
        .map_err(|e| format!("no random bytes: {e:?}"))?;
    Ok(bytes)
}

fn setup(enabled: &[String]) -> Result<Setup, String> {
    let query = web_sys::window()
        .ok_or("no window")?
        .location()
        .search()
        .map_err(|e| format!("no address: {e:?}"))?;
    let config = parse_query(&query, random_seed).map_err(|e| format!("{e:?}"))?;
    let params = Params::new(
        config.categories,
        config.positions,
        config.open,
        config.seed,
    )
    .map_err(|e| format!("{e:?}"))?;
    let puzzle = generate(&params).map_err(|e| {
        // The settings, not the seed or anything the player chose.
        let (categories, positions, open) = (config.categories, config.positions, config.open);
        match e {
            GenerateError::NoPuzzleFound => {
                tracing::warn!(categories, positions, open, "no puzzle fits these settings");
            }
            GenerateError::Unverified(reason) => {
                tracing::error!(?reason, "a generated puzzle failed its own verification");
            }
        }
        format!("{e:?}")
    })?;
    let key = family_key(&config.seed);
    let sets = builtin_sets();
    let ids: Vec<&str> = enabled.iter().map(String::as_str).collect();
    let families = draw_families(sets, &ids, config.categories, key)
        .map_err(|e| format!("{e:?}"))?
        .into_iter()
        .map(|f| f.family.clone())
        .collect();
    Ok(Setup {
        play: Play::new(puzzle, config.failure),
        config,
        families,
    })
}

/// Which main view sits behind the settings, data, and help overlays.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Setup,
    Game(u32),
    Error(u32),
}

fn query_wants_help(query: &str) -> bool {
    query
        .trim_start_matches('?')
        .split('&')
        .any(|p| p == "help=1")
}

/// The whole page: a puzzle, or the reason one could not start.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
#[allow(
    clippy::too_many_lines,
    reason = "wires initial route, popstate, and in-app start transition"
)]
pub fn App() -> impl IntoView {
    let query = web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default();
    let (loaded, loaded_notice) = storage::load();
    let enabled = loaded.tile_sets.enabled.clone();
    let browser: Vec<String> = web_sys::window()
        .map(|w| {
            w.navigator()
                .languages()
                .iter()
                .filter_map(|v| v.as_string())
                .collect()
        })
        .unwrap_or_default();
    let lang = RwSignal::new(initial_language(&loaded, &browser));
    let data = RwSignal::new(loaded);
    let notice = RwSignal::new(loaded_notice);
    let texts = match Texts::load() {
        Ok(texts) => texts,
        Err(e) => return view! { <p role="alert">{e}</p> }.into_any(),
    };
    let turned = RwSignal::new(false);
    crate::dom::follow_portrait(turned);
    let i18n = I18n::new(texts, lang, turned);
    apply_to_document(i18n, data);
    let open = RwSignal::new(None::<Topic>);
    let wants_help = query_wants_help(&query);
    let screen = RwSignal::new(if wants_help {
        Screen::Help
    } else {
        Screen::Play
    });
    let (initial_page, initial_pending) = if wants_help || query.trim_start_matches('?').is_empty()
    {
        (Page::Setup, None)
    } else {
        match setup(&enabled) {
            Ok(s) => (Page::Game(1), Some(Ok(s))),
            Err(e) => (Page::Error(1), Some(Err(e))),
        }
    };
    let page = RwSignal::new(initial_page);
    let pending = StoredValue::new(initial_pending);
    let next_gen = StoredValue::new(1u32);
    let bump = move || {
        let n = next_gen.get_value().wrapping_add(1);
        next_gen.set_value(n);
        n
    };
    let on_start = Callback::new(move |planned: Planned| {
        let setup = Setup {
            play: Play::new(planned.puzzle, planned.config.failure),
            config: planned.config,
            families: planned.families,
        };
        pending.set_value(Some(Ok(setup)));
        screen.set(Screen::Play);
        page.set(Page::Game(bump()));
    });
    // Handle browser back/forward after pushState transitions.
    if let Some(window) = web_sys::window() {
        let on_popstate = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
            let search = web_sys::window()
                .and_then(|w| w.location().search().ok())
                .unwrap_or_default();
            let help = query_wants_help(&search);
            if help || search.trim_start_matches('?').is_empty() {
                pending.set_value(None);
                page.set(Page::Setup);
                screen.set(if help { Screen::Help } else { Screen::Play });
            } else {
                let enabled = data.with_untracked(|d| d.tile_sets.enabled.clone());
                match setup(&enabled) {
                    Ok(s) => {
                        pending.set_value(Some(Ok(s)));
                        screen.set(Screen::Play);
                        page.set(Page::Game(bump()));
                    }
                    Err(e) => {
                        pending.set_value(Some(Err(e)));
                        screen.set(Screen::Play);
                        page.set(Page::Error(bump()));
                    }
                }
            }
        });
        if let Err(e) = window
            .add_event_listener_with_callback("popstate", on_popstate.as_ref().unchecked_ref())
        {
            tracing::warn!(error = ?e, "could not listen for browser history navigation");
        }
        // The listener lives as long as the page.
        on_popstate.forget();
    }
    // The puzzle (or the form that starts one) stays mounted behind the settings
    // and help pages, so coming back finds it as it was.
    let content = move || match page.get() {
        Page::Setup => view! { <SetupScreen i18n data notice help=open on_start /> }.into_any(),
        Page::Game(_) => match pending.try_update_value(Option::take).flatten() {
            Some(Ok(setup)) => view! { <Game setup i18n data notice open screen /> }.into_any(),
            Some(Err(e)) => view! { <p role="alert">{e}</p> }.into_any(),
            None => view! { <SetupScreen i18n data notice help=open on_start /> }.into_any(),
        },
        Page::Error(_) => {
            let msg = pending
                .try_update_value(Option::take)
                .flatten()
                .and_then(Result::err)
                .unwrap_or_default();
            view! { <p role="alert">{msg}</p> }.into_any()
        }
    };
    view! {
        <TopBar i18n screen />
        <div hidden=move || screen.get() != Screen::Play>{content}</div>
        <Show when=move || screen.get() == Screen::Settings>
            <SettingsScreen i18n data notice screen />
        </Show>
        <Show when=move || screen.get() == Screen::Data>
            <DataPanel i18n data notice screen />
        </Show>
        <Show when=move || screen.get() == Screen::Help>
            <HelpPage i18n screen />
        </Show>
        <Explainer open i18n />
        <Feedback i18n />
    }
    .into_any()
}

/// Compact `Copy` summary of one cell's state so per-cell memos avoid cloning
/// `CellView` (`Vec<u8>`) and skip DOM updates on unchanged cells.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CellSummary {
    Given(u8),
    Answered(u8),
    Open(u8),
}

impl CellSummary {
    fn of(cv: &CellView) -> Self {
        match &cv.content {
            CellContent::Given(t) => Self::Given(*t),
            CellContent::Answered(t) => Self::Answered(*t),
            CellContent::Open(open) => Self::Open(small(open.len())),
        }
    }

    const fn state(self) -> &'static str {
        match self {
            Self::Given(_) => "given",
            Self::Answered(_) => "answered",
            Self::Open(_) => "open",
        }
    }

    fn answer(self) -> Option<usize> {
        match self {
            Self::Given(t) | Self::Answered(t) => Some(usize::from(t)),
            Self::Open(_) => None,
        }
    }
}

/// What the popover is open for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pop {
    r: usize,
    c: usize,
    /// The candidate tile, or `None` for the cell's own answer.
    t: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PopAction {
    Choose,
    Hide,
    Restore,
    Clear,
    Close,
}

#[component]
#[allow(
    clippy::too_many_lines,
    reason = "one component builds the whole page; the logic is in the core"
)]
fn Game(
    setup: Setup,
    i18n: I18n,
    data: RwSignal<PlayerData>,
    notice: RwSignal<Option<Notice>>,
    open: RwSignal<Option<Topic>>,
    screen: RwSignal<Screen>,
) -> impl IntoView {
    let Setup {
        config,
        play,
        families,
    } = setup;
    // Progress is saved per puzzle: clues hidden, and the steps taken.
    let puzzle_id = StoredValue::new(format!(
        "{}x{}/{}/v{}/{}",
        config.categories,
        config.positions,
        config.open,
        zebra_core::params::GENERATOR_VERSION,
        seed_hex(&config.seed)
    ));
    // The steps taken so far (moves, and clues hidden or shown) are saved, and replayed on a reload of the same
    // puzzle. Saved text is untrusted: anything the core refuses starts fresh.
    let start = StoredValue::new(play.clone());
    let (play, steps, restored) = {
        let saved = puzzle_id
            .with_value(|id| storage::load_moves(id))
            .and_then(|text| game::decode_steps(&text))
            .and_then(|steps| game::replay(&play, &steps).map(|(p, last)| (p, steps, last)));
        match saved {
            Some((p, steps, last)) => (p, steps, last),
            None => (play, Vec::new(), None),
        }
    };
    let finished_on_load = play.status() != Status::InProgress;
    let steps = StoredValue::new(steps);
    let save_steps = move || {
        let text: String = steps.with_value(|s| s.iter().map(|&s| game::encode_step(s)).collect());
        puzzle_id.with_value(|id| storage::save_moves(id, &text));
    };
    let play = RwSignal::new(play);
    // Whether there is a step to take back: some step taken, and the puzzle still open.
    let can_undo = RwSignal::new(
        play.with_untracked(|p| p.status() == Status::InProgress)
            && steps.with_value(|s| !s.is_empty()),
    );
    // What the latest undo took back, marked on the page until the next step.
    let undone = RwSignal::new(Vec::<Step>::new());
    // A clue to bring onto the page of the clue area.
    let reveal = RwSignal::new(None::<usize>);
    let families = StoredValue::new(families);
    let view = Memo::new(move |_| play.get().view());
    let cursor = RwSignal::new((0usize, 0usize));
    let popover = RwSignal::new(None::<Pop>);
    // The cell under the pointer; its row and column are lit, fading with distance.
    let hover = RwSignal::new(None::<(usize, usize)>);
    // Pictures or words, as chosen in the settings.
    let clue_mode = Signal::derive(move || match data.with(|d| d.settings.clue_view) {
        ClueView::Pictures => Mode::Pictures,
        ClueView::Words => Mode::Words,
    });
    let toaster = Toaster::new();
    let warned = RwSignal::new(false);
    // Plays a cue if sound is on. Each cue goes with text the page also shows.
    let cue = move |which: Cue| {
        let (on, volume) = data.with_untracked(|d| (d.settings.sound_on, d.settings.volume));
        if on {
            sound::play(which, volume);
        }
    };
    let on_screen = Memo::new(move |_| screen.get() == Screen::Play);
    let elapsed = timer::track(
        puzzle_id.get_value(),
        Memo::new(move |_| data.with(|d| d.times.enabled)),
        move || steps.with_value(|s| !s.is_empty()),
        Memo::new(move |_| on_screen.get() && view.with(|v| v.status == Status::InProgress)),
    );
    // A finished puzzle is recorded once. Abandoning records nothing.
    // A puzzle restored as finished was recorded when it finished.
    let recorded = StoredValue::new(finished_on_load);
    Effect::new(move |_| {
        let status = view.with(|v| v.status);
        if status == Status::InProgress || recorded.get_value() {
            return;
        }
        recorded.set_value(true);
        let result = if status == Status::Won {
            GameResult::Win {
                unaided: !warned.get_untracked(),
            }
        } else {
            GameResult::Loss
        };
        let next = match record(
            &data.get_untracked(),
            config.categories,
            config.positions,
            config.failure,
            result,
        ) {
            Ok(next) => next,
            Err(e) => {
                tracing::error!(error = ?e, "finished puzzle could not be recorded");
                return;
            }
        };
        // Only a solved puzzle has a time worth averaging: a loss can come at once.
        let next = match (status, elapsed.get_untracked()) {
            (Status::Won, Some(seconds)) => match record_time(
                &next,
                config.categories,
                config.positions,
                config.open,
                config.failure,
                seconds,
            ) {
                Ok(timed) => timed,
                Err(e) => {
                    tracing::error!(error = ?e, "play time could not be recorded");
                    next
                }
            },
            _ => next,
        };
        commit(data, notice, next);
    });
    let clues_used = RwSignal::new(storage::load_marks(
        &puzzle_id.get_value(),
        view.with_untracked(|v| v.clues.len()),
    ));
    Effect::new(move |_| {
        clues_used.with(|marks| puzzle_id.with_value(|id| storage::save_marks(id, marks)));
    });
    // Only a warning marks a clue. A lost puzzle marks the failing cell instead.
    let broken = RwSignal::new(None::<usize>);
    let last_move = steps.with_value(|s| {
        s.iter().rev().find_map(|&step| match step {
            Step::Move(action) => Some(action),
            Step::Clue { .. } => None,
        })
    });
    // The move that lost the puzzle: its cell, and the tile for a hide.
    let failed = RwSignal::new(match (restored, last_move) {
        (Some(Outcome::Lost { .. }), Some(action)) => lost_at(action),
        _ => None,
    });
    // Tapping a clue lights the tiles it mentions on the board.
    let highlight = RwSignal::new(None::<usize>);
    // The clue whose popup is open. Only one popup is open at a time, whether
    // it belongs to a clue or to a cell.
    let clue_pop = RwSignal::new(None::<usize>);
    Effect::new(move |_| {
        if clue_pop.get().is_some() {
            popover.set(None);
        }
    });
    // Indexed directly by clue index for O(1) lookup on highlight and undo.
    let clue_table = StoredValue::new(
        view.with_untracked(|v| v.clues.iter().map(|cv| cv.clue).collect::<Vec<_>>()),
    );
    let highlighted_clue = Memo::new(move |_| {
        highlight
            .get()
            .and_then(|i| clue_table.with_value(|t| t.get(i).copied()))
    });
    let lit_open_cell =
        Memo::new(move |_| highlighted_clue.get().and_then(|cl| clues::open_cell(&cl)));
    let log = RwSignal::new(Vec::<(u32, String)>::new());
    let next_id = RwSignal::new(0u32);
    let positions = usize::from(config.positions);
    // Candidates sit in a roughly square block inside each cell.
    let columns = (1..=positions).find(|c| c * c >= positions).unwrap_or(1);
    let candidate_rows = positions.div_ceil(columns);
    let categories = usize::from(config.categories);
    // One Memo per (category, tile) shared across every cell in that row so
    // toggling a clue highlight updates only the 2-3 tiles it mentions.
    let lit_tile: Vec<Vec<Memo<bool>>> = (0..categories)
        .map(|r| {
            (0..positions)
                .map(|t| {
                    Memo::new(move |_| {
                        highlighted_clue
                            .get()
                            .is_some_and(|cl| clues::mentions(&cl, small(r), small(t)))
                    })
                })
                .collect()
        })
        .collect();

    let say = move |id: &str, args: &[(&str, Arg<'_>)]| i18n.say(id, args);
    let tile_name = move |r: usize, t: usize| -> String {
        families.with_value(|f| {
            f.get(r)
                .and_then(|fam| fam.tiles.get(t))
                .map(|d| d.names.get(i18n.language()).text.clone())
                .unwrap_or_default()
        })
    };
    let family_label = move |r: usize| -> String {
        families.with_value(|f| {
            f.get(r)
                .map(|fam| {
                    i18n.text(|t| {
                        t.family_name(&fam.id)
                            .unwrap_or_else(|e| format!("[{e:?}]"))
                    })
                })
                .unwrap_or_default()
        })
    };
    let name_of = move |tile: Tile| -> Option<Name> {
        families.with_value(|f| {
            f.get(usize::from(tile.category))
                .and_then(|fam| fam.tiles.get(usize::from(tile.index)))
                .map(|d| d.names.get(i18n.language()).clone())
        })
    };
    let clue_sentence = move |clue: &Clue| -> String { i18n.clue(clue, name_of) };

    let announce = move |msg: String| {
        let id = next_id.get_untracked();
        next_id.set(id + 1);
        log.update(|l| l.push((id, msg)));
        set_timeout(
            move || log.update(|l| l.retain(|(i, _)| *i != id)),
            Duration::from_secs(3),
        );
    };
    let show = move |msg: String, warn: bool| {
        toaster.post(msg.clone(), warn);
        announce(msg);
    };

    let describe = move |action: Action| -> String {
        match action {
            Action::Choose { cell, tile } => say(
                "announce-chosen",
                &[
                    (
                        "tile",
                        Arg::from(tile_name(usize::from(cell.category), usize::from(tile))),
                    ),
                    (
                        "family",
                        Arg::from(family_label(usize::from(cell.category))),
                    ),
                    ("position", Arg::from(cell.position + 1)),
                ],
            ),
            Action::Hide { cell, tile } => say(
                "announce-hidden",
                &[(
                    "tile",
                    Arg::from(tile_name(usize::from(cell.category), usize::from(tile))),
                )],
            ),
            Action::Restore { cell, tile } => say(
                "announce-restored",
                &[(
                    "tile",
                    Arg::from(tile_name(usize::from(cell.category), usize::from(tile))),
                )],
            ),
            Action::Clear { cell } => say(
                "announce-cleared",
                &[
                    (
                        "family",
                        Arg::from(family_label(usize::from(cell.category))),
                    ),
                    ("position", Arg::from(cell.position + 1)),
                ],
            ),
        }
    };

    // Marks a clue as hidden or not. A hidden clue is out of play, so it stops
    // lighting the board.
    let mark_clue = move |index: usize, hidden: bool| {
        if hidden && highlight.get_untracked() == Some(index) {
            highlight.set(None);
        }
        clues_used.update(|marks| {
            if let Some(mark) = marks.get_mut(index) {
                *mark = hidden;
            }
        });
    };
    let toggle_clue = move |index: usize| {
        let Ok(step_index) = u8::try_from(index) else {
            tracing::error!(index, "more clues than a step can name");
            return;
        };
        let hidden = !clues_used.with_untracked(|m| m.get(index).copied().unwrap_or(false));
        mark_clue(index, hidden);
        steps.update_value(|s| {
            s.push(Step::Clue {
                index: step_index,
                hidden,
            });
        });
        save_steps();
        undone.set(Vec::new());
        can_undo.set(play.with_untracked(|p| p.status() == Status::InProgress));
    };
    let describe_step = move |step: Step| -> String {
        match step {
            Step::Move(action) => describe(action),
            Step::Clue { index, hidden } => {
                let sentence = clue_table.with_value(|t| {
                    t.get(usize::from(index))
                        .map(clue_sentence)
                        .unwrap_or_default()
                });
                let id = if hidden {
                    "announce-clue-hidden"
                } else {
                    "announce-clue-shown"
                };
                say(id, &[("clue", Arg::from(&sentence))])
            }
        }
    };

    // Takes back the player's latest step: a clue hidden or shown, or a move
    // together with the moves the game made because of it. The board is rebuilt
    // by replaying the rest from the start. Repeating it goes back to the
    // beginning. A finished puzzle has been recorded, so it stays.
    let undo = move || {
        if play.with_untracked(Play::status) != Status::InProgress {
            return;
        }
        let Some((kept, dropped)) =
            steps.with_value(|s| start.with_value(|p| game::split_last_step(p, s)))
        else {
            return;
        };
        let Some(&own) = dropped.first() else {
            return;
        };
        match own {
            Step::Clue { index, hidden } => {
                mark_clue(usize::from(index), !hidden);
                reveal.set(Some(usize::from(index)));
            }
            Step::Move(_) => {
                let Some((back, _)) = start.with_value(|p| game::replay(p, &kept)) else {
                    tracing::warn!("could not replay the moves left after an undo");
                    return;
                };
                play.set(back);
                broken.set(None);
                failed.set(None);
                highlight.set(None);
            }
        }
        can_undo.set(!kept.is_empty());
        steps.set_value(kept);
        save_steps();
        undone.set(dropped);
        popover.set(None);
        clue_pop.set(None);
        // Shown as well as announced: what changed can be anywhere on the page.
        show(
            say(
                "announce-undone",
                &[("what", Arg::from(describe_step(own)))],
            ),
            false,
        );
    };

    let apply_one = move |action: Action, auto: bool| -> (Outcome, Option<Cue>) {
        let (next, outcome) = play.get_untracked().step(action);
        play.set(next);
        if matches!(
            outcome,
            Outcome::Applied | Outcome::Won | Outcome::Lost { .. }
        ) {
            steps.update_value(|s| s.push(Step::Move(action)));
            save_steps();
            can_undo.set(play.with_untracked(|p| p.status() == Status::InProgress));
        }
        match outcome {
            Outcome::Applied => {
                broken.set(None);
                // The player's own move is announced to a screen reader but not
                // shown: they just did it. A move the game made for them is shown.
                if auto {
                    show(describe(action), false);
                } else {
                    announce(describe(action));
                }
            }
            Outcome::Warning { broken: clue } => {
                warned.set(true);
                broken.set(clue);
                // Generic on purpose: naming the clue would give the answer away. The
                // broken clue is still marked in the clue panel.
                show(say("warning-unknown", &[]), true);
            }
            Outcome::Refused(_) => show(say("announce-refused", &[]), false),
            Outcome::Won => {
                broken.set(None);
                show(say("won", &[]), false);
            }
            Outcome::Lost { broken: clue } => {
                failed.set(lost_at(action));
                let text = if clue.is_some() {
                    say("lost", &[])
                } else {
                    format!("{} {}", say("lost", &[]), say("lost-stuck", &[]))
                };
                // Stays up, with a way to start over, until the player dismisses it.
                toaster.post_loss(text.clone());
                announce(text);
            }
        }
        (outcome, move_cue(action, outcome, config.failure))
    };

    // A move can leave a cell with one candidate; that cell is then answered,
    // which can force another. Each pass answers a cell, so the board's cell
    // count bounds the loop. Only a move that takes candidates away can force
    // a cell: resetting a cell or restoring a tile is the player backing out,
    // and answering the cell again at once would undo the reset.
    let apply = move |action: Action| {
        undone.set(Vec::new());
        let (mut outcome, mut chosen_cue) = apply_one(action, false);
        if !matches!(action, Action::Clear { .. } | Action::Restore { .. }) {
            let cells = view.with_untracked(|v| v.cells.iter().map(Vec::len).sum::<usize>());
            for _ in 0..cells {
                if outcome != Outcome::Applied {
                    break;
                }
                let Some(next) = play.get_untracked().forced() else {
                    break;
                };
                let (next_outcome, next_cue) = apply_one(next, true);
                outcome = next_outcome;
                chosen_cue = sound::prefer(chosen_cue, next_cue);
            }
        }
        // Play at most one cue per player action so forced-move cascades do
        // not stack oscillators or overlap Correct with Win/Loss.
        if let Some(which) = chosen_cue {
            cue(which);
        }
    };

    let with_cell_untracked = move |r: usize, c: usize, f: &dyn Fn(&CellView) -> bool| {
        view.with_untracked(|v| v.cells.get(r).and_then(|row| row.get(c)).is_some_and(f))
    };

    let open_popover = move |r: usize, c: usize, t: Option<usize>| {
        if let Some(t) = t {
            let ruled_out = with_cell_untracked(r, c, &|cv| {
                tile_status(cv, small(t)) == TileStatus::RuledOut
            });
            if ruled_out {
                show(
                    say(
                        "candidate-ruled-out",
                        &[("tile", Arg::from(tile_name(r, t)))],
                    ),
                    false,
                );
                return;
            }
        }
        clue_pop.set(None);
        popover.set(Some(Pop { r, c, t }));
        focus_soon("pop-primary".to_string());
        crate::dom::keep_popover_in_view();
    };

    let origin_id = move |p: Pop| match p.t {
        Some(t) => candidate_id(p.r, p.c, t),
        None => cell_id(p.r, p.c),
    };

    let do_pop = move |choice: PopAction| {
        let Some(p) = popover.get_untracked() else {
            return;
        };
        popover.set(None);
        let cell = CellId {
            category: u8::try_from(p.r).unwrap_or(u8::MAX),
            position: u8::try_from(p.c).unwrap_or(u8::MAX),
        };
        let tile = p.t.and_then(|t| u8::try_from(t).ok());
        let (action, back) = match (choice, tile) {
            (PopAction::Choose, Some(tile)) => {
                (Some(Action::Choose { cell, tile }), cell_id(p.r, p.c))
            }
            (PopAction::Hide, Some(tile)) => (Some(Action::Hide { cell, tile }), origin_id(p)),
            (PopAction::Restore, Some(tile)) => {
                (Some(Action::Restore { cell, tile }), origin_id(p))
            }
            (PopAction::Clear, _) => (Some(Action::Clear { cell }), cell_id(p.r, p.c)),
            _ => (None, origin_id(p)),
        };
        if let Some(action) = action {
            apply(action);
        }
        focus_soon(back);
    };

    // The sentences of the clues that apply to a cell, in puzzle order.
    let applicable_clues = move |indices: &[usize]| -> String {
        view.with_untracked(|v| {
            indices
                .iter()
                .filter_map(|&i| v.clues.get(i))
                .map(|cv| clue_sentence(&cv.clue))
                .collect::<Vec<_>>()
                .join(" ")
        })
    };

    let detail = move |r: usize, c: usize| {
        let text_out = view.with_untracked(|v| {
            let cv = v.cells.get(r).and_then(|row| row.get(c))?;
            Some(match &cv.content {
                CellContent::Open(open) if !open.is_empty() => say(
                    "cell-detail",
                    &[
                        (
                            "tiles",
                            Arg::from(
                                open.iter()
                                    .map(|&t| tile_name(r, usize::from(t)))
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            ),
                        ),
                        ("clues", Arg::from(applicable_clues(&cv.clues))),
                    ],
                ),
                _ => say("cell-detail-none", &[]),
            })
        });
        if let Some(text_out) = text_out {
            announce(text_out);
        }
    };

    let on_grid_key = move |ev: web_sys::KeyboardEvent| {
        let id = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .map(|e| e.id())
            .unwrap_or_default();
        let key = ev.key();
        match parse_id(&id) {
            Some(Focused::Cell(r, c)) => {
                let (nr, nc) = match key.as_str() {
                    "i" => {
                        detail(r, c);
                        return;
                    }
                    "Enter" | " " => {
                        ev.prevent_default();
                        let summary = view.with_untracked(|v| {
                            v.cells
                                .get(r)
                                .and_then(|row| row.get(c))
                                .map(CellSummary::of)
                        });
                        match summary {
                            Some(CellSummary::Open(_)) => focus_id(&candidate_id(r, c, 0)),
                            Some(CellSummary::Answered(_)) => open_popover(r, c, None),
                            _ => {}
                        }
                        return;
                    }
                    other => match step_cell(other, is_portrait(), (r, c), categories, positions) {
                        Some(target) => target,
                        None => return,
                    },
                };
                ev.prevent_default();
                cursor.set((nr, nc));
                focus_id(&cell_id(nr, nc));
            }
            Some(Focused::Candidate(r, c, t)) => {
                let next = match key.as_str() {
                    "ArrowRight" | "ArrowDown" => (t + 1).min(positions - 1),
                    "ArrowLeft" | "ArrowUp" => t.saturating_sub(1),
                    "Escape" => {
                        ev.prevent_default();
                        focus_id(&cell_id(r, c));
                        return;
                    }
                    "i" => {
                        detail(r, c);
                        return;
                    }
                    _ => return,
                };
                ev.prevent_default();
                focus_id(&candidate_id(r, c, next));
            }
            None => {}
        }
    };

    let tile_art = move |tile: Tile| -> AnyView {
        families.with_value(|f| {
            f.get(usize::from(tile.category))
                .and_then(|fam| fam.tiles.get(usize::from(tile.index)))
                .map_or_else(|| ().into_any(), |d| art_view(&d.art))
        })
    };
    let clue_items: Vec<clues::Item> = view
        .get_untracked()
        .clues
        .iter()
        .map(|cv| clues::Item {
            index: cv.index,
            kind: clues::Kind::of(&cv.clue),
            sentence: {
                let clue = cv.clue;
                Signal::derive(move || clue_sentence(&clue))
            },
            picture: clues::picture(&cv.clue, tile_art),
        })
        .collect();
    let dock_clues: Vec<(usize, clues::Kind)> =
        clue_items.iter().map(|i| (i.index, i.kind)).collect();
    let undone_clue = Signal::derive(move || {
        undone.with(|dropped| match dropped.first() {
            Some(Step::Clue { index, .. }) => Some(usize::from(*index)),
            _ => None,
        })
    });
    let say_plain = move |id: &str| say(id, &[]);

    let cell = move |r: usize, c: usize| {
        let summary = Memo::new(move |_| {
            view.with(|v| {
                v.cells
                    .get(r)
                    .and_then(|row| row.get(c))
                    .map_or(CellSummary::Open(0), CellSummary::of)
            })
        });
        let answer = Memo::new(move |_| summary.get().answer());
        let hover_line = Memo::new(move |_| {
            let h = hover.get();
            (reach_attr(game::reach(h, r, c)), game::band(h, r, c))
        });
        let cell_lit = Memo::new(move |_| lit_open_cell.get() == Some((small(r), small(c))));
        let brief = move || match summary.get() {
            CellSummary::Given(t) => say(
                "cell-given",
                &[
                    ("family", Arg::from(family_label(r))),
                    ("position", Arg::from(c + 1)),
                    ("tile", Arg::from(tile_name(r, usize::from(t)))),
                ],
            ),
            CellSummary::Answered(t) => say(
                "cell-answered",
                &[
                    ("family", Arg::from(family_label(r))),
                    ("position", Arg::from(c + 1)),
                    ("tile", Arg::from(tile_name(r, usize::from(t)))),
                ],
            ),
            CellSummary::Open(count) => say(
                "cell-open",
                &[
                    ("family", Arg::from(family_label(r))),
                    ("position", Arg::from(c + 1)),
                    ("count", Arg::from(count)),
                ],
            ),
        };
        let candidates = (0..positions)
            .map(|t| {
                let status = Memo::new(move |_| {
                    view.with(|v| {
                        v.cells
                            .get(r)
                            .and_then(|row| row.get(c))
                            .map_or(TileStatus::RuledOut, |cv| tile_status(cv, small(t)))
                    })
                });
                let tile_lit = lit_tile.get(r).and_then(|row| row.get(t)).copied();
                let label = move || {
                    let id = match status.get() {
                        TileStatus::Candidate => "candidate-open",
                        TileStatus::Hidden => "candidate-hidden",
                        TileStatus::RuledOut => "candidate-ruled-out",
                    };
                    say(id, &[("tile", Arg::from(tile_name(r, t)))])
                };
                let art = families.with_value(|f| {
                    f.get(r).and_then(|fam| fam.tiles.get(t)).map(|d| art_view(&d.art))
                });
                view! {
                    <button
                        type="button"
                        id=candidate_id(r, c, t)
                        class="cand"
                        tabindex="-1"
                        data-status=move || status.get().attr()
                        data-lit=move || bool_attr(tile_lit.is_some_and(|m| m.get()))
                        data-failed=move || bool_attr(failed.get() == Some((r, c, Some(t))))
                        data-undone=move || bool_attr(undone.with(|u| game::undone_at(u, r, c, Some(t))))
                        aria-label=label
                        aria-disabled=move || if status.get() == TileStatus::RuledOut { "true" } else { "false" }
                        on:click=move |_| {
                            if popover.get_untracked() == Some(Pop { r, c, t: Some(t) }) {
                                popover.set(None);
                            } else {
                                open_popover(r, c, Some(t));
                            }
                        }
                    >
                        {art}
                    </button>
                }
            })
            .collect_view();
        let answer_view = move || {
            answer.get().map(|t| {
                let art = families.with_value(|f| {
                    f.get(r)
                        .and_then(|fam| fam.tiles.get(t))
                        .map(|d| art_view(&d.art))
                });
                view! { <span class="answer-art">{art}</span> }
            })
        };
        let popover_here = move || popover.get().filter(|p| p.r == r && p.c == c);
        view! {
            <div
                id=cell_id(r, c)
                role="gridcell"
                class="cell"
                tabindex=move || if cursor.get() == (r, c) { "0" } else { "-1" }
                aria-label=brief
                data-state=move || summary.get().state()
                data-lit=move || bool_attr(cell_lit.get())
                data-failed=move || bool_attr(failed.get().is_some_and(|(fr, fc, _)| fr == r && fc == c))
                data-undone=move || bool_attr(undone.with(|u| game::undone_at(u, r, c, None)))
                data-glow=move || hover_line.get().0
                data-band=move || hover_line.get().1
                on:focusin=move |_| cursor.set((r, c))
                on:mouseenter=move |_| hover.set(Some((r, c)))
                on:mouseleave=move |_| hover.set(None)
                on:click=move |ev| {
                    // Tapping an answered cell offers to take the answer back,
                    // as Enter does. Clicks inside the popover are its own.
                    let inside_popover = ev
                        .target()
                        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                        .is_some_and(|e| e.closest("[role=dialog]").ok().flatten().is_some());
                    if !inside_popover && matches!(summary.get_untracked(), CellSummary::Answered(_)) {
                        open_popover(r, c, None);
                    }
                }
            >
                <div class="answer" hidden=move || answer.get().is_none()>{answer_view}</div>
                <div class="candidates" role="group" data-cols=columns hidden=move || answer.get().is_some()>{candidates}</div>
                <Show when=move || popover_here().is_some()>
                    <div
                        role="dialog"
                        class="popover"
                        aria-label=move || {
                            popover_here()
                                .and_then(|p| p.t.or_else(|| answer.get()))
                                .map_or_else(String::new, |t| tile_name(r, t))
                        }
                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                            if ev.key() == "Escape" {
                                ev.stop_propagation();
                                do_pop(PopAction::Close);
                            }
                        }
                    >
                        {move || {
                            let p = popover_here()?;
                            let status = p.t.and_then(|t| {
                                view.with(|v| {
                                    v.cells
                                        .get(r)
                                        .and_then(|row| row.get(c))
                                        .map(|cv| tile_status(cv, small(t)))
                                })
                            });
                            let (first, second) = match (p.t, status) {
                                (None, _) => (PopAction::Clear, "action-clear"),
                                (Some(_), Some(TileStatus::Hidden)) => (PopAction::Restore, "action-restore"),
                                (Some(_), _) => (PopAction::Choose, "action-choose"),
                            };
                            let hide = matches!(first, PopAction::Choose);
                            // A hidden candidate has one way out: show it again. Re-clicking it closes the popover.
                            let has_second = !matches!(first, PopAction::Restore);
                            // The tile the buttons act on, drawn first so the choice is clear.
                            let art = p.t.or_else(|| answer.get()).and_then(|t| {
                                families.with_value(|f| {
                                    f.get(r).and_then(|fam| fam.tiles.get(t)).map(|d| art_view(&d.art))
                                })
                            });
                            Some(view! {
                                <span class="pop-art">{art}</span>
                                <button type="button" id="pop-primary" on:click=move |_| do_pop(first)>
                                    {move || say(second, &[])}
                                </button>
                                <Show when=move || has_second>
                                <button type="button" on:click=move |_| do_pop(if hide { PopAction::Hide } else { PopAction::Close })>
                                    {move || say(if hide { "action-hide" } else { "action-close" }, &[])}
                                </button>
                                </Show>
                            })
                        }}
                    </div>
                </Show>
            </div>
        }
    };

    let rows = (0..categories)
        .map(|r| {
            view! {
                <div role="row" class="row">
                    <div role="rowheader" class="rowhead">{move || family_label(r)}</div>
                    {(0..positions).map(|c| cell(r, c)).collect_view()}
                </div>
            }
        })
        .collect_view();

    let status_text = move || match view.with(|v| v.status) {
        Status::InProgress => String::new(),
        Status::Won => say("won", &[]),
        Status::Lost => say("lost", &[]),
    };
    let time_text = move || {
        let time = clock(u64::from(elapsed.get().unwrap_or(0)));
        say("timer-value", &[("time", Arg::from(&time))])
    };
    // The average waits for the win, so it is never something to race against.
    let kind_of_puzzle = StoredValue::new(time_key(
        config.categories,
        config.positions,
        config.open,
        config.failure,
    ));
    let average_text = move || {
        let won = view.with(|v| v.status == Status::Won);
        data.with(|d| kind_of_puzzle.with_value(|key| d.times.by_kind.get(key).copied()))
            .filter(|_| won)
            .and_then(|tally| tally.average())
            .map(|average| say("timer-average", &[("time", Arg::from(clock(average)))]))
    };
    let status_class = move || match view.with(|v| v.status) {
        Status::InProgress => "",
        Status::Won => "status-won",
        Status::Lost => "status-lost",
    };
    let code = format!(
        "{}x{} / {} open / v{} / {}",
        config.categories,
        config.positions,
        config.open,
        zebra_core::params::GENERATOR_VERSION,
        seed_hex(&config.seed)
    );

    view! {
        <main>
            <Toasts toaster i18n />
            <p role="status" class="notice">
                {move || notice.get().map(|n| say(n.message(), &[]))}
            </p>
            <p class=status_class>{status_text}</p>
            <Show when=move || elapsed.with(Option::is_some)>
                <p class="timer"><span role="timer">{time_text}</span>" "{average_text}</p>
            </Show>
            <Note id=NOTE_BOARD message="note-first-board" show=Signal::derive(|| true) data notice i18n />
            <Note id=NOTE_WARNING message="note-first-warning" show=warned.into() data notice i18n />
            <div class="board-wrap">
                <div role="grid" class="board" data-n=positions data-cols=columns data-rows=candidate_rows
                    aria-label=move || say("board-label", &[]) on:keydown=on_grid_key>
                    {rows}
                </div>
            </div>
            <p class="code">{move || say("puzzle-code", &[])}": " {code}</p>
            <div class="announcer" role="log" aria-live="polite" aria-relevant="additions">
                <For each=move || log.get() key=|(i, _)| *i children=|(_, m)| view! { <p>{m}</p> } />
            </div>
            <ClueDock clues=dock_clues used=clues_used mode=clue_mode on_screen popup=clue_pop reveal can_undo=can_undo.into() on_undo=Callback::new(move |()| undo()) i18n>
                <clues::Panel items=clue_items mode=clue_mode used=clues_used broken highlight popup=clue_pop undone=undone_clue on_toggle=Callback::new(toggle_clue) say=say_plain open />
            </ClueDock>
        </main>
    }
}

#[cfg(test)]
mod tests {
    use zebra_core::play::{Action, CellId, Failure, Outcome, Refusal};

    use super::move_cue;
    use crate::sound::{self, Cue};

    const CELL: CellId = CellId {
        category: 0,
        position: 0,
    };

    #[test]
    fn quiet_mode_stays_silent_on_single_moves_but_sounds_on_finish() {
        let choose = Action::Choose {
            cell: CELL,
            tile: 0,
        };
        assert_eq!(move_cue(choose, Outcome::Applied, Failure::Quiet), None);
        assert_eq!(
            move_cue(choose, Outcome::Won, Failure::Quiet),
            Some(Cue::Win)
        );
        assert_eq!(
            move_cue(choose, Outcome::Lost { broken: None }, Failure::Quiet),
            Some(Cue::Loss)
        );
    }

    #[test]
    fn clear_restore_and_refusal_are_silent() {
        assert_eq!(
            move_cue(
                Action::Clear { cell: CELL },
                Outcome::Applied,
                Failure::WarningOnly
            ),
            None
        );
        assert_eq!(
            move_cue(
                Action::Restore {
                    cell: CELL,
                    tile: 0
                },
                Outcome::Applied,
                Failure::WarningOnly
            ),
            None
        );
        assert_eq!(
            move_cue(
                Action::Choose {
                    cell: CELL,
                    tile: 0
                },
                Outcome::Refused(Refusal::Finished),
                Failure::WarningOnly
            ),
            None
        );
    }

    #[test]
    fn forced_cascade_reduces_to_single_highest_priority_cue() {
        let choose = Action::Choose {
            cell: CELL,
            tile: 0,
        };
        let mut cue = move_cue(choose, Outcome::Applied, Failure::WarningOnly);
        cue = sound::prefer(
            cue,
            move_cue(choose, Outcome::Applied, Failure::WarningOnly),
        );
        cue = sound::prefer(cue, move_cue(choose, Outcome::Won, Failure::WarningOnly));
        assert_eq!(cue, Some(Cue::Win));

        let hide = Action::Hide {
            cell: CELL,
            tile: 1,
        };
        assert_eq!(
            move_cue(hide, Outcome::Applied, Failure::WarningOnly),
            Some(Cue::Correct)
        );
        assert_eq!(
            move_cue(
                hide,
                Outcome::Warning { broken: Some(0) },
                Failure::WarningOnly
            ),
            Some(Cue::Wrong)
        );

        let mut loss_cue = move_cue(choose, Outcome::Applied, Failure::LossOnFail);
        loss_cue = sound::prefer(
            loss_cue,
            move_cue(
                choose,
                Outcome::Lost { broken: Some(0) },
                Failure::LossOnFail,
            ),
        );
        assert_eq!(loss_cue, Some(Cue::Loss));
    }
}
