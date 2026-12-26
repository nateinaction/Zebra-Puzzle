//! What the game counts: one switch for all stats and the stats page, and under
//! it one for each kind of count, the timer included.

use leptos::prelude::*;
use zebra_data::PlayerData;

use crate::i18n::I18n;
use crate::storage::{commit, Notice};
use crate::ui::{boxed_ev, boxed_fn, say_text};

/// One switch: its id, its label and help by message id, and the choice it
/// stands for.
struct Switch {
    id: &'static str,
    label: &'static str,
    help: &'static str,
    read: fn(&PlayerData) -> bool,
    write: fn(&mut PlayerData) -> &mut bool,
}

const ALL: Switch = Switch {
    id: "stats-toggle",
    label: "stats-toggle",
    help: "stats-toggle-help",
    read: |d| d.stats.enabled,
    write: |d| &mut d.stats.enabled,
};

/// The counts that can be left out one by one.
const COUNTS: [Switch; 3] = [
    Switch {
        id: "results-toggle",
        label: "stats-results-toggle",
        help: "stats-results-help",
        read: |d| d.stats.results,
        write: |d| &mut d.stats.results,
    },
    Switch {
        id: "wrong-toggle",
        label: "stats-wrong-toggle",
        help: "stats-wrong-help",
        read: |d| d.stats.wrong_moves,
        write: |d| &mut d.stats.wrong_moves,
    },
    Switch {
        id: "timer-toggle",
        label: "timer-toggle",
        help: "timer-help",
        read: |d| d.times.enabled,
        write: |d| &mut d.times.enabled,
    },
];

/// Label id shared between the "Keep stats" switch and its dependent group.
const STATS_LABEL: &str = "stats-toggle-label";

fn row(
    i18n: I18n,
    data: RwSignal<PlayerData>,
    notice: RwSignal<Option<Notice>>,
    switch: &Switch,
    label_id: Option<&'static str>,
) -> impl IntoView {
    let (id, read, write) = (switch.id, switch.read, switch.write);
    let help_id = format!("{id}-help");
    let described_by = help_id.clone();
    let checked = move || data.with(read);
    let toggle = move |ev| {
        let mut next = data.get_untracked();
        *write(&mut next) = event_target_checked(&ev);
        commit(data, notice, next);
    };
    view! {
        <div class="set-row">
            <div>
                <label for=id id=label_id>{say_text(i18n, switch.label)}</label>
                <p class="help" id=help_id>{say_text(i18n, switch.help)}</p>
            </div>
            <input type="checkbox" id=id role="switch" aria-describedby=described_by
                prop:checked=boxed_fn(Box::new(checked))
                on:change=boxed_ev(Box::new(toggle)) />
        </div>
    }
}

/// The stats part of the settings page. The single counts are listed only while
/// stats are on, since they do nothing without it. Each keeps its choice meanwhile.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn StatsSettings(
    /// The language in force.
    i18n: I18n,
    /// The player's data.
    data: RwSignal<PlayerData>,
    /// The storage notice.
    notice: RwSignal<Option<Notice>>,
) -> impl IntoView {
    let on = Memo::new(move |_| data.with(|d| d.stats.enabled));
    view! {
        <section class="card" aria-labelledby="settings-stats">
            <h3 id="settings-stats">{say_text(i18n, "settings-stats")}</h3>
            {row(i18n, data, notice, &ALL, Some(STATS_LABEL))}
            <Show when=boxed_fn(Box::new(move || on.get()))>
                <div class="set-children" role="group" aria-labelledby=STATS_LABEL>
                    {COUNTS.iter().map(|count| row(i18n, data, notice, count, None)).collect_view()}
                </div>
            </Show>
        </section>
    }
}
