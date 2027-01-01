//! The puzzle board: a `role=grid` with roving focus, cell summaries, candidate
//! tiles, tile/cell popover, and keyboard navigation.
//!
//! The board's structure never changes during play: cell and candidate nodes
//! are updated in place, never moved or rebuilt, because the browser drops
//! focus from a node that moves.

use std::time::Duration;

use leptos::ev;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use zebra_core::clue::Clue;
use zebra_core::grid::Tile;
use zebra_core::play::{Action, CellContent, CellId, CellView, Status, View};
use zebra_core::tiles::{Family, Name};
use zebra_text::Arg;

use crate::art::tile_art;
use crate::clues::{BranchesOut, Mark};
use crate::dom::{
    close_on_tab_focusout, focus_id, focus_soon, is_portrait, keep_popover_in_view,
    schedule_tab_exit, target_within,
};
use crate::dom_ids::{self, IdScope};
use crate::game::{
    self, candidate_columns, candidate_mark, first_playable_candidate, parse_id, reach_attr,
    scroll_edges, step_candidate, step_cell, tile_status, Focused, Step, TileStatus,
};
use crate::i18n::I18n;
use crate::tutorial::Coach;
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text};

/// An index as the core's `u8`; boards are far smaller than 256, so the
/// saturating fallback is never reached and could only fail to match.
fn small(n: usize) -> u8 {
    u8::try_from(n).unwrap_or(u8::MAX)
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

/// What the board popover is open for.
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

impl PopAction {
    /// The `data-act` value the styles key a button's sign on.
    const fn attr(self) -> &'static str {
        match self {
            Self::Choose => "choose",
            Self::Hide => "hide",
            Self::Restore => "show",
            Self::Clear => "clear",
            Self::Close => "close",
        }
    }
}

