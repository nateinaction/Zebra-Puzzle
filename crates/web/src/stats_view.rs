//! The stats page: every finished puzzle summed up, then one card for each kind
//! of puzzle. The sums themselves are worked out in [`zebra_data::stats`].

use leptos::either::Either;
use leptos::prelude::*;
use zebra_core::play::Failure;
use zebra_data::stats::{by_kind, overall, KindSums, Sums};
use zebra_data::PlayerData;
use zebra_text::Arg;

use crate::i18n::I18n;
use crate::timer::clock;
use crate::toolbar::Screen;
use crate::ui::{say_text, PageHeader};

/// A figure's label, by message id, and its value as text.
type Figure = (&'static str, String);

const fn failure_label(failure: Failure) -> &'static str {
    match failure {
        Failure::WarningOnly => "failure-warning-only",
        Failure::LossOnFail => "failure-loss-on-fail",
        Failure::Quiet => "failure-quiet",
    }
}

fn percent(i18n: I18n, sums: &Sums) -> String {
    sums.win_percent().map_or_else(
        || i18n.say("stats-none", &[]),
        |share| i18n.say("volume-percent", &[("percent", Arg::from(share))]),
    )
}

/// A count of wrong moves, or that this failure setting checks none.
fn checked(i18n: I18n, count: Option<u32>) -> String {
    count.map_or_else(|| i18n.say("stats-unchecked", &[]), |n| n.to_string())
}

fn time(i18n: I18n, seconds: Option<u64>) -> String {
    seconds.map_or_else(|| i18n.say("stats-none", &[]), clock)
}

fn overall_figures(i18n: I18n, sums: &Sums) -> Vec<Figure> {
    vec![
        ("stats-time", clock(sums.seconds)),
        ("stats-played", sums.played().to_string()),
        ("stats-wins", sums.wins.to_string()),
        ("stats-losses", sums.losses.to_string()),
        ("stats-win-rate", percent(i18n, sums)),
        ("stats-flawless", checked(i18n, sums.flawless)),
        ("stats-wrong", checked(i18n, sums.wrong_moves)),
    ]
}

fn kind_figures(i18n: I18n, sums: &Sums) -> Vec<Figure> {
    vec![
        ("stats-played", sums.played().to_string()),
        ("stats-wins", sums.wins.to_string()),
        ("stats-losses", sums.losses.to_string()),
        ("stats-best", time(i18n, sums.best.map(u64::from))),
        ("stats-average", time(i18n, sums.average)),
        ("stats-total", clock(sums.seconds)),
        ("stats-win-rate", percent(i18n, sums)),
        ("stats-flawless", checked(i18n, sums.flawless)),
        ("stats-wrong", checked(i18n, sums.wrong_moves)),
    ]
}

fn figures_view(i18n: I18n, figures: Vec<Figure>) -> impl IntoView {
    figures
        .into_iter()
        .map(|(label, value)| {
            view! {
                <div class="stat" data-stat=label>
                    <dt>{say_text(i18n, label)}</dt>
                    <dd>{value}</dd>
                </div>
            }
        })
        .collect_view()
}

/// The share of wins as a bar. Decorative: the same card gives it in figures.
fn win_bar(sums: &Sums) -> impl IntoView {
    let share = sums.win_percent().unwrap_or(0).to_string();
    view! {
        <svg class="win-bar" viewBox="0 0 100 1" preserveAspectRatio="none" aria-hidden="true">
            <rect class="win-track" width="100" height="1" />
            <rect class="win-share" width=share height="1" />
        </svg>
    }
}

fn kind_card(i18n: I18n, kind: &KindSums) -> impl IntoView {
    let size = i18n.say(
        "stats-size",
        &[
            ("categories", Arg::from(kind.categories)),
            ("positions", Arg::from(kind.positions)),
        ],
    );
    let id = format!(
        "stats-{}x{}-{}",
        kind.categories,
        kind.positions,
        kind.failure.token()
    );
    view! {
        <article class="card stat-card" id=id>
            <h4>{size}</h4>
            <p class="help">{say_text(i18n, failure_label(kind.failure))}</p>
            {win_bar(&kind.sums)}
            <dl class="stat-grid">{figures_view(i18n, kind_figures(i18n, &kind.sums))}</dl>
        </article>
    }
}

/// The stats page.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn StatsScreen(
    /// The language in force.
    i18n: I18n,
    /// The player's data.
    data: RwSignal<PlayerData>,
    /// The screen being shown, so Back can return to the puzzle.
    screen: RwSignal<Screen>,
) -> impl IntoView {
    // Read once: nothing can finish, or change the language, behind this page.
    let kinds = data.with_untracked(by_kind);
    let sums = if kinds.is_empty() {
        Either::Left(view! {
            <p class="card stat-empty" id="stats-empty">{say_text(i18n, "stats-empty")}</p>
        })
    } else {
        let all = overall(&kinds);
        let cards = kinds
            .iter()
            .map(|kind| kind_card(i18n, kind))
            .collect_view();
        Either::Right(view! {
            <h3>{say_text(i18n, "stats-overall")}</h3>
            <dl class="stat-tiles" id="stats-overall">
                {figures_view(i18n, overall_figures(i18n, &all))}
            </dl>
            <h3>{say_text(i18n, "stats-by-kind")}</h3>
            <div class="stat-cards" id="stats-kinds">{cards}</div>
        })
    };
    view! {
        <main class="page stats" id="stats">
            <PageHeader i18n screen name="stats-title" />
            {sums}
            <p class="help">{say_text(i18n, "stats-times-note")}</p>
            <p class="help">{say_text(i18n, "stats-note")}</p>
        </main>
    }
}
