//! What the clue dock shows: which clues pass its filters, and where in the
//! list the current page starts. Plain values; the page measures how many
//! clues fit and asks this module only to move.

use crate::clues::Kind;

/// Which way to turn the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// To the page before.
    Previous,
    /// To the page after.
    Next,
}

/// How far, in CSS pixels, a finger must go sideways to turn the page.
const SWIPE: i32 = 40;

/// The turn a drag of `(dx, dy)` CSS pixels asks for. Pushing the page to the
/// left brings the next one in. A drag that goes nearly as far up or down as
/// sideways is not a swipe.
#[must_use]
pub const fn swipe(dx: i32, dy: i32) -> Option<Turn> {
    let across = dx.saturating_abs();
    if across < SWIPE || across < dy.saturating_abs().saturating_mul(2) {
        None
    } else if dx < 0 {
        Some(Turn::Next)
    } else {
        Some(Turn::Previous)
    }
}

/// The dock's filters and place in the list of clues that pass them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pager {
    /// Kinds of clue switched off.
    off: Vec<Kind>,
    /// Crossed-out clues are tucked away unless this is set.
    show_hidden: bool,
    /// Index, among the clues that pass, of the first one on the page.
    start: usize,
    /// The starts of the pages before this one, most recent last.
    trail: Vec<usize>,
}

impl Pager {
    /// Whether a clue of this kind, crossed out or not, belongs on a page.
    #[must_use]
    pub fn passes(&self, kind: Kind, crossed_out: bool) -> bool {
        !self.off.contains(&kind) && (self.show_hidden || !crossed_out)
    }

    /// Whether this kind is switched on.
    #[must_use]
    pub fn shows_kind(&self, kind: Kind) -> bool {
        !self.off.contains(&kind)
    }

    /// Whether crossed-out clues are listed.
    #[must_use]
    pub const fn shows_hidden(&self) -> bool {
        self.show_hidden
    }

    /// Where the page starts, among the clues that pass.
    #[must_use]
    pub const fn start(&self) -> usize {
        self.start
    }

    /// This kind switched on if it was off, and off if it was on, back at the
    /// first page.
    #[must_use]
    pub fn toggled_kind(&self, kind: Kind) -> Self {
        let off = if self.off.contains(&kind) {
            self.off.iter().copied().filter(|k| *k != kind).collect()
        } else {
            self.off.iter().copied().chain([kind]).collect()
        };
        Self {
            off,
            ..self.at_first_page()
        }
    }

    /// Crossed-out clues listed if they were not, and tucked away if they
    /// were, back at the first page.
    #[must_use]
    pub fn toggled_hidden(&self) -> Self {
        Self {
            show_hidden: !self.show_hidden,
            ..self.at_first_page()
        }
    }

    /// The next page, after one that showed `shown` clues.
    #[must_use]
    pub fn forward(&self, shown: usize) -> Self {
        Self {
            start: self.start + shown.max(1),
            trail: self.trail.iter().copied().chain([self.start]).collect(),
            ..self.clone()
        }
    }

    /// The page before, as it was when the player left it.
    #[must_use]
    pub fn back(&self) -> Self {
        match self.trail.split_last() {
            Some((&start, rest)) => Self {
                start,
                trail: rest.to_vec(),
                ..self.clone()
            },
            None => self.clone(),
        }
    }

    /// Back at the first page if the list has become too short to reach the
    /// current one, as when a clue is crossed out.
    #[must_use]
    pub fn within(&self, passing: usize) -> Self {
        if self.start < passing {
            self.clone()
        } else {
            self.at_first_page()
        }
    }

    /// Whether there is a page before this one.
    #[must_use]
    pub const fn can_go_back(&self) -> bool {
        !self.trail.is_empty()
    }

    /// 1-based page number of the current page.
    #[must_use]
    pub const fn page_number(&self) -> usize {
        self.trail.len() + 1
    }

    /// Ensures a clue of `kind` (possibly `crossed_out`) passes the filters.
    /// Leaves the pager untouched when the clue already passes; otherwise
    /// enables only the needed filter(s) and returns to the first page.
    #[must_use]
    pub fn allowing(&self, kind: Kind, crossed_out: bool) -> Self {
        if self.passes(kind, crossed_out) {
            return self.clone();
        }
        let off = self.off.iter().copied().filter(|k| *k != kind).collect();
        Self {
            off,
            show_hidden: self.show_hidden || crossed_out,
            ..self.at_first_page()
        }
    }

    /// Clears every kind filter, and also shows crossed-out clues when
    /// `include_hidden` is set, returning to the first page.
    #[must_use]
    pub fn show_all(&self, include_hidden: bool) -> Self {
        Self {
            off: Vec::new(),
            show_hidden: self.show_hidden || include_hidden,
            start: 0,
            trail: Vec::new(),
        }
    }

    /// Whether there is a page after one that shows `shown` clues, out of
    /// `passing` that pass the filters.
    #[must_use]
    pub const fn can_go_forward(&self, shown: usize, passing: usize) -> bool {
        self.start + shown < passing
    }

