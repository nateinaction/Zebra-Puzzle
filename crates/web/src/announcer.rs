//! Screen-reader live region: polite announcement log that automatically prunes
//! old messages so assistive technology hears every update without cluttering
//! the DOM.

use std::time::Duration;

use leptos::prelude::*;

/// How long an announced message stays in the live region DOM before pruning.
const PRUNE_AFTER: Duration = Duration::from_secs(3);

/// Copyable handle for posting announcements to the page's polite live region.
#[derive(Clone, Copy)]
pub struct Announcer {
    log: RwSignal<Vec<(u32, String)>>,
    next_id: RwSignal<u32>,
}

impl Announcer {
    /// Creates an empty announcer.
    #[must_use]
    pub fn new() -> Self {
        Self {
            log: RwSignal::new(Vec::new()),
            next_id: RwSignal::new(0),
        }
    }

    /// Appends a message to the live region and schedules its removal.
    pub fn announce(self, msg: String) {
        let id = self.next_id.get_untracked();
        self.next_id.set(id.wrapping_add(1));
        self.log.update(|l| l.push((id, msg)));
        let log = self.log;
        set_timeout(
            move || {
                let _ = log.try_update(|l| l.retain(|(i, _)| *i != id));
            },
            PRUNE_AFTER,
        );
    }
}

impl Default for Announcer {
    fn default() -> Self {
        Self::new()
    }
}

/// The polite live region element that exposes [`Announcer`] entries to screen
/// readers.
#[component]
#[allow(
    clippy::must_use_candidate,
    reason = "the component macro generates this signature"
)]
pub fn LiveRegion(
    /// The announcer handle feeding this region.
    announcer: Announcer,
) -> impl IntoView {
    view! {
        <div class="announcer" role="log" aria-live="polite" aria-relevant="additions">
            <For
                each=move || announcer.log.get()
                key=|(i, _)| *i
                children=|(_, m)| view! { <p>{m}</p> }
            />
        </div>
    }
}
