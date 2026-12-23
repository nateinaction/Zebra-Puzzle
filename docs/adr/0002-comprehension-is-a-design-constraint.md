---
status: accepted
---

# Everyone can understand: comprehension is a design constraint

**No feature ships without a way for the player to learn it in context.**

A player must always be able to tell what the game is asking and, where the chosen failure setting allows it without spoiling the puzzle (ADR 0009), why a guess was wrong. Every feature, from the hide button to each clue type, comes with a teaching tool the player can reach without leaving the puzzle. The tool can be anything that works: an example they can tap, a one-time hint the first time a clue type appears, a rules reference, a forgiving mode like warning-only, or an explanation after a wrong guess. We don't mandate a tutorial. A tutorial is one teaching tool among several, and for a puzzle it is often the weakest, because the player has forgotten it by the time the clue it covered turns up.

A teaching tool meets the bar when a player who has never seen the feature can use it correctly after using the tool. A tooltip that restates a label doesn't count, and neither does a link out to documentation.

Teaching tools are always available and never forced. They can be dismissed, skipped and replayed, consistent with ADR 0003.

## Consequences

- **Definition of done.** Each feature spec or ticket answers "how is this taught?" A blank answer means the feature isn't done.
- **Teaching meets ADR 0001.** A teaching tool is perceivable through at least two channels, so video-only or hover-only explanations fail.
- **Language is part of comprehension.** Every teaching tool, clue, message and announcement is understandable in every supported language, and a translation must preserve meaning, not only words. In a deduction puzzle, "next to" and "between" are different clues, and a loose translation changes the answer. Supported languages are English, Spanish, French, German, Portuguese and Russian.
- **No hard-coded text.** Player-facing text is a translatable message, and the interface declares the language it is using, so screen readers pronounce it correctly. Sentences are produced outside the core from compiled-in Project Fluent files (ADR 0012).
- **Consistent terms.** The interface uses the words in `GLOSSARY.md`, so "clue" never becomes "hint" halfway through.
- **No hidden state.** Hidden candidates and used clues are visible and reversible, so the player never has to hold them in their head.

## How we check

Methods: **Test**, **Lint**, **Checklist**, **Player test**, **Intent** (see ADR 0001).

- **Every feature answers "how is this taught?"** Checklist. The pull request template asks, and a blank answer blocks the merge.
- **No hard-coded text.** Test. A pseudo-locale run fails if any player-facing string is not from the message files.
- **Every message exists in every supported language.** Test.
- **Translations preserve meaning.** Checklist. A fluent reader of each language signs off, as decided in the text ticket, and the golden sentence per clue kind is checked.
- **Consistent terms.** Lint. Words `GLOSSARY.md` tells us to avoid ("hint", "grid", "piece") fail in message files and UI strings.
- **No hidden state.** Test. Hidden candidates and used clues are fields of `View`.
- **A player who never saw the feature can use it correctly after the tool.** Player test, not a release gate, so it is Intent until it is run.

### Where these checks live

- **How is this taught?** `.github/pull_request_template.md` asks it in every pull request.
- **No hard-coded text:** `crates/policy/tests/policy.rs` fails on literal text in the views. This is a source lint rather than the pseudo-locale run the bullet above describes.
- **Messages in every language:** `crates/text` tests that every message English defines exists in every other language and formats with every argument the game passes, every topic and family has its messages, and every clue kind has a golden sentence in each language.
- **Consistent terms:** `crates/policy/tests/policy.rs` fails when an English message uses a word the glossary says to avoid.
- **No hidden state:** hidden candidates are `CellView.hidden` in `View`.
- **Teaching:** `e2e/tests/teaching-and-nav.spec.mjs` checks every topic has a sentence, a picture and an example, a "?" returns focus, and tips show once.

### Not automated yet

- A fluent reader's sign-off of each language's text (the checklist).
- **Deviation:** used-clue marks are held by the front end, not by `View`, so they do not meet "used clues are fields of `View`" literally. They are still visible and reversible (text, mark and `aria-pressed`), and are not part of puzzle state.
- Whether a player who has never seen a feature can use it after the tool (Intent until a player test is run).