    /// The same filters, back at the first page.
    #[must_use]
    pub fn at_first_page(&self) -> Self {
        Self {
            start: 0,
            trail: Vec::new(),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{swipe, Pager, Turn};
    use crate::clues::Kind;

    #[test]
    fn crossed_out_clues_are_tucked_away_until_asked_for() {
        let pager = Pager::default();
        assert!(pager.passes(Kind::Near, false));
        assert!(!pager.passes(Kind::Near, true));
        assert!(pager.toggled_hidden().passes(Kind::Near, true));
    }

    #[test]
    fn a_kind_can_be_switched_off_and_on_again() {
        let off = Pager::default().toggled_kind(Kind::Between);
        assert!(!off.passes(Kind::Between, false));
        assert!(off.passes(Kind::Near, false));
        assert!(!off.shows_kind(Kind::Between));
        assert!(off.toggled_kind(Kind::Between).passes(Kind::Between, false));
    }

    #[test]
    fn paging_forward_and_back_returns_to_the_same_pages() {
        let first = Pager::default();
        let second = first.forward(3);
        let third = second.forward(2);
        assert_eq!((second.start(), third.start()), (3, 5));
        assert_eq!(third.back().start(), 3);
        assert_eq!(third.back().back().start(), 0);
        assert_eq!(first.back(), first);
    }

    #[test]
    fn a_page_always_moves_on_by_at_least_one_clue() {
        assert_eq!(Pager::default().forward(0).start(), 1);
    }

    #[test]
    fn changing_a_filter_goes_back_to_the_first_page() {
        let moved = Pager::default().forward(4);
        assert_eq!(moved.toggled_kind(Kind::Near).start(), 0);
        assert!(!moved.toggled_kind(Kind::Near).can_go_back());
        assert_eq!(moved.toggled_hidden().start(), 0);
    }

    #[test]
    fn a_list_that_shrinks_under_the_page_goes_back_to_the_first() {
        let moved = Pager::default().forward(4);
        assert_eq!(moved.within(5).start(), 4);
        assert_eq!(moved.within(4).start(), 0);
        assert_eq!(moved.within(0).start(), 0);
    }

    #[test]
    fn the_arrows_stop_at_the_ends() {
        let first = Pager::default();
        assert!(!first.can_go_back());
        assert!(first.can_go_forward(3, 5));
        assert!(!first.can_go_forward(5, 5));
        let second = first.forward(3);
        assert!(second.can_go_back());
        assert!(!second.can_go_forward(2, 5));
    }

    #[test]
    fn a_swipe_turns_the_page_the_way_the_finger_pushes_it() {
        assert_eq!(swipe(-60, 5), Some(Turn::Next));
        assert_eq!(swipe(60, -5), Some(Turn::Previous));
    }

    #[test]
    fn a_tap_a_short_drag_or_a_mostly_vertical_one_turns_nothing() {
        for (dx, dy) in [(0, 0), (39, 0), (-20, 3), (50, 45), (-50, -60), (0, 200)] {
            assert_eq!(swipe(dx, dy), None, "{dx},{dy}");
        }
    }

    #[test]
    fn page_number_follows_forward_and_back_navigation() {
        let p1 = Pager::default();
        assert_eq!(p1.page_number(), 1);
        let p2 = p1.forward(3);
        assert_eq!(p2.page_number(), 2);
        let p3 = p2.forward(2);
        assert_eq!(p3.page_number(), 3);
        assert_eq!(p3.back().page_number(), 2);
        assert_eq!(p3.at_first_page().page_number(), 1);
    }

    #[test]
    fn allowing_enables_only_the_filters_needed_to_reveal_a_clue() {
        let base = Pager::default().toggled_kind(Kind::Between).forward(3);
        // Already passing clue leaves page and filters untouched.
        assert_eq!(base.allowing(Kind::Near, false), base);
        // Filtered-out kind is re-enabled without disturbing show_hidden.
        let revealed_kind = base.allowing(Kind::Between, false);
        assert!(revealed_kind.passes(Kind::Between, false));
        assert!(!revealed_kind.shows_hidden());
        assert_eq!(revealed_kind.start(), 0);
        // Crossed-out clue enables show_hidden (and its kind if off).
        let revealed_hidden = base.allowing(Kind::Between, true);
        assert!(revealed_hidden.passes(Kind::Between, true));
        assert!(revealed_hidden.shows_hidden());
    }

    #[test]
    fn show_all_resets_kind_filters_and_optionally_reveals_hidden_clues() {
        let hidden = Pager::default()
            .toggled_kind(Kind::Near)
            .toggled_kind(Kind::Between)
            .forward(2);
        let all_kinds = hidden.show_all(false);
        assert!(all_kinds.passes(Kind::Near, false));
        assert!(all_kinds.passes(Kind::Between, false));
        assert!(!all_kinds.shows_hidden());
        assert_eq!(all_kinds.start(), 0);

        let with_hidden = hidden.show_all(true);
        assert!(with_hidden.passes(Kind::Near, true));
        assert!(with_hidden.shows_hidden());
    }

    #[test]
    fn either_clues_filter_toggle_and_reveal_like_other_listed_kinds() {
        let off = Pager::default().toggled_kind(Kind::Either);
        assert!(!off.shows_kind(Kind::Either));
        assert!(!off.passes(Kind::Either, false));
        assert!(off.passes(Kind::Vertical, false));

        let revealed = off.allowing(Kind::Either, false);
        assert!(revealed.shows_kind(Kind::Either));
        assert!(revealed.passes(Kind::Either, false));
        assert!(!revealed.shows_hidden());

        let all = off.show_all(false);
        assert!(all.passes(Kind::Either, false));
    }
}
