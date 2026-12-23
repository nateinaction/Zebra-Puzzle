# Release checklist

A release needs two things: CI green, and every item below ticked by a person.
The automated gate cannot run a screen reader, hear a sound or read the other languages, so
those items are here.

## 1. The automated gate (CI and the nightly job)

Run the nightly workflow by hand (`gh workflow run nightly`) and read its result
before releasing; it runs the exact-minimum oracle and the Kani proofs.

- [ ] `check`: format, lints (warnings are errors) on native and wasm32, tests on native and wasm32, golden vectors on both.
- [ ] `deny`: licences, advisories, bans, sources.
- [ ] `site` and `reproducible`: the site builds, builds again with identical bytes, stays inside `size-budget.txt`, and the whole browser suite (`e2e/tests/`) and Linux visual regression (`e2e/visual.mjs`) pass against the built site. That suite includes the automated accessibility audit (WCAG 2.2 A and AA, both themes, across the six supported languages: English, Spanish, French, German, Portuguese, and Russian, with English, Spanish, German, and Russian audited in CI), the Content Security Policy and no-foreign-request check, and offline play.
- [ ] `nightly`: oracle and measurements run; the Kani proofs pass (they have not been run yet at the time of writing).

## 2. People

A real assistive-technology pass cannot be replaced by the audit. Record who did
each one, on what, and the date, in the release pull request.

- [ ] **Screen reader, keyboard only.** Finish a puzzle on 3x4, 4x5, 6x6 and 8x8 with VoiceOver (macOS and iOS), NVDA or JAWS (Windows) and TalkBack (Android). Cells announce briefly with detail on request (`i`); focus returns to the cell or candidate after the popover; announcements are heard in order and not dropped when moves come quickly; the rotated board reads in the same order.
- [ ] **Grid versus table.** Compare the `role=grid` board with the table-and-buttons fallback in each screen reader (the spike on the map left this open). If the grid does not hold, switch the front end; the core and `View` do not change.
- [ ] **Keyboard only, no screen reader.** Every action reachable; focus always visible; nothing needs a pointer.
- [ ] **Phones.** A real phone in portrait and landscape: the 4x5 and 6x6 boards, tapping a candidate, the bottom-sheet popover, pinch zoom, rotating mid-puzzle.
- [ ] **Colour.** View each tile set through a colour-blindness simulation and confirm every tile can still be told apart by shape or name.
- [ ] **Sound.** Listen to the four cues: they are distinguishable by pitch direction alone, not loud, and the switch and volume work.
- [ ] **Each language, by a fluent reader.** They sign off every clue sentence (all five kinds, every gender pairing), the interface text, the teaching text and the golden sentences, for meaning as well as words. The French, German, Portuguese and Russian text is a first draft that no fluent reader has seen yet.
- [ ] **French.** Elision of the article (l'ours, de l'orange), the choice of "tuile" for tile and "indice" for clue, and that the spaces before colons are acceptable without a non-breaking space.
- [ ] **German.** The dative after neben, von and zwischen for all three genders, the weak noun Bär (neben dem Bären), the adjective endings of every colored shape (roter Kreis, der rote Kreis, dem roten Kreis), and "orangefarben" and "violett" as the colors.
- [ ] **Portuguese.** Read by one reader from Brazil and one from Portugal. Words were chosen to be shared where they differ (cão, trem, ônibus, calça, tênis, abacaxi, presente, rosquinha); say which a reader would change.
- [ ] **Russian.** The genitive and instrumental of every tile name and every shape (слева от кошки, рядом с кошкой, красной звездой), the agreement of each color with its noun, and the impersonal wording of moves (Выбрано …, Скрыто …), which avoids agreeing with the tile's gender.
- [ ] **State inventory.** Read `docs/state-inventory.md` against the finished game; every state has at least two channels, one of them text.

## 3. Owner decisions

- [ ] Choose a host (`docs/hosting.md`), enable it, and run the deploy workflow by hand.
- [ ] Add a `LICENSE` file for the licence the crates declare (`GPL-2.0-only`), once the original's licence version question is settled.
- [ ] Decide whether to move ADRs 0001 to 0007 from `proposed` to `accepted`.
- [ ] Read the "Not automated yet" notes at the end of each ADR and accept or schedule each.

## 4. Retire the old page

Only after sections 1 to 3 are ticked. The old jQuery game is in the repository's
history and nothing else depends on it.

```sh
git rm -r index.html js styles images audio
```

- [ ] Remove the legacy jQuery files above.
- [ ] Replace the legacy 2011 `README` (which still describes the old jQuery v0.07 page) with an up-to-date `README.md` describing the current project, how to build and test it, and where the docs live.
- [ ] Confirm the deployed site serves the new build from its root.

## 5. Pull requests

Every implementation pull request carries a **Conformance** section answering the
questions in `.github/pull_request_template.md`. For a change that touches
generation, that includes ADR 0006: the independent solver still confirms one
solution, the deduction rules still solve it, no clue can be removed, the
generator still fails closed, and the golden vectors still match on native and
wasm32 (and the generator version was bumped if they changed on purpose).
