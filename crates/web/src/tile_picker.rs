//! The tile set picker: every built-in set as a card showing its tiles, sorted
//! into a few groups that can each be turned on or off together.

use leptos::prelude::*;
use zebra_core::tiles::{builtin_sets, TileSet};
use zebra_data::{all_tile_sets, PlayerData};
use zebra_text::Arg;

use crate::art::art_view;
use crate::dom_ids::TILE_SETS_ALL;
use crate::i18n::I18n;
use crate::storage::{commit, Notice};
use crate::tile_shortage::{most_categories, name_key, shortage, shortage_view, Shortage};
use crate::ui::{bool_attr, boxed_ev, boxed_fn, say_text};

/// How many of a set's tiles its card shows.
const SAMPLE: usize = 9;

/// Sets shown together under one heading.
struct Group {
    /// Element id of the heading.
    id: &'static str,
    /// Message id of the heading.
    title: &'static str,
    /// Identifiers of the sets, in display order.
    sets: &'static [&'static str],
}

const GROUPS: [Group; 5] = [
    Group {
        id: "tsg-creatures",
        title: "tileset-group-creatures",
        sets: &[
            "animals",
            "farm",
            "wildlife",
            "birds",
            "sea",
            "bugs",
            "herbivores",
            "carnivores",
            "ungulates",
            "mythical",
        ],
    },
    Group {
        id: "tsg-food",
        title: "tileset-group-food",
        sets: &[
            "food",
            "handheld",
            "breakfast",
            "fruit",
            "vegetables",
            "desserts",
            "drinks",
        ],
    },
    Group {
        id: "tsg-nature",
        title: "tileset-group-nature",
        sets: &[
            "plants",
            "weather",
            "astronomy",
            "moon-phases",
            "winter",
            "halloween",
            "christmas",
        ],
    },
    Group {
        id: "tsg-people",
        title: "tileset-group-people",
        sets: &[
            "faces",
            "cat-faces",
            "hands",
            "night-out",
            "occupations",
            "clothes",
        ],
    },
    Group {
        id: "tsg-things",
        title: "tileset-group-things",
        sets: &[
            "shapes",
            "flags",
            "sports",
            "music",
            "vehicles",
            "objects",
            "office",
            "street-signs",
            "amusement-park",
            "technology",
            "health",
            "weapons",
        ],
    },
];

/// The enabled sets after turning every one of `sets` on or off. The rest keep
/// their place, and turning on a set that is on already changes nothing.
#[must_use]
pub fn with_sets(enabled: &[String], sets: &[&str], on: bool) -> Vec<String> {
    let keep = |id: &&String| on || !sets.contains(&id.as_str());
    let added = sets
        .iter()
        .filter(|&&id| on && !enabled.iter().any(|e| e == id))
        .map(|&id| id.to_string());
    enabled.iter().filter(keep).cloned().chain(added).collect()
}

/// How many of `sets` are enabled.
fn count_on(enabled: &[String], sets: &[&str]) -> usize {
    sets.iter()
        .filter(|&&id| enabled.iter().any(|e| e == id))
        .count()
}

/// The tiles of the set: from its one family, or one from each of several.
fn sample(set: &TileSet) -> impl IntoView {
    let families = set.families.len();
    (0..SAMPLE)
        .filter_map(|i| {
            let family = set.families.get(i.checked_rem(families)?)?;
            family.tiles.get(i).map(|tile| art_view(&tile.art))
        })
        .collect_view()
}

fn choose_sets(
    data: RwSignal<PlayerData>,
    notice: RwSignal<Option<Notice>>,
    sets: &[&str],
    on: bool,
) {
    let mut next = data.get_untracked();
    next.tile_sets.enabled = with_sets(&next.tile_sets.enabled, sets, on);
    commit(data, notice, next);
}

fn count_text(i18n: I18n, on: usize, total: usize) -> String {
    i18n.say(
        "tileset-count",
        &[("on", Arg::from(on)), ("total", Arg::from(total))],
    )
}

fn card_view(
    i18n: I18n,
    data: RwSignal<PlayerData>,
    notice: RwSignal<Option<Notice>>,
    short: Memo<Option<Shortage>>,
    set: &'static TileSet,
) -> impl IntoView {
    let id = set.id.as_str();
    // Said on the card itself, since the panel may be far up the page.
    let clash = Memo::new(move |_| {
        let names: Vec<String> = short.with(|s| {
            s.iter()
                .flat_map(|s| s.clashing_with(id))
                .map(|other| i18n.say(&name_key(other), &[]))
                .collect()
        });
        (!names.is_empty())
            .then(|| i18n.say("tileset-not-with", &[("sets", Arg::from(names.join(", ")))]))
    });
    view! {
        <label class="ts-card" for=format!("ts-{id}")
            data-clash=boxed_fn(Box::new(move || bool_attr(clash.with(Option::is_some)).to_string()))>
            <input type="checkbox" id=format!("ts-{id}")
                prop:checked=boxed_fn(Box::new(move || data.with(|d| count_on(&d.tile_sets.enabled, &[id]) == 1)))
                on:change=boxed_ev(Box::new(move |ev| choose_sets(data, notice, &[id], event_target_checked(&ev)))) />
            <span class="ts-name">{boxed_fn(Box::new(move || i18n.say(&name_key(id), &[])))}</span>
            <span class="ts-art" aria-hidden="true">{sample(set)}</span>
            {move || clash.get().map(|text| view! { <span class="ts-clash">{text}</span> })}
        </label>
    }
}

