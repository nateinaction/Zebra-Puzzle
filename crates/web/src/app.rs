//! The application shell: routes between setup and play screens, wires the
//! top bar, settings, stats, help, and feedback overlays, and composes a running
//! puzzle from [`crate::session`], [`crate::board::Board`],
//! [`crate::announcer::LiveRegion`], and [`crate::clue_dock::ClueDock`].

use leptos::either::{Either, EitherOf3, EitherOf4};
use leptos::prelude::*;
use leptos::wasm_bindgen::closure::Closure;
use leptos::wasm_bindgen::{JsCast, JsValue};
use zebra_core::clue::{Branch, Clue};
use zebra_core::generate::{generate, GenerateError};
use zebra_core::grid::Tile;
use zebra_core::params::Params;
use zebra_core::play::{Action, Failure, Outcome, Play, Status};
use zebra_core::tiles::{builtin_sets, draw_families_for_board, Family, Name};
use zebra_data::{time_key, ClueView, PlayerData};
use zebra_text::Arg;

use crate::announcer::{Announcer, LiveRegion};
use crate::art::ShapePatterns;
use crate::board::Board;
use crate::branch_trial::{BranchOf, BranchTrial};
use crate::clue_dock::ClueDock;
use crate::clues::{self, BranchesOut, Mode};
use crate::config::{parse_query, random_seed, seed_hex, Config};
use crate::dom::focus_soon;
use crate::dom_ids::{self, IdScope};
use crate::feedback::FeedbackDialog;
use crate::game::{self, Step};
use crate::i18n::{initial_language, I18n, Texts};
use crate::log::DiagnosticBoard;
use crate::session::{self, lost_at, step_cue, UndoneStep};
use crate::settings::SettingsScreen;
use crate::setup::{family_key, Planned, SetupError};
use crate::setup_screen::SetupScreen;
use crate::sound::{self, Cue};
use crate::stats_view::StatsScreen;
use crate::storage::{self, ClueMark, Notice};
use crate::teach::{Topic, NOTE_BOARD, NOTE_WARNING};
use crate::teach_view::{example_families, Explainer, HelpPage, Note};
use crate::theme::apply_to_document;
use crate::tile_shortage::{parse_categories, TileAvailability};
use crate::timer::Reading;
use crate::timer_view::TimerView;
use crate::toast::{Toaster, Toasts};
use crate::toolbar::{Screen, TopBar};
use crate::tutorial::{self, GuidedCoach, GuidedSignals, Lessons};
use crate::ui::{boxed_ev, boxed_fn, say_text};

/// Everything chosen before the first frame.
#[derive(Clone)]
struct Setup {
    config: Config,
    play: Play,
    families: Vec<Family>,
}

