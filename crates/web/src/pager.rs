//! What the clue dock shows: which clues pass its filters, and where in the
//! list the current page starts. Plain values; the page measures how many
//! clues fit and asks this module only to move.

use crate::clues::Kind;

/// The dock's filters and place in the list of clues that pass them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pager {
    /// Kinds of clue switched off.
    off: Vec<Kind>,
    /// Crossed-out clues are tucked away unless this is set.
    show_hidden: bool,
    /// The clue area is folded away, leaving only the bar.
    folded: bool,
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

    /// Whether the clue area is folded away.
    #[must_use]
    pub const fn folded(&self) -> bool {
        self.folded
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

    /// The clue area folded away if it was open, and open if it was folded.
    #[must_use]
    pub fn toggled_fold(&self) -> Self {
        Self {
            folded: !self.folded,
            ..self.clone()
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
        !self.folded && !self.trail.is_empty()
    }

    /// Whether there is a page after one that shows `shown` clues, out of
    /// `passing` that pass the filters.
    #[must_use]
    pub const fn can_go_forward(&self, shown: usize, passing: usize) -> bool {
        !self.folded && self.start + shown < passing
    }

    fn at_first_page(&self) -> Self {
        Self {
            start: 0,
            trail: Vec::new(),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Pager;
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
    fn the_arrows_stop_at_the_ends_and_while_folded() {
        let first = Pager::default();
        assert!(!first.can_go_back());
        assert!(first.can_go_forward(3, 5));
        assert!(!first.can_go_forward(5, 5));
        let second = first.forward(3);
        assert!(second.can_go_back());
        assert!(!second.can_go_forward(2, 5));
        let folded = first.forward(3).toggled_fold();
        assert!(folded.folded());
        assert!(!folded.can_go_back());
        assert!(!folded.can_go_forward(1, 9));
        assert!(!folded.toggled_fold().folded());
    }

    #[test]
    fn folding_keeps_the_place() {
        assert_eq!(Pager::default().forward(3).toggled_fold().start(), 3);
    }
}