fn group_view(
    i18n: I18n,
    data: RwSignal<PlayerData>,
    notice: RwSignal<Option<Notice>>,
    short: Memo<Option<Shortage>>,
    group: &'static Group,
) -> impl IntoView {
    let on = move || data.with(|d| count_on(&d.tile_sets.enabled, group.sets));
    let total = group.sets.len();
    let button_id = format!("{}-all", group.id);
    // The button is named by itself and the group: "Clear all Food and drink".
    let named_by = format!("{button_id} {}", group.id);
    let cards = group
        .sets
        .iter()
        .filter_map(|id| builtin_sets().iter().find(|set| set.id == *id))
        .map(|set| card_view(i18n, data, notice, short, set))
        .collect_view();
    view! {
        <section class="ts-group" aria-labelledby=group.id>
            <div class="ts-head">
                <h4 id=group.id>{say_text(i18n, group.title)}</h4>
                <span class="ts-count">{boxed_fn(Box::new(move || count_text(i18n, on(), total)))}</span>
                <button type="button" id=button_id aria-labelledby=named_by
                    on:click=boxed_ev(Box::new(move |_| {
                        let all_on = data.with_untracked(|d| count_on(&d.tile_sets.enabled, group.sets)) == total;
                        choose_sets(data, notice, group.sets, !all_on);
                    }))>
                    {boxed_fn(Box::new(move || {
                        i18n.say(if on() == total { "data-tilesets-none" } else { "data-tilesets-all" }, &[])
                    }))}
                </button>
            </div>
            <div class="tilesets">{cards}</div>
        </section>
    }
}

/// The tile set picker.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn TilePicker(
    /// The language in force.
    i18n: I18n,
    /// The player's data.
    data: RwSignal<PlayerData>,
    /// The storage notice.
    notice: RwSignal<Option<Notice>>,
    /// The categories field of the new-puzzle form, which the sets must fill.
    categories: RwSignal<String>,
) -> impl IntoView {
    let short = Memo::new(move |_| {
        let wanted = categories
            .with(|c| c.trim().parse::<u8>().ok())
            .unwrap_or(4);
        data.with(|d| shortage(&d.tile_sets.enabled, wanted))
    });
    let most = Memo::new(move |_| data.with(|d| most_categories(&d.tile_sets.enabled)));
    let groups = GROUPS
        .iter()
        .map(|group| group_view(i18n, data, notice, short, group))
        .collect_view();
    let set_all = move |on: bool| {
        let mut next = data.get_untracked();
        next.tile_sets.enabled = if on { all_tile_sets() } else { Vec::new() };
        commit(data, notice, next);
    };
    view! {
        <p class="help">{say_text(i18n, "tileset-help")}</p>
        <div class="ts-head ts-total">
            <span class="ts-count" id="ts-count">
                {boxed_fn(Box::new(move || count_text(i18n, data.with(|d| d.tile_sets.enabled.len()), builtin_sets().len())))}
            </span>
            <button type="button" id=TILE_SETS_ALL on:click=boxed_ev(Box::new(move |_| set_all(true)))>
                {say_text(i18n, "data-tilesets-all")}
            </button>
            <button type="button" id="ts-none" on:click=boxed_ev(Box::new(move |_| set_all(false)))>
                {say_text(i18n, "data-tilesets-none")}
            </button>
        </div>
        <p class="help" id="ts-most">{boxed_fn(Box::new(move || i18n.say("tileset-most", &[("max", Arg::from(most.get()))])))}</p>
        <div role="status">
            {move || short.get().map(|s| view! { <div class="shortage">{shortage_view(i18n, &s)}</div> })}
        </div>
        {groups}
    }
}

#[cfg(test)]
mod tests {
    use super::{count_on, with_sets, GROUPS};
    use zebra_data::all_tile_sets;

    #[test]
    fn every_built_in_set_is_in_exactly_one_group() {
        let mut grouped: Vec<&str> = GROUPS.iter().flat_map(|g| g.sets.iter().copied()).collect();
        grouped.sort_unstable();
        let mut known = all_tile_sets();
        known.sort_unstable();
        assert_eq!(grouped, known);
    }

    #[test]
    fn choosing_sets_leaves_the_others_alone_and_never_repeats_one() {
        let on: Vec<String> = ["music", "sea"].map(str::to_string).into();
        assert_eq!(
            with_sets(&on, &["sea", "food"], true),
            ["music", "sea", "food"]
        );
        assert_eq!(with_sets(&on, &["sea", "food"], false), ["music"]);
        assert_eq!(count_on(&on, &["sea", "food"]), 1);
    }
}