/// The interactive puzzle board grid, candidate tiles, popover, and keyboard
/// navigation.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
#[allow(
    clippy::too_many_lines,
    reason = "builds the grid, cell memos, popover, and keyboard handlers together"
)]
pub fn Board(
    /// Number of categories (rows).
    categories: usize,
    /// Number of positions (columns).
    positions: usize,
    /// Current semantic view of the puzzle.
    view: Memo<View>,
    /// Tile families drawn for each category.
    families: StoredValue<Vec<Family>>,
    /// Indexed clue list for highlight and cell detail lookups.
    clue_table: StoredValue<Vec<Clue>>,
    /// Currently highlighted clue index, if any.
    highlight: RwSignal<Option<usize>>,
    /// Which branch of each Either clue is crossed out.
    branches: RwSignal<BranchesOut>,
    /// Currently open clue popup, coordinated so only one popup is open.
    clue_pop: RwSignal<Option<usize>>,
    /// Board popover signal, shared so Undo can close it.
    popover_open: RwSignal<bool>,
    /// Failing cell/tile marker on a lost puzzle.
    failed: RwSignal<Option<(usize, usize, Option<usize>)>>,
    /// Steps reverted by the most recent undo, marked until the next action.
    undone: RwSignal<Vec<Step>>,
    /// Semantic view of the committed checkpoint saved when Try-a-path mode is active, if any.
    trial_base: RwSignal<Option<View>>,
    /// Dispatches a player board action.
    on_action: Callback<Action>,
    /// Announces a message to screen readers.
    on_announce: Callback<String>,
    /// Shows a toast and announces a message.
    on_show: Callback<(String, bool)>,
    /// Interface text and language.
    i18n: I18n,
) -> impl IntoView {
    let scope = use_context::<IdScope>().unwrap_or(IdScope::MAIN);
    let coach = use_context::<Coach>();
    let cell_id = move |r: usize, c: usize| scope.cell_id(r, c);
    let candidate_id = move |r: usize, c: usize, t: usize| scope.candidate_id(r, c, t);
    let cursor = RwSignal::new((0usize, 0usize));
    let popover = RwSignal::new(None::<Pop>);
    let pop_tabbing = StoredValue::new(false);
    // The cell under the pointer; its row and column are lit, fading with distance.
    let hover = RwSignal::new(None::<(usize, usize)>);
    // Horizontal scroll-edge fade cues for `.board-wrap` on wider boards.
    let wrap_ref = NodeRef::<leptos::html::Div>::new();
    let stage_ref = NodeRef::<leptos::html::Div>::new();
    let scroll_cue = RwSignal::new((false, false));
    let update_scroll_cue = move || {
        let next = wrap_ref
            .try_get_untracked()
            .flatten()
            .map_or((false, false), |el| {
                scroll_edges(el.scroll_left(), el.client_width(), el.scroll_width())
            });
        if scroll_cue
            .try_get_untracked()
            .is_some_and(|cur| cur != next)
        {
            let _ = scroll_cue.try_set(next);
        }
    };
    set_timeout(update_scroll_cue, Duration::ZERO);
    let on_resize = window_event_listener(ev::resize, move |_| update_scroll_cue());
    on_cleanup(move || on_resize.remove());
    let close_popover = move || {
        let _ = popover.try_set(None);
        let _ = popover_open.try_set(false);
        // A popover that closes under a stationary pointer takes `mouseleave`
        // with it, so clear the hovered cell here rather than waiting for motion.
        let _ = hover.try_set(None);
    };
    // Dismiss an open board popover when clicking or tapping outside it.
    let on_doc_click = window_event_listener(ev::click, move |_| {
        if popover.try_get_untracked().flatten().is_some() {
            close_popover();
        }
    });
    on_cleanup(move || on_doc_click.remove());
    // Clear the hovered cell if the pointer turns up outside every cell without
    // firing `mouseleave` on the previous one.
    let on_elsewhere = window_event_listener(ev::mouseover, move |ev| {
        if hover.try_get_untracked().flatten().is_some()
            && !target_within(ev.target(), dom_ids::SEL_CELL)
        {
            let _ = hover.try_set(None);
        }
    });
    on_cleanup(move || on_elsewhere.remove());
    // Keep only one popup open at a time, and close the board popover when
    // requested externally (e.g. on Undo).
    Effect::new(move |_| {
        if clue_pop.get().is_some() {
            close_popover();
        }
    });
    Effect::new(move |_| {
        if !popover_open.get() {
            let _ = popover.try_set(None);
            let _ = hover.try_set(None);
        }
    });

    // Candidates sit in a roughly square block inside each cell.
    let columns = candidate_columns(positions);
    let candidate_rows = positions.div_ceil(columns);
    // Set dynamic layout properties via CSSOM (allowed by strict `style-src 'self'`,
    // unlike inline `style` attributes) so the stylesheet never hardcodes size limits.
    Effect::new(move |_| {
        if let Some(el) = stage_ref.get() {
            let style = web_sys::HtmlElement::style(&el);
            for (prop, value) in [
                ("--bcats", categories),
                ("--bcols", columns),
                ("--brows", candidate_rows),
            ] {
                if let Err(e) = style.set_property(prop, &value.to_string()) {
                    tracing::warn!(prop, error = ?e, "could not set board layout property");
                }
            }
        }
    });

    let highlighted_clue = Memo::new(move |_| {
        highlight.get().and_then(|i| {
            let clue = clue_table.with_value(|t| t.get(i).copied())?;
            Some((clue, branches.with(|b| b.get(i).copied().flatten())))
        })
    });
    // One Memo per (category, tile) shared across every cell in that row so
    // toggling a clue highlight updates only the 2-3 tiles it mentions.
    let tile_marks: Vec<Vec<Memo<Option<Mark>>>> = (0..categories)
        .map(|r| {
            (0..positions)
                .map(|t| {
                    Memo::new(move |_| {
                        let tile = Tile {
                            category: small(r),
                            index: small(t),
                        };
                        highlighted_clue
                            .get()
                            .and_then(|(clue, out)| Mark::with_out(&clue, out, tile))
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

    let with_cell_untracked = move |r: usize, c: usize, f: &dyn Fn(&CellView) -> bool| {
        view.with_untracked(|v| v.cells.get(r).and_then(|row| row.get(c)).is_some_and(f))
    };
    let with_base_cell = move |r: usize, c: usize, f: &dyn Fn(&CellView) -> bool| {
        trial_base.with(|base| {
            base.as_ref()
                .and_then(|v| v.cells.get(r))
                .and_then(|row| row.get(c))
                .is_some_and(f)
        })
    };
    let with_base_cell_untracked = move |r: usize, c: usize, f: &dyn Fn(&CellView) -> bool| {
        trial_base.with_untracked(|base| {
            base.as_ref()
                .and_then(|v| v.cells.get(r))
                .and_then(|row| row.get(c))
                .is_some_and(f)
        })
    };

    let open_popover = move |r: usize, c: usize, t: Option<usize>| {
        if let Some(t) = t {
            let locked_hidden = with_base_cell_untracked(r, c, &|cv| cv.hidden.contains(&small(t)));
            if locked_hidden {
                popover.set(None);
                popover_open.set(false);
                return;
            }
            let ruled_out = with_cell_untracked(r, c, &|cv| {
                tile_status(cv, small(t)) == TileStatus::RuledOut
            });
            if ruled_out {
                popover.set(None);
                popover_open.set(false);
                on_show.run((
                    say(
                        "candidate-ruled-out",
                        &[("tile", Arg::from(tile_name(r, t)))],
                    ),
                    false,
                ));
                return;
            }
        } else {
            let locked_answer = with_base_cell_untracked(r, c, &|cv| {
                matches!(cv.content, CellContent::Answered(_))
            });
            if locked_answer {
                popover.set(None);
                popover_open.set(false);
                return;
            }
        }
        clue_pop.set(None);
        popover_open.set(true);
        popover.set(Some(Pop { r, c, t }));
        keep_popover_in_view(scope);
        focus_soon(scope.id(dom_ids::POP_PRIMARY));
    };

    let origin_id = move |p: Pop| match p.t {
        Some(t) => candidate_id(p.r, p.c, t),
        None => cell_id(p.r, p.c),
    };

    let do_pop = move |choice: PopAction| {
        let Some(p) = popover.get_untracked() else {
            return;
        };
        close_popover();
        let cell = CellId {
            category: small(p.r),
            position: small(p.c),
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
            on_action.run(action);
        }
        focus_soon(back);
    };

    // The sentences of the clues that apply to a cell, in puzzle order.
    let applicable_clues = move |indices: &[usize]| -> String {
        view.with_untracked(|v| {
            indices
                .iter()
                .filter_map(|&i| Some((i, v.clues.get(i)?.clue)))
                .map(|(i, clue)| {
                    let out = branches.with_untracked(|b| b.get(i).copied().flatten());
                    // What is left of the clue, as its card says.
                    let left = out.and_then(|out| clue.without(out));
                    clue_sentence(&left.unwrap_or(clue))
                })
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
            on_announce.run(text_out);
        }
    };

    let on_grid_key = move |ev: web_sys::KeyboardEvent| {
        let id = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .map(|e| e.id())
            .unwrap_or_default();
        let key = ev.key();
        let local_id = scope.strip(&id).unwrap_or(&id);
        match parse_id(local_id) {
            Some(Focused::Cell(r, c)) => {
                let (nr, nc) = match key.as_str() {
                    "i" => {
                        detail(r, c);
                        return;
                    }
                    "Enter" | " " => {
                        ev.prevent_default();
                        let target = view.with_untracked(|v| {
                            let cv = v.cells.get(r).and_then(|row| row.get(c))?;
                            Some((CellSummary::of(cv), first_playable_candidate(cv, positions)))
                        });
                        match target {
                            Some((CellSummary::Open(_), first)) => {
                                focus_id(&candidate_id(r, c, first));
                            }
                            Some((CellSummary::Answered(_), _)) => open_popover(r, c, None),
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
                    "Escape" => {
                        ev.prevent_default();
                        focus_id(&cell_id(r, c));
                        return;
                    }
                    "i" => {
                        detail(r, c);
                        return;
                    }
                    other => match step_candidate(other, t, positions, columns) {
                        Some(target) => target,
                        None => return,
                    },
                };
                ev.prevent_default();
                focus_id(&candidate_id(r, c, next));
            }
            None => {}
        }
    };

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
            // An open popover holds the lanes on its own cell, on touch too.
            let h = popover.get().map(|p| (p.r, p.c)).or_else(|| hover.get());
            (reach_attr(game::reach(h, r, c)), game::band(h, r, c))
        });
        let is_trial_answer = Memo::new(move |_| {
            matches!(summary.get(), CellSummary::Answered(_))
                && with_base_cell(r, c, &|cv| matches!(cv.content, CellContent::Open(_)))
        });
        let is_locked_answer = Memo::new(move |_| {
            matches!(summary.get(), CellSummary::Answered(_))
                && with_base_cell(r, c, &|cv| matches!(cv.content, CellContent::Answered(_)))
        });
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
                if is_trial_answer.get() {
                    "cell-trial-answered"
                } else if is_locked_answer.get() {
                    "cell-trial-locked"
                } else {
                    "cell-answered"
                },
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
                let tile_mark = tile_marks.get(r).and_then(|row| row.get(t)).copied();
                let mark = Memo::new(move |_| {
                    candidate_mark(status.get(), tile_mark.and_then(|m| m.get()))
                });
                let is_trial_hidden = Memo::new(move |_| {
                    status.get() == TileStatus::Hidden
                        && with_base_cell(r, c, &|cv| !cv.hidden.contains(&small(t)))
                });
                // Ruled out only by a tile the path placed, not by the checkpoint.
                let is_trial_ruled_out = Memo::new(move |_| {
                    status.get() == TileStatus::RuledOut
                        && with_base_cell(r, c, &|cv| {
                            tile_status(cv, small(t)) != TileStatus::RuledOut
                        })
                });
                let is_locked_hidden = Memo::new(move |_| {
                    with_base_cell(r, c, &|cv| cv.hidden.contains(&small(t)))
                });
                let is_marked = Memo::new(move |_| {
                    coach.is_some_and(|k| {
                        k.marked.with(|f| {
                            f.iter().any(|x| {
                                usize::from(x.cell.category) == r
                                    && usize::from(x.cell.position) == c
                                    && usize::from(x.tile) == t
                            })
                        })
                    })
                });
                let label = move || {
                    let st = status.get();
                    let id = match st {
                        TileStatus::Candidate => {
                            mark.get().map_or("candidate-open", Mark::candidate_message)
                        }
                        TileStatus::Hidden if is_trial_hidden.get() => "candidate-trial-hidden",
                        TileStatus::Hidden if is_locked_hidden.get() => "candidate-trial-locked",
                        TileStatus::Hidden => "candidate-hidden",
                        TileStatus::RuledOut if is_trial_ruled_out.get() => {
                            "candidate-trial-ruled-out"
                        }
                        TileStatus::RuledOut => "candidate-ruled-out",
                    };
                    let base = say(id, &[("tile", Arg::from(tile_name(r, t)))]);
                    if st == TileStatus::Candidate && is_marked.get() {
                        say("candidate-marked", &[("label", Arg::from(&base))])
                    } else {
                        base
                    }
                };
                let art = tile_art(
                    families,
                    Tile {
                        category: small(r),
                        index: small(t),
                    },
                );
                view! {
                    <button
                        type="button"
                        id=candidate_id(r, c, t)
                        class="cand"
                        tabindex="-1"
                        data-status=boxed_fn(Box::new(move || status.get().attr()))
                        data-cross=boxed_fn(Box::new(move || bool_attr(is_marked.get())))
                        data-lit=boxed_fn(Box::new(move || bool_attr(mark.get().is_some())))
                        data-mark=boxed_fn(Box::new(move || mark.get().map(Mark::attr)))
                        data-open=boxed_fn(Box::new(move || bool_attr(popover.get() == Some(Pop { r, c, t: Some(t) }))))
                        data-failed=boxed_fn(Box::new(move || bool_attr(failed.get() == Some((r, c, Some(t))))))
                        data-undone=boxed_fn(Box::new(move || bool_attr(undone.with(|u| game::undone_at(u, r, c, Some(t))))))
                        data-trial=boxed_fn(Box::new(move || bool_attr(is_trial_hidden.get())))
                        data-trial-out=boxed_fn(Box::new(move || bool_attr(is_trial_ruled_out.get())))
                        aria-label=boxed_fn(Box::new(label))
                        aria-disabled=boxed_fn(Box::new(move || bool_attr(status.get() == TileStatus::RuledOut || is_locked_hidden.get())))
                        on:click=boxed_ev(Box::new(move |ev: web_sys::MouseEvent| {
                            ev.stop_propagation();
                            if popover.get_untracked() == Some(Pop { r, c, t: Some(t) }) {
                                close_popover();
                            } else {
                                open_popover(r, c, Some(t));
                            }
                        }))
                        on:contextmenu=boxed_ev(Box::new(move |ev: web_sys::MouseEvent| {
                            ev.prevent_default();
                            if view.with_untracked(|v| v.status != Status::InProgress) {
                                return;
                            }
                            let cell = CellId {
                                category: small(r),
                                position: small(c),
                            };
                            let action = match status.get_untracked() {
                                TileStatus::Candidate => Some(Action::Hide {
                                    cell,
                                    tile: small(t),
                                }),
                                TileStatus::Hidden => Some(Action::Restore {
                                    cell,
                                    tile: small(t),
                                }),
                                TileStatus::RuledOut => None,
                            };
                            if let Some(action) = action {
                                popover.set(None);
                                popover_open.set(false);
                                clue_pop.set(None);
                                on_action.run(action);
                            }
                        }))
                    >
                        {art}
                        {coach.map(|_| view! { <span class="cand-cross" aria-hidden="true">"\u{2715}"</span> })}
                    </button>
                }
            })
            .collect_view();
        let answer_view = move || {
            answer.get().map(|t| {
                let art = tile_art(
                    families,
                    Tile {
                        category: small(r),
                        index: small(t),
                    },
                );
                view! { <span class="answer-art">{art}</span> }
            })
        };
        let row_marks = tile_marks.get(r).cloned().unwrap_or_default();
        let answer_mark = Memo::new(move |_| {
            answer
                .get()
                .and_then(|t| row_marks.get(t).and_then(|m| m.get()))
        });
        // `brief` reads `summary` before `answer_mark`, which derives from it: in the
        // other order the effect can miss the change when the mark stays the same.
        let cell_label = move || {
            let cell = brief();
            match answer_mark.get() {
                Some(mark) => say(mark.cell_message(), &[("cell", Arg::from(&cell))]),
                None => cell,
            }
        };
        let popover_here = move || popover.get().filter(|p| p.r == r && p.c == c);
        view! {
            <div
                id=cell_id(r, c)
                role="gridcell"
                class="cell"
                tabindex=boxed_fn(Box::new(move || if cursor.get() == (r, c) { "0" } else { "-1" }))
                aria-label=boxed_fn(Box::new(cell_label))
                aria-disabled=boxed_fn(Box::new(move || is_locked_answer.get().then_some("true")))
                data-state=boxed_fn(Box::new(move || summary.get().state()))
                data-failed=boxed_fn(Box::new(move || bool_attr(failed.get().is_some_and(|(fr, fc, _)| fr == r && fc == c))))
                data-undone=boxed_fn(Box::new(move || bool_attr(undone.with(|u| game::undone_at(u, r, c, None)))))
                data-trial=boxed_fn(Box::new(move || bool_attr(is_trial_answer.get())))
                data-glow=boxed_fn(Box::new(move || hover_line.get().0))
                data-band=boxed_fn(Box::new(move || hover_line.get().1))
                on:focusin=boxed_ev(Box::new(move |_| cursor.set((r, c))))
                on:mouseenter=boxed_ev(Box::new(move |_| hover.set(Some((r, c)))))
                on:mouseleave=boxed_ev(Box::new(move |_| hover.set(None)))
                on:click=boxed_ev(Box::new(move |ev: web_sys::MouseEvent| {
                    // Tapping an answered cell offers to take the answer back,
                    // as Enter does. Repeat click toggles it closed. Clicks
                    // inside the popover are its own.
                    let inside_popover = target_within(ev.target(), dom_ids::SEL_DIALOG);
                    if !inside_popover && matches!(summary.get_untracked(), CellSummary::Answered(_)) {
                        ev.stop_propagation();
                        if popover.get_untracked() == Some(Pop { r, c, t: None }) {
                            close_popover();
                        } else {
                            open_popover(r, c, None);
                        }
                    }
                }))
            >
                <div class="answer" data-mark=boxed_fn(Box::new(move || answer_mark.get().map(Mark::attr))) hidden=boxed_fn(Box::new(move || answer.get().is_none()))>{answer_view}</div>
                <div class="candidates" role="group" data-cols=columns hidden=boxed_fn(Box::new(move || answer.get().is_some()))>{candidates}</div>
                <Show when=boxed_fn(Box::new(move || popover_here().is_some()))>
                    <div
                        role="dialog"
                        class="popover"
                        aria-label=boxed_fn(Box::new(move || {
                            popover_here()
                                .and_then(|p| p.t.or_else(|| answer.get()))
                                .map_or_else(String::new, |t| tile_name(r, t))
                        }))
                        on:click=boxed_ev(Box::new(move |ev: web_sys::MouseEvent| ev.stop_propagation()))
                        on:keydown=boxed_ev(Box::new(move |ev: web_sys::KeyboardEvent| {
                            match ev.key().as_str() {
                                "Escape" => {
                                    ev.stop_propagation();
                                    do_pop(PopAction::Close);
                                }
                                "Tab" => {
                                    schedule_tab_exit(
                                        pop_tabbing,
                                        dom_ids::SEL_CELL_POPOVER,
                                        close_popover,
                                    );
                                }
                                _ => {}
                            }
                        }))
                        on:focusout=boxed_ev(Box::new(move |ev: web_sys::FocusEvent| {
                            close_on_tab_focusout(pop_tabbing, &ev, close_popover);
                        }))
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
                            let is_clear = matches!(first, PopAction::Clear);
                            // The tile the buttons act on, drawn first so the choice is clear.
                            let art = p.t.or_else(|| answer.get()).map(|t| {
                                tile_art(
                                    families,
                                    Tile {
                                        category: small(r),
                                        index: small(t),
                                    },
                                )
                            });
                            // Its name and position, since the phone sheet is far from the cell.
                            let pop_name = move || {
                                let tile = p.t.or_else(|| answer.get()).map_or_else(String::new, |t| tile_name(r, t));
                                say(
                                    "help-position-line",
                                    &[("tile", Arg::from(&tile)), ("position", Arg::from(small(c) + 1))],
                                )
                            };
                            Some(view! {
                                <div class="pop-head">
                                    <span class="pop-art">{art}</span>
                                    <span class="pop-name">{boxed_fn(Box::new(pop_name))}</span>
                                </div>
                                <div class="pop-actions">
                                <button type="button" id=scope.id(dom_ids::POP_PRIMARY) data-act=first.attr() on:click=boxed_ev(Box::new(move |_| do_pop(first)))>
                                    {say_text(i18n, second)}
                                </button>
                                <Show when=boxed_fn(Box::new(move || hide))>
                                    <button type="button" data-act=PopAction::Hide.attr() on:click=boxed_ev(Box::new(move |_| do_pop(PopAction::Hide)))>
                                        {say_text(i18n, "action-hide")}
                                    </button>
                                </Show>
                                <button
                                    type="button"
                                    class=if is_clear { "" } else { "pop-close" }
                                    data-act=PopAction::Close.attr()
                                    on:click=boxed_ev(Box::new(move |_| do_pop(PopAction::Close)))
                                >
                                    {say_text(i18n, "action-close")}
                                </button>
                                </div>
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
                    <div role="rowheader" class="rowhead">{boxed_fn(Box::new(move || family_label(r)))}</div>
                    {(0..positions).map(|c| cell(r, c)).collect_view()}
                </div>
            }
        })
        .collect_view();

    let position_indices = (1..=positions)
        .map(|n| view! { <span class="pos-index">{n}</span> })
        .collect_view();

    view! {
        <div
            class="board-scroll"
            data-scroll-left=boxed_fn(Box::new(move || bool_attr(scroll_cue.get().0)))
            data-scroll-right=boxed_fn(Box::new(move || bool_attr(scroll_cue.get().1)))
        >
            <div class="board-wrap" node_ref=wrap_ref on:scroll=boxed_ev(Box::new(move |_| update_scroll_cue()))>
                <div
                    class="board-stage"
                    node_ref=stage_ref
                    data-cats=categories
                    data-n=positions
                    data-cols=columns
                    data-rows=candidate_rows
                    data-trying=boxed_fn(Box::new(move || bool_attr(trial_base.with(Option::is_some))))
                >
                    <div class="board-indices" aria-hidden="true">{position_indices}</div>
                    <div
                        role="grid"
                        class="board"
                        data-n=positions
                        data-cols=columns
                        data-rows=candidate_rows
                        aria-label=say_text(i18n, "board-label")
                        on:keydown=boxed_ev(Box::new(on_grid_key))
                    >
                        {rows}
                    </div>
                </div>
            </div>
        </div>
    }
}