fn setup(i18n: I18n, enabled: &[String]) -> Result<Setup, String> {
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
    let key = family_key(&config.seed);
    let sets = builtin_sets();
    let ids: Vec<&str> = enabled.iter().map(String::as_str).collect();
    let families = draw_families_for_board(sets, &ids, config.categories, config.positions, key)
        .map_err(|e| {
            let (id, args) = SetupError::Tiles(e).message(config.categories, config.positions);
            i18n.say(id, &args)
        })?
        .into_iter()
        .map(|f| f.family.clone())
        .collect();
    let puzzle =
        crate::perf::measure_scope("zebra:generate", || generate(&params)).map_err(|e| {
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
    Ok(Setup {
        play: Play::new(puzzle, config.failure),
        config,
        families,
    })
}

fn guided_setup() -> Option<Setup> {
    let puzzle = zebra_core::tutorial::guided_puzzle()?;
    let config = Config {
        version: zebra_core::params::GENERATOR_VERSION,
        categories: 3,
        positions: 4,
        open: 0,
        failure: Failure::WarningOnly,
        seed: [0; 32],
    };
    Some(Setup {
        play: Play::new(puzzle, config.failure),
        config,
        families: example_families(),
    })
}

fn diagnostic_board(config: &Config) -> DiagnosticBoard {
    DiagnosticBoard {
        categories: config.categories,
        positions: config.positions,
        open: config.open,
        failure: config.failure.token(),
        seed_hex: seed_hex(&config.seed),
    }
}

/// Which main view sits behind the settings, stats, and help overlays.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Page {
    Setup(u32),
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
    let data = RwSignal::new(loaded);
    let lang = Memo::new(move |_| data.with(|d| initial_language(d, &browser)));
    let notice = RwSignal::new(loaded_notice);
    let feedback_notes = RwSignal::new(storage::load_feedback());
    let initial_lang = lang.get_untracked();
    let texts = match crate::perf::measure_scope("zebra:texts-load", || Texts::load(initial_lang)) {
        Ok(texts) => texts,
        Err(e) => return Either::Left(view! { <p role="alert">{e}</p> }),
    };
    let turned = RwSignal::new(false);
    crate::dom::follow_portrait(turned);
    let i18n = I18n::new(texts, lang, turned);
    apply_to_document(i18n, data);
    let open = RwSignal::new(None::<Topic>);
    let feedback_open = RwSignal::new(false);
    let wants_help = query_wants_help(&query);
    let screen = RwSignal::new(if wants_help {
        Screen::Help
    } else {
        Screen::Play
    });
    let (initial_page, initial_pending) = if wants_help || query.trim_start_matches('?').is_empty()
    {
        (Page::Setup(1), None)
    } else {
        match setup(i18n, &enabled) {
            Ok(s) => (Page::Game(1), Some(Ok(s))),
            Err(e) => (Page::Error(1), Some(Err(e))),
        }
    };
    let initial_board = initial_pending
        .as_ref()
        .and_then(|res| res.as_ref().ok())
        .map(|s| diagnostic_board(&s.config));
    let initial_categories = initial_board
        .as_ref()
        .map(|b| b.categories)
        .or_else(|| storage::load_setup().and_then(|s| parse_categories(&s.categories)))
        .or(Some(4));
    let active_board = RwSignal::new(initial_board);
    let page = RwSignal::new(initial_page);
    let pending = StoredValue::new(initial_pending);
    let next_gen = StoredValue::new(1u32);
    let bump = move || {
        let n = next_gen.get_value().wrapping_add(1);
        next_gen.set_value(n);
        n
    };
    let tile_availability = TileAvailability::new(data, initial_categories);
    provide_context(tile_availability);
    let lessons = Lessons {
        screen,
        data,
        notice,
        explained: open,
        drill_topic: RwSignal::new(None),
        drill_from: RwSignal::new(Screen::Play),
        guided_from: RwSignal::new(Screen::Play),
        guided_gen: RwSignal::new(0),
        drill_gen: RwSignal::new(0),
        on_setup: Signal::derive(move || matches!(page.get(), Page::Setup(_))),
    };
    provide_context(lessons);
    let on_settings = Callback::new(move |()| {
        screen.set(Screen::Settings);
        crate::dom::focus_soon(dom_ids::TILE_SETS_ALL.to_string());
    });
    let on_start = Callback::new(move |planned: Planned| {
        tile_availability.set_wanted_categories(Some(planned.config.categories));
        active_board.set(Some(diagnostic_board(&planned.config)));
        let setup = Setup {
            play: Play::new(planned.puzzle, planned.config.failure),
            config: planned.config,
            families: planned.families,
        };
        pending.set_value(Some(Ok(setup)));
        screen.set(Screen::Play);
        page.set(Page::Game(bump()));
    });
    let on_new_puzzle = Callback::new(move |()| {
        let pushed = web_sys::window().is_some_and(|w| {
            w.location()
                .pathname()
                .ok()
                .filter(|path| !path.is_empty())
                .and_then(|path| {
                    w.history()
                        .ok()
                        .and_then(|h| h.push_state_with_url(&JsValue::NULL, "", Some(&path)).ok())
                })
                .is_some()
        });
        if pushed {
            active_board.set(None);
            pending.set_value(None);
            screen.set(Screen::Play);
            page.set(Page::Setup(bump()));
        } else {
            crate::toolbar::new_puzzle();
        }
    });
    let on_restart = Callback::new(move |fresh: Setup| {
        tile_availability.set_wanted_categories(Some(fresh.config.categories));
        active_board.set(Some(diagnostic_board(&fresh.config)));
        pending.set_value(Some(Ok(fresh)));
        screen.set(Screen::Play);
        page.set(Page::Game(bump()));
    });
    let on_erase = Callback::new(move |()| {
        feedback_notes.set(String::new());
        active_board.set(None);
        pending.set_value(None);
        page.set(Page::Setup(bump()));
        if let Some(window) = web_sys::window() {
            if let Ok(path) = window.location().pathname() {
                if !path.is_empty() {
                    if let Ok(history) = window.history() {
                        if let Err(e) =
                            history.replace_state_with_url(&JsValue::NULL, "", Some(&path))
                        {
                            tracing::warn!(error = ?e, "could not reset the page address after erase");
                        }
                    }
                }
            }
        }
    });
    // Handle browser back/forward after pushState transitions.
    if let Some(window) = web_sys::window() {
        let on_popstate = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
            let search = web_sys::window()
                .and_then(|w| w.location().search().ok())
                .unwrap_or_default();
            let help = query_wants_help(&search);
            if help || search.trim_start_matches('?').is_empty() {
                active_board.set(None);
                pending.set_value(None);
                page.set(Page::Setup(bump()));
                screen.set(if help { Screen::Help } else { Screen::Play });
            } else {
                let enabled = data.with_untracked(|d| d.tile_sets.enabled.clone());
                match setup(i18n, &enabled) {
                    Ok(s) => {
                        tile_availability.set_wanted_categories(Some(s.config.categories));
                        active_board.set(Some(diagnostic_board(&s.config)));
                        pending.set_value(Some(Ok(s)));
                        screen.set(Screen::Play);
                        page.set(Page::Game(bump()));
                    }
                    Err(e) => {
                        active_board.set(None);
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
    let guided_key = Memo::new(move |_| {
        let active = screen.get() == Screen::Guided
            || (screen.get() == Screen::Drills && lessons.drill_from.get() == Screen::Guided);
        active.then(|| lessons.guided_gen.get())
    });
    // The puzzle (or the form that starts one) stays mounted behind the settings,
    // help, and lesson screens, so coming back finds it as it was. Keying by
    // `Page` mounts a fresh screen on each transition and drops the previous one
    // cleanly.
    Either::Right(view! {
        <ShapePatterns />
        <TopBar i18n data screen feedback_open />
        <div hidden=boxed_fn(Box::new(move || screen.get() != Screen::Play))>
            <For
                each=move || [page.get()]
                key=|p| *p
                children=move |current| match current {
                    Page::Setup(_) => {
                        EitherOf3::A(view! { <SetupScreen i18n data notice help=open on_settings on_start /> })
                    }
                    Page::Game(_) => match pending.try_update_value(Option::take).flatten() {
                        Some(Ok(setup)) => EitherOf3::B(view! {
                            <Game setup guided=false i18n data notice open screen feedback_open on_new_puzzle on_restart />
                        }),
                        Some(Err(e)) => EitherOf3::C(view! { <p role="alert">{e}</p> }),
                        None => {
                            EitherOf3::A(view! { <SetupScreen i18n data notice help=open on_settings on_start /> })
                        }
                    },
                    Page::Error(_) => {
                        let msg = pending
                            .try_update_value(Option::take)
                            .flatten()
                            .and_then(Result::err)
                            .unwrap_or_default();
                        EitherOf3::C(view! { <p role="alert">{msg}</p> })
                    }
                }
            />
        </div>
        <div hidden=boxed_fn(Box::new(move || screen.get() != Screen::Guided))>
            {move || {
                guided_key.get().map(|_| view! {
                    <GuidedHost i18n data notice open screen feedback_open on_new_puzzle on_restart />
                })
            }}
        </div>
        <For
            each=move || match screen.get() {
                Screen::Play | Screen::Guided => None,
                Screen::Drills => Some((Screen::Drills, lessons.drill_gen.get())),
                overlay => Some((overlay, 0)),
            }
            key=|s| *s
            children=move |(overlay, _)| match overlay {
                Screen::Settings => EitherOf4::A(view! { <SettingsScreen i18n data notice screen on_erase /> }),
                Screen::Stats => EitherOf4::B(view! { <StatsScreen i18n data screen /> }),
                Screen::Drills => EitherOf4::C(view! { <tutorial::DrillsScreen lessons i18n /> }),
                Screen::Help | Screen::Play | Screen::Guided => EitherOf4::D(view! { <HelpPage i18n screen /> }),
            }
        />
        <Explainer open i18n />
        <FeedbackDialog i18n open=feedback_open notes=feedback_notes board=active_board />
    })
}

/// Mounts the guided puzzle inside its own [`IdScope`] and [`tutorial::Coach`]
/// context so it never collides with an in-progress puzzle behind it.
#[component]
fn GuidedHost(
    i18n: I18n,
    data: RwSignal<PlayerData>,
    notice: RwSignal<Option<Notice>>,
    open: RwSignal<Option<Topic>>,
    screen: RwSignal<Screen>,
    feedback_open: RwSignal<bool>,
    on_new_puzzle: Callback<()>,
    on_restart: Callback<Setup>,
) -> impl IntoView {
    provide_context(IdScope::GUIDED);
    provide_context(tutorial::Coach::new());
    match guided_setup() {
        Some(setup) => Either::Left(view! {
            <Game setup guided=true i18n data notice open screen feedback_open on_new_puzzle on_restart />
        }),
        None => Either::Right(view! { <p role="alert">{say_text(i18n, "tutorial-broken")}</p> }),
    }
}

#[component]
#[allow(
    clippy::too_many_lines,
    reason = "composes the session, board, clue dock, announcer, and status chrome"
)]
fn Game(
    setup: Setup,
    guided: bool,
    i18n: I18n,
    data: RwSignal<PlayerData>,
    notice: RwSignal<Option<Notice>>,
    open: RwSignal<Option<Topic>>,
    screen: RwSignal<Screen>,
    feedback_open: RwSignal<bool>,
    on_new_puzzle: Callback<()>,
    on_restart: Callback<Setup>,
) -> impl IntoView {
    let scope = use_context::<IdScope>().unwrap_or(IdScope::MAIN);
    let coach = guided.then(use_context::<tutorial::Coach>).flatten();
    let lessons = use_context::<Lessons>();
    let my_screen = if guided { Screen::Guided } else { Screen::Play };
    let fresh_setup = StoredValue::new(setup.clone());
    let Setup {
        config,
        play,
        families,
    } = setup;
    let puzzle_id = StoredValue::new(session::puzzle_id(&config));
    let restored = if guided {
        let clue_count = play.view().clues.len();
        session::Restored {
            session: session::WebSession::new(play),
            marks: vec![ClueMark::default(); clue_count],
            time: None,
            reset_storage: false,
        }
    } else {
        puzzle_id.with_value(|id| {
            crate::perf::measure_scope("zebra:hydrate", || session::load_or_fresh(play, id))
        })
    };
    let web_session = restored.session;
    let finished_on_load = web_session.status() != Status::InProgress;
    let initial_play = web_session.play().clone();
    let initial_can_undo = web_session.can_undo();
    let initial_failed = web_session.last_failed_at();
    let initial_warnings = web_session.warnings();
    let initial_marks = restored.marks;
    let session = StoredValue::new(web_session);
    let save_steps = move || {
        if guided {
            return;
        }
        let encoded = session.with_value(session::WebSession::encode);
        puzzle_id.with_value(|id| storage::save_moves(id, &encoded));
    };

    let play = RwSignal::new(initial_play);
    let can_undo = RwSignal::new(initial_can_undo);
    let undone = RwSignal::new(Vec::<Step>::new());
    let reveal = RwSignal::new(None::<usize>);
    let families = StoredValue::new(families);
    let view = Memo::new(move |_| play.get().view());
    let clue_mode = Signal::derive(move || match data.with(|d| d.settings.clue_view) {
        ClueView::Pictures => Mode::Pictures,
        ClueView::Words => Mode::Words,
    });
    let toaster = Toaster::new();
    let announcer = Announcer::new();
    let warnings = RwSignal::new(initial_warnings);
    let on_screen = Memo::new(move |_| screen.get() == my_screen);
    let timer_active = Memo::new(move |_| {
        screen.get() == Screen::Play && open.get().is_none() && !feedback_open.get()
    });
    let elapsed = if guided {
        RwSignal::new(None)
    } else {
        session::attach_hooks(
            session::SessionHooks {
                id: puzzle_id.get_value(),
                categories: config.categories,
                positions: config.positions,
                open: config.open,
                failure: config.failure,
                finished_on_load,
                timer_active,
                view,
                warnings,
                data,
                notice,
            },
            move || session.with_value(session::WebSession::has_steps),
        )
    };

    let trying = RwSignal::new(false);
    let trial_base = RwSignal::new(None::<zebra_core::play::View>);
    let trial_changes = RwSignal::new(0usize);
    // The crossed-out clues as they were when the path started, if one is active.
    let trial_marks_base = RwSignal::new(None::<Vec<bool>>);
    // The same for the crossed-out branches of Either clues.
    let trial_branches_base = RwSignal::new(None::<BranchesOut>);
    // The branch of an Either clue the path is testing, if it was started from one.
    let tried_branch = RwSignal::new(None::<BranchOf>);

    let clues_used = RwSignal::new(initial_marks.iter().map(|m| m.hidden).collect::<Vec<_>>());
    let branches_out = RwSignal::new(initial_marks.iter().map(|m| m.out).collect::<BranchesOut>());
    if !guided {
        Effect::new(move |_| {
            if trying.get() {
                return;
            }
            let marks: Vec<ClueMark> = clues_used.with(|used| {
                branches_out.with(|branches| {
                    used.iter()
                        .zip(branches)
                        .map(|(&hidden, &out)| ClueMark { hidden, out })
                        .collect()
                })
            });
            puzzle_id.with_value(|id| storage::save_marks(id, &marks));
        });
    }
    let failed = RwSignal::new(initial_failed);
    let highlight = RwSignal::new(None::<usize>);
    let clue_pop = RwSignal::new(None::<usize>);
    let popover_open = RwSignal::new(false);
    let clue_table = StoredValue::new(
        view.with_untracked(|v| v.clues.iter().map(|cv| cv.clue).collect::<Vec<_>>()),
    );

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

    let show = move |msg: String, warn: bool| {
        toaster.post(msg.clone(), warn);
        announcer.announce(msg);
    };
    let cue = move |which: Cue| {
        let (on, volume) = data.with_untracked(|d| (d.settings.sound_on, d.settings.volume));
        if on {
            sound::play(which, volume);
        }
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
        let Ok(step_index) = u16::try_from(index) else {
            tracing::error!(index, "more clues than a step can name");
            return;
        };
        let hidden = !clues_used.with_untracked(|m| m.get(index).copied().unwrap_or(false));
        mark_clue(index, hidden);
        session.update_value(|s| s.record_clue(step_index, hidden));
        if !trying.get_untracked() {
            save_steps();
        }
        undone.set(Vec::new());
        can_undo.set(session.with_value(session::WebSession::can_undo));
    };

    let mark_branch = move |index: usize, out: Option<Branch>| {
        // Crossing out the branch being tried ends the supposing, not the path,
        // and bringing the branch back does not start it again.
        let tried = tried_branch.get_untracked();
        if tried.is_some_and(|of| of.clue == index && Some(of.branch) == out) {
            tried_branch.set(None);
        }
        branches_out.update(|branches| {
            if let Some(mark) = branches.get_mut(index) {
                *mark = out;
            }
        });
    };
    // The sentence of what a clue still says, given its crossed-out branch.
    let sentence_left = move |index: usize| -> String {
        let out = branches_out.with(|b| b.get(index).copied().flatten());
        let clue = clue_table.with_value(|t| t.get(index).copied());
        clue.map(|clue| out.and_then(|out| clue.without(out)).unwrap_or(clue))
            .map(|left| clue_sentence(&left))
            .unwrap_or_default()
    };
    // Says the change; the clue's sentence is as it stands after it.
    let describe_branch = move |index: u16, from: Option<Branch>, to: Option<Branch>| -> String {
        let clue = clue_table.with_value(|t| t.get(usize::from(index)).copied());
        let named = |out: Option<Branch>| Some(name_of(clue?.branch(out?)?)?.text);
        let (id, found) = match to {
            Some(_) => ("announce-branch-out", named(to)),
            None => ("announce-branch-restored", named(from)),
        };
        found.map_or_else(String::new, |tile| {
            let sentence = untrack(|| sentence_left(usize::from(index)));
            say(
                id,
                &[("tile", Arg::from(&tile)), ("clue", Arg::from(&sentence))],
            )
        })
    };
    let toggle_branch = move |of: BranchOf| {
        let (index, branch) = (of.clue, of.branch);
        let Ok(step_index) = u16::try_from(index) else {
            tracing::error!(index, "more clues than a step can name");
            return;
        };
        let from = branches_out.with_untracked(|b| b.get(index).copied().flatten());
        let to = (from != Some(branch)).then_some(branch);
        mark_branch(index, to);
        session.update_value(|s| s.record_branch(step_index, from, to));
        if !trying.get_untracked() {
            save_steps();
        }
        undone.set(Vec::new());
        can_undo.set(session.with_value(session::WebSession::can_undo));
        popover_open.set(false);
        clue_pop.set(None);
        announcer.announce(describe_branch(step_index, from, to));
    };

    let describe_step = move |step: Step| -> String {
        match step {
            Step::Branch { index, from, to } => describe_branch(index, from, to),
            Step::Move(action) => describe(action),
            Step::Clue { index, hidden } => {
                let sentence = untrack(|| sentence_left(usize::from(index)));
                let id = if hidden {
                    "announce-clue-hidden"
                } else {
                    "announce-clue-shown"
                };
                say(id, &[("clue", Arg::from(&sentence))])
            }
        }
    };

    let report_outcome = move |action: Action, outcome: Outcome, auto: bool| match outcome {
        Outcome::Applied => {
            // The player's own move is announced to a screen reader but not
            // shown: they just did it. A move the game made for them is shown.
            if auto {
                show(describe(action), false);
            } else {
                announcer.announce(describe(action));
            }
        }
        Outcome::Warning { .. } => {
            // In the guided puzzle, the coach already explains why the tile still fits.
            if !guided {
                // Generic on purpose (ADR 0009): neither name nor mark the broken clue.
                show(say("warning-unknown", &[]), true);
            }
        }
        Outcome::Refused(_) => show(say("announce-refused", &[]), false),
        Outcome::Won => {
            if guided {
                announcer.announce(say("won", &[]));
            } else {
                show(say("won", &[]), false);
            }
        }
        Outcome::Lost { .. } => {
            failed.set(lost_at(action));
            let text = say("lost", &[]);
            // Stays up, with a way to start over, until the player dismisses it.
            toaster.post_loss(text.clone());
            announcer.announce(text);
        }
    };

    let apply = move |action: Action| {
        undone.set(Vec::new());
        let before = coach.map(|_| view.get_untracked());
        let Some(step) = session.try_update_value(|s| s.apply(action)) else {
            return;
        };
        if let Some((coach, before)) = coach.zip(before) {
            let applied = step.applied();
            coach.saw.set(Some(tutorial::Saw {
                before,
                action,
                applied,
            }));
        }
        if trying.get_untracked() {
            if step.applied() {
                play.set(session.with_value(|s| s.play().clone()));
                trial_changes.set(session.with_value(session::WebSession::trial_change_count));
                can_undo.set(session.with_value(session::WebSession::can_undo));
                announcer.announce(describe(step.action));
                for forced in &step.forced {
                    show(describe(forced.action), false);
                }
            } else if matches!(step.outcome, Outcome::Refused(_)) {
                show(say("announce-refused", &[]), false);
            }
            return;
        }
        warnings.set(session.with_value(session::WebSession::warnings));
        if step.applied() {
            play.set(session.with_value(|s| s.play().clone()));
            save_steps();
            can_undo.set(session.with_value(session::WebSession::can_undo));
        } else if matches!(step.outcome, Outcome::Warning { .. }) {
            save_steps();
        }
        report_outcome(step.action, step.outcome, false);
        for forced in &step.forced {
            report_outcome(forced.action, forced.outcome, true);
        }
        // Play at most one cue per player action so forced-move cascades do
        // not stack oscillators or overlap Correct with Win/Loss.
        if let Some(which) = step_cue(&step, config.failure) {
            cue(which);
        }
    };

    let start_trial = move || {
        let started = session
            .try_update_value(session::WebSession::start_trial)
            .unwrap_or(false);
        if !started {
            return;
        }
        trial_marks_base.set(Some(clues_used.get_untracked()));
        trial_branches_base.set(Some(branches_out.get_untracked()));
        trial_base.set(session.with_value(session::WebSession::trial_base_view));
        trying.set(true);
        trial_changes.set(0);
        can_undo.set(false);
        undone.set(Vec::new());
        popover_open.set(false);
        clue_pop.set(None);
        announcer.announce(say("announce-trial-started", &[]));
    };
    let pair_of =
        move |of: BranchOf| clue_table.with_value(|t| t.get(of.clue)?.branch_pair(of.branch));
    let try_branch = move |of: BranchOf| {
        if !trying.get_untracked() {
            start_trial();
        }
        // A finished puzzle has no path to start.
        if !trying.get_untracked() {
            return;
        }
        highlight.set(Some(of.clue));
        // Starting a path pages the clues anew; keep this one in view.
        reveal.set(Some(of.clue));
        if tried_branch.get_untracked() == Some(of) {
            return;
        }
        tried_branch.set(Some(of));
        if let Some((a, b)) = pair_of(of) {
            let sentence = clue_sentence(&Clue::Vertical(a, b));
            announcer.announce(say(
                "announce-branch-trying",
                &[("clue", Arg::from(&sentence))],
            ));
        }
    };
    let tried_pair = Memo::new(move |_| pair_of(tried_branch.get()?));
    let tried_meeting = Memo::new(move |_| {
        let (a, b) = tried_pair.get()?;
        Some(view.with(|v| v.meeting(a, b)))
    });
    let tile_named = Callback::new(move |tile| name_of(tile).map(|n| n.text).unwrap_or_default());

    let finish_trial_ui = move || {
        play.set(session.with_value(|s| s.play().clone()));
        trial_base.set(None);
        trying.set(false);
        tried_branch.set(None);
        trial_changes.set(0);
        can_undo.set(session.with_value(session::WebSession::can_undo));
        undone.set(Vec::new());
        popover_open.set(false);
        clue_pop.set(None);
    };

    let restore_trial_marks = move |base_marks: Option<Vec<bool>>| {
        if let Some(marks) = base_marks {
            if let Some(lit) = highlight.get_untracked() {
                if marks.get(lit).copied().unwrap_or(false) {
                    highlight.set(None);
                }
            }
            clues_used.set(marks);
        }
    };
    let restore_trial_branches = move |base: Option<BranchesOut>| {
        if let Some(branches) = base {
            branches_out.set(branches);
        }
    };
    let branches_changed = move || {
        trial_branches_base.with(|base| {
            base.as_ref()
                .is_some_and(|base| branches_out.with(|now| now != base))
        })
    };

    let discard_trial = move || {
        let restored_marks = trial_marks_base.get_untracked();
        let marks_changed = restored_marks
            .as_ref()
            .is_some_and(|base| clues_used.with_untracked(|cur| cur != base));
        let had_changes =
            trial_changes.get_untracked() > 0 || marks_changed || untrack(branches_changed);
        let restored_branches = trial_branches_base.get_untracked();
        let discarded = session
            .try_update_value(session::WebSession::discard_trial)
            .unwrap_or(false);
        if !discarded {
            return;
        }
        trial_marks_base.set(None);
        trial_branches_base.set(None);
        restore_trial_marks(restored_marks);
        restore_trial_branches(restored_branches);
        finish_trial_ui();
        let discarded = say("announce-trial-discarded", &[]);
        if had_changes {
            show(discarded, false);
        } else {
            // Leaving an empty path loses nothing, so it is not worth a toast.
            announcer.announce(discarded);
        }
        focus_soon(scope.id(dom_ids::TRIAL_START));
    };

    let keep_trial = move || {
        let current_marks = clues_used.get_untracked();
        let base_marks = trial_marks_base.get_untracked();
        let current_branches = branches_out.get_untracked();
        let base_branches = trial_branches_base.get_untracked();
        trial_marks_base.set(None);
        trial_branches_base.set(None);
        let Some(steps) = session.try_update_value(session::WebSession::keep_trial) else {
            return;
        };
        let problem = steps.iter().any(|step| {
            matches!(
                step.final_outcome(),
                Outcome::Warning { .. } | Outcome::Lost { .. } | Outcome::Refused(_)
            )
        });
        if problem {
            restore_trial_marks(base_marks);
            restore_trial_branches(base_branches);
        } else {
            // `zip` ends with the clues, and a clue's index always fits: the
            // steps that made these changes had to name it too.
            let hidden = base_marks.unwrap_or_default();
            for (index, (&was, &now)) in (0u16..).zip(hidden.iter().zip(&current_marks)) {
                if was != now {
                    session.update_value(|s| s.record_clue(index, now));
                }
            }
            let branches = base_branches.unwrap_or_default();
            for (index, (&from, &to)) in (0u16..).zip(branches.iter().zip(&current_branches)) {
                if from != to {
                    session.update_value(|s| s.record_branch(index, from, to));
                }
            }
        }
        warnings.set(session.with_value(session::WebSession::warnings));
        finish_trial_ui();
        save_steps();

        let mut chosen_cue = None;
        let mut reported_special = false;
        for step in &steps {
            if let Some(c) = step_cue(step, config.failure) {
                chosen_cue = sound::prefer(chosen_cue, Some(c));
            }
            let final_out = step.final_outcome();
            if matches!(
                final_out,
                Outcome::Warning { .. } | Outcome::Won | Outcome::Lost { .. } | Outcome::Refused(_)
            ) {
                report_outcome(step.final_action(), final_out, false);
                reported_special = true;
            }
        }
        if !reported_special {
            show(say("announce-trial-kept", &[]), false);
        }
        if let Some(which) = chosen_cue {
            cue(which);
        }
        match session.with_value(session::WebSession::status) {
            Status::InProgress => focus_soon(scope.id(dom_ids::TRIAL_START)),
            Status::Lost => focus_soon(dom_ids::STATUS_TRY_AGAIN.to_string()),
            Status::Won if guided => focus_soon(dom_ids::GUIDED_DONE_ACTION.to_string()),
            Status::Won => focus_soon(dom_ids::STATUS_NEW_PUZZLE.to_string()),
        }
    };

    let undo = move || {
        let Some(reverted) = session
            .try_update_value(session::WebSession::undo)
            .flatten()
        else {
            return;
        };
        let own = reverted.primary_step();
        match &reverted {
            UndoneStep::Clue { index, hidden } => {
                mark_clue(usize::from(*index), !hidden);
                reveal.set(Some(usize::from(*index)));
            }
            UndoneStep::Branch { index, from, .. } => {
                mark_branch(usize::from(*index), *from);
                reveal.set(Some(usize::from(*index)));
            }
            UndoneStep::Move(_) => {
                play.set(session.with_value(|s| s.play().clone()));
                failed.set(None);
                // The clue being tried stays lit while the path goes on; in
                // the guided puzzle the coach owns clue highlighting.
                let tried = tried_branch.get_untracked().map(|of| of.clue);
                if !guided && (tried.is_none() || highlight.get_untracked() != tried) {
                    highlight.set(None);
                }
            }
        }
        if trying.get_untracked() {
            trial_changes.set(session.with_value(session::WebSession::trial_change_count));
        } else {
            save_steps();
        }
        can_undo.set(session.with_value(session::WebSession::can_undo));
        undone.set(reverted.to_steps());
        popover_open.set(false);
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

    // Desktop Undo shortcut (Ctrl+Z / Cmd+Z), yielding to text inputs and dialogs.
    let on_undo_key =
        window_event_listener(leptos::ev::keydown, move |ev: web_sys::KeyboardEvent| {
            if !game::is_undo_shortcut(
                &ev.key(),
                ev.ctrl_key() || ev.meta_key(),
                ev.shift_key() || ev.alt_key(),
            ) {
                return;
            }
            if screen.get_untracked() != my_screen
                || open.get_untracked().is_some()
                || feedback_open.get_untracked()
                || crate::dom::is_editable_target(ev.target())
                || !can_undo.get_untracked()
            {
                return;
            }
            ev.prevent_default();
            undo();
        });
    on_cleanup(move || on_undo_key.remove());

    // Pressing Escape with no modal, popover, or menu open clears an active clue highlight.
    let on_clear_highlight_key =
        window_event_listener(leptos::ev::keydown, move |ev: web_sys::KeyboardEvent| {
            if ev.key() != "Escape" || ev.default_prevented() {
                return;
            }
            if highlight.get_untracked().is_none()
                || screen.get_untracked() != my_screen
                || open.get_untracked().is_some()
                || feedback_open.get_untracked()
                || clue_pop.get_untracked().is_some()
                || popover_open.get_untracked()
                || crate::dom::is_editable_target(ev.target())
                || web_sys::window()
                    .and_then(|w| w.document())
                    .is_some_and(|d| d.get_element_by_id(dom_ids::MENU).is_some())
            {
                return;
            }
            highlight.set(None);
        });
    on_cleanup(move || on_clear_highlight_key.remove());

    // A click on nothing clears it too, whether or not the clue's popup is open. One
    // on the board or a control gets on with the game, and the clue stays lit for it.
    // This listener is added before the board's own, so a click that only closes a
    // tile's popover still finds it open here, and leaves the clue alone.
    let on_clear_highlight_click = window_event_listener(leptos::ev::click, move |ev| {
        if screen.get_untracked() == my_screen
            && open.get_untracked().is_none()
            && !feedback_open.get_untracked()
            && !popover_open.get_untracked()
            && !crate::dom::target_within(ev.target(), dom_ids::SEL_KEEPS_HIGHLIGHT)
        {
            highlight.set(None);
        }
    });
    on_cleanup(move || on_clear_highlight_click.remove());

    // What a clue's card says: an Either clue with a branch crossed out reads as
    // the same-position clue it now is, and names the branch that is gone, or the
    // one a path brought back.
    let sentence_now = move |index: usize, clue: Clue| -> String {
        let out = branches_out.with(|b| b.get(index).copied().flatten());
        // `Some` while a path is tried: the branch that was out when it started.
        let before = trial_branches_base
            .with(|b| Some(b.as_ref()?.get(index).copied().flatten()))
            .filter(|&before| before != out);
        let (id, branch) = match (out, before) {
            (Some(out), Some(_)) => ("clue-with-branch-tried-out", Some(out)),
            (Some(out), None) => ("clue-with-branch-out", Some(out)),
            (None, before) => ("clue-with-branch-tried-back", before.flatten()),
        };
        let sentence = sentence_left(index);
        let Some(tile) = branch.and_then(|b| name_of(clue.branch(b)?)) else {
            return sentence;
        };
        say(
            id,
            &[
                ("clue", Arg::from(&sentence)),
                ("tile", Arg::from(&tile.text)),
            ],
        )
    };
    let clue_items: Vec<clues::Item> = view
        .get_untracked()
        .clues
        .iter()
        .map(|cv| clues::Item {
            index: cv.index,
            kind: clues::Kind::of(&cv.clue),
            clue: cv.clue,
            sentence: {
                let (index, clue) = (cv.index, cv.clue);
                Signal::derive(move || sentence_now(index, clue))
            },
        })
        .collect();
    let dock_clues: Vec<(usize, clues::Kind)> =
        clue_items.iter().map(|i| (i.index, i.kind)).collect();
    let undone_clue = Signal::derive(move || {
        undone.with(|dropped| match dropped.first() {
            Some(Step::Clue { index, .. } | Step::Branch { index, .. }) => {
                Some(usize::from(*index))
            }
            _ => None,
        })
    });

    let status_text = move || match view.with(|v| v.status) {
        Status::InProgress => String::new(),
        Status::Won => say("won", &[]),
        Status::Lost => say("lost", &[]),
    };
    let reading = Signal::derive(move || Reading::played(elapsed.get().unwrap_or(0)));
    // The average waits for the win, so it is never something to race against.
    let kind_of_puzzle = StoredValue::new(time_key(
        config.categories,
        config.positions,
        config.open,
        config.failure,
    ));
    let average = Signal::derive(move || {
        let won = view.with(|v| v.status == Status::Won);
        data.with(|d| kind_of_puzzle.with_value(|key| d.times.by_kind.get(key).copied()))
            .filter(|_| won)
            .and_then(|tally| tally.average())
    });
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

    let guided_back_label = move || {
        let Some(lessons) = lessons else {
            return i18n.say("back-to-puzzle", &[]);
        };
        match lessons.guided_from.get() {
            Screen::Help => i18n.say("tutorial-back-help", &[]),
            Screen::Play if lessons.on_setup.get() => i18n.say("tutorial-back-setup", &[]),
            _ => i18n.say("back-to-puzzle", &[]),
        }
    };
    let guided_sound = coach.map(|_| tutorial::sound_branches(play, trying.into(), branches_out));

    view! {
        <main class=guided.then_some("guided-main")>
            <Toasts toaster i18n />
            {guided.then(|| view! {
                <div class="page-head guided-head">
                    <button
                        type="button"
                        id=scope.id(dom_ids::SCREEN_BACK)
                        on:click=boxed_ev(Box::new(move |_| {
                            if let Some(lessons) = lessons {
                                lessons.leave_guided();
                            }
                        }))
                    >
                        {boxed_fn(Box::new(guided_back_label))}
                    </button>
                    <h2>{say_text(i18n, "tutorial-guided-title")}</h2>
                </div>
            })}
            <p role="status" class="notice">
                {boxed_fn(Box::new(move || notice.get().map(|n| say(n.message(), &[]))))}
            </p>
            <Show when=boxed_fn(Box::new(move || !guided && view.with(|v| v.status != Status::InProgress)))>
                <div class=boxed_fn(Box::new(status_class))>
                    <p class="status-text">{boxed_fn(Box::new(status_text))}</p>
                    <div class="status-actions">
                        <Show when=boxed_fn(Box::new(move || view.with(|v| v.status == Status::Lost)))>
                            <button
                                type="button"
                                id=dom_ids::STATUS_TRY_AGAIN
                                class="status-retry"
                                on:click=boxed_ev(Box::new(move |_| {
                                    puzzle_id.with_value(|id| storage::clear_progress(id));
                                    on_restart.run(fresh_setup.get_value());
                                }))
                            >
                                {say_text(i18n, "try-again")}
                            </button>
                        </Show>
                        <button
                            type="button"
                            id=dom_ids::STATUS_NEW_PUZZLE
                            class="status-new"
                            on:click=boxed_ev(Box::new(move |_| on_new_puzzle.run(())))
                        >
                            {say_text(i18n, "new-puzzle")}
                        </button>
                    </div>
                </div>
            </Show>
            <Show when=boxed_fn(Box::new(move || !guided && elapsed.with(Option::is_some)))>
                <TimerView i18n reading status=Signal::derive(move || view.with(|v| v.status)) average />
            </Show>
            <Note id=NOTE_BOARD message="note-first-board" show=Signal::derive(move || !guided) data notice i18n />
            <Note id=NOTE_WARNING message="note-first-warning" show=Signal::derive(move || !guided && warnings.get() > 0) data notice i18n />
            {coach.zip(guided_sound).map(|(coach, sound)| view! {
                <GuidedCoach game=GuidedSignals {
                    coach,
                    view,
                    highlight,
                    reveal,
                    families,
                    i18n,
                    play,
                    trying: trying.into(),
                    tried: tried_branch.into(),
                    out: branches_out,
                    sound,
                    announcer,
                } />
            })}
            <Board
                categories=usize::from(config.categories)
                positions=usize::from(config.positions)
                view
                families
                clue_table
                highlight
                branches=branches_out
                clue_pop
                popover_open
                failed
                undone
                trial_base
                on_action=Callback::new(apply)
                on_announce=Callback::new(move |msg| announcer.announce(msg))
                on_show=Callback::new(move |(msg, warn)| show(msg, warn))
                i18n
            />
            {(!guided).then(|| view! { <p class="code">{say_text(i18n, "puzzle-code")}": " {code}</p> })}
            <LiveRegion announcer />
            <ClueDock
                clues=dock_clues
                used=clues_used
                mode=clue_mode
                on_screen
                popup=clue_pop
                board=view
                board_popover=popover_open.into()
                reveal
                can_undo=can_undo.into()
                on_undo=Callback::new(move |()| undo())
                trial=crate::clue_dock::TrialDock {
                    in_progress: Signal::derive(move || view.with(|v| v.status == Status::InProgress)),
                    trying: trying.into(),
                    changes: trial_changes.into(),
                    dirty: Signal::derive(move || {
                        trying.get()
                            && (trial_changes.get() > 0
                                || branches_changed()
                                || trial_marks_base.with(|b| {
                                    b.as_ref()
                                        .is_some_and(|base| clues_used.with(|cur| cur != base))
                                }))
                    }),
                    marks_before: trial_marks_base.into(),
                    branches: branches_out.into(),
                    branch: BranchTrial {
                        pair: tried_pair,
                        meeting: tried_meeting,
                        families,
                        sentence: Callback::new(move |clue: Clue| clue_sentence(&clue)),
                        name: tile_named,
                        on_action: Callback::new(apply),
                    },
                    on_start: Callback::new(move |()| start_trial()),
                    on_discard: Callback::new(move |()| discard_trial()),
                    on_keep: Callback::new(move |()| keep_trial()),
                    on_explain: Callback::new(move |()| {
                        crate::dom::focus_back_to(scope.id(dom_ids::TRIAL_START));
                        open.set(Some(Topic::TryPath));
                        focus_soon(dom_ids::EXPLAIN_CLOSE.to_string());
                    }),
                }
                i18n
            >
                <clues::Panel items=clue_items families mode=clue_mode used=clues_used marks_before=trial_marks_base.into() highlight popup=clue_pop undone=undone_clue on_toggle=Callback::new(toggle_clue) branches=clues::Branches {
                    out: branches_out,
                    before: trial_branches_base.into(),
                    on_cross: Callback::new(toggle_branch),
                    tried: tried_branch.into(),
                    in_progress: Signal::derive(move || view.with(|v| v.status == Status::InProgress)),
                    on_try: Callback::new(try_branch),
                } name=tile_named i18n open />
            </ClueDock>
        </main>
    }
}
