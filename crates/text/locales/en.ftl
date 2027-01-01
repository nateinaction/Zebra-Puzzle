# English. Every sentence the game says is built from this file.

title = Zebra Puzzle

tile-subject = The { $name }
tile-def = the { $name }
tile-of = the { $name }

clue-near = { $a } is next to { $b }.
clue-directional = { $a } is somewhere to the left of { $b }.
clue-directional-turned = { $a } is somewhere above { $b }.
clue-vertical = { $a } is in the same position as { $b }.
clue-either = { $a } is in the same position as either { $b } or { $c }.
clue-between = { $a } is directly between { $b } and { $c }.
clue-open = { $a } is in position { $position }.

warning-unknown = That move is not right.
won = You solved it.
lost = The puzzle is lost.
failure-warning-only = Warn me about wrong moves
failure-loss-on-fail = A wrong move loses the puzzle
failure-quiet = Check only when the board is full

family-animals = Animals
family-fruit = Fruit
family-food = Food
family-vehicles = Vehicles
family-objects = Objects
family-sea = Sea life
family-clothes = Clothes
family-plants = Plants
family-weather = Weather
family-weapons = Weapons
family-birds = Birds
family-occupations = Occupations
family-flags = Flags
family-bugs = Bugs
family-farm = Farm animals
family-wildlife = Wildlife
family-ungulates = Ungulates
family-herbivores = Herbivores
family-carnivores = Carnivores
family-mythical = Mythical creatures
family-halloween = Halloween
family-christmas = Christmas
family-winter = Winter
family-astronomy = Astronomy
family-moon-phases = Moon phases
family-vegetables = Vegetables
family-drinks = Drinks
family-desserts = Desserts
family-breakfast = Breakfast
family-handheld = Handheld food
family-sports = Sports
family-music = Instruments
family-technology = Technology
family-health = Health
family-faces = Faces
family-cat-faces = Cat faces
family-hands = Hand gestures
family-night-out = Night out
family-amusement-park = Amusement park
family-office = Office
family-street-signs = Street signs
family-red = Red shapes
family-blue = Blue shapes
family-green = Green shapes
family-orange = Orange shapes
family-purple = Purple shapes
family-yellow = Yellow shapes

board-label = Board
cell-answered = { $family }, position { $position }: { $tile }.
cell-given = { $family }, position { $position }: { $tile }, open clue.
cell-open =
    { $family }, position { $position }: { $count ->
        [one] { $count } candidate
       *[other] { $count } candidates
    }.
cell-detail = Candidates: { $tiles }. Clues that apply: { $clues }.
cell-detail-none = No candidates left.
candidate-open = { $tile }, candidate
candidate-in-clue = { $tile }, candidate, in the highlighted clue
candidate-before-in-clue = { $tile }, candidate, the left tile of the highlighted clue
candidate-after-in-clue = { $tile }, candidate, the right tile of the highlighted clue
candidate-before-in-clue-turned = { $tile }, candidate, the upper tile of the highlighted clue
candidate-after-in-clue-turned = { $tile }, candidate, the lower tile of the highlighted clue
cell-in-clue = { $cell } In the highlighted clue.
cell-before-in-clue = { $cell } The left tile of the highlighted clue.
cell-after-in-clue = { $cell } The right tile of the highlighted clue.
cell-before-in-clue-turned = { $cell } The upper tile of the highlighted clue.
cell-after-in-clue-turned = { $cell } The lower tile of the highlighted clue.
candidate-hidden = { $tile }, hidden
candidate-ruled-out = { $tile }, used elsewhere in this category
announce-chosen = { $tile } chosen for { $family }, position { $position }.
announce-hidden = { $tile } hidden.
announce-restored = { $tile } restored.
announce-cleared = Position { $position } of { $family } cleared.
announce-refused = Nothing changed.
action-choose = Choose
action-hide = Hide
action-restore = Show
action-clear = Clear
action-close = Close
action-cancel = Cancel
new-puzzle = New puzzle
try-again = Try again
clues-heading = Clues
puzzle-code = Puzzle code

clue-kind-near = Next to
clue-kind-directional = Left of
clue-kind-directional-turned = Above
clue-kind-vertical = Same position
clue-kind-either = Either
clue-kind-between = Between
clue-kind-open = Open clue
clue-view-label = Clue view
clue-view-pictures = Pictures
clue-view-words = Words
clue-cross-out = Hide
clue-uncross = Show
clue-lit = highlighted
announce-undone = Undone: { $what }
announce-clue-hidden = Clue hidden. { $clue }
announce-clue-shown = Clue shown. { $clue }
dock-filters = Filters
dock-hidden-clues = Hidden clues
dock-undo = undo
dock-undo-label = Undo the last move
dock-previous = Previous clues
dock-next = Next clues
dock-page = { $current } / { $total }
dock-page-label = Page { $current } of { $total }
dock-show-all = Show all
dock-filter-count = { $remaining } of { $total } remaining
dock-hidden-count =
    { $count ->
        [one] { $count } hidden clue
       *[other] { $count } hidden clues
    }
dock-none-match = No clues match these filters. Turn a filter back on to see more.
dock-all-hidden = Every clue is hidden. Turn on “Hidden clues” to see them.
clue-explain = What kind of clue is this?
clue-used = hidden
clue-trial-used = hidden while trying
branch-cross-out = Cross out
branch-restore = Bring back
branch-cross-out-label = Cross out { $tile }
branch-restore-label = Bring back { $tile }
clue-with-branch-out = { $clue } Crossed out: { $tile }.
clue-with-branch-tried-out = { $clue } Crossed out while trying: { $tile }.
clue-with-branch-tried-back = { $clue } Brought back while trying: { $tile }.
announce-branch-out = Crossed out { $tile }. { $clue }
announce-branch-restored = Brought back { $tile }. { $clue }
branch-try = Try:
branch-trying = Trying:
branch-try-label = Try: { $a } = { $b }
branch-trying-label = Trying: { $a } = { $b }
branch-unplaced = Neither tile is placed yet.
branch-together = Both tiles are placed together.
branch-place = Place { $tile } at position { $position }
announce-branch-trying = Trying: { $clue }

setup-heading = New puzzle
setup-size = Board size
setup-size-preset-label = Choose a board size
setup-size-small = Small ({ $categories }×{ $positions })
setup-size-classic = Classic ({ $categories }×{ $positions })
setup-size-large = Large ({ $categories }×{ $positions })
setup-categories = Categories
setup-positions = Positions
setup-step-down = { $what }: one fewer
setup-step-up = { $what }: one more
setup-categories-most = Up to { $max } with your tile sets
setup-positions-most = Up to { $max }
setup-open = Open clues
setup-open-help = Clues that reveal where a tile goes at the start. Fewer open clues make a harder puzzle. At most { $max } for this board size.
setup-preset-label = Fill in the number of open clues
setup-preset-many = Many
setup-preset-some = Some
setup-preset-none = None
setup-failure = When you make a wrong move
setup-failure-note = This is fixed once the puzzle starts.
failure-warning-only-help = The move is refused with a warning. You can keep playing.
failure-loss-on-fail-help = The first wrong move ends the puzzle as a loss.
failure-quiet-help = Nothing is checked until the board is full. Then it is a win or a loss.
setup-start = Start
setup-starting = Making your puzzle…
setup-error-number = Please enter whole numbers for the size and the open clues.
setup-error-too-few-categories = A board needs at least { $min } categories.
setup-error-too-few-positions = A board needs at least { $min } positions.
setup-error-too-large = A board can have at most { $categories } categories and { $positions } positions.
setup-error-too-many-open =
    { $max ->
        [one] At most { $max } open clue fits this board size.
       *[other] At most { $max } open clues fit this board size.
    }
setup-error-no-puzzle = No puzzle with these settings was found. Try fewer open clues.
setup-error-internal = Something went wrong making the puzzle. Please try different settings.

data-heading = Your data
data-local-only = Your data is stored only on this device, in your browser. Nothing is sent anywhere. Clearing your browser data erases it.
data-tilesets = Tile sets
data-tilesets-all = Select all
data-tilesets-none = Clear all
tileset-shapes = Colored shapes
tileset-help = Each category on a board is drawn from one of the sets you turn on.
tileset-most = Enough for a board with up to { $max } categories.
tileset-count = { $on } of { $total } on
tileset-group-creatures = Animals and creatures
tileset-group-food = Food and drink
tileset-group-nature = Nature and seasons
tileset-group-things = Things and places
tileset-group-people = People and faces
data-export = Export
data-export-download = Download your data
data-export-note = Everything on this page, with your stats, in one file.
data-import = Import
data-import-label = Paste an exported file here
data-import-preview = Preview
data-import-apply = Replace my data with this file
data-import-summary =
    This file holds { $wins ->
        [one] { $wins } win
       *[other] { $wins } wins
    }, { $losses ->
        [one] { $losses } loss
       *[other] { $losses } losses
    }, { $sets ->
        [one] { $sets } tile set
       *[other] { $sets } tile sets
    } and { $tips ->
        [one] { $tips } dismissed tip
       *[other] { $tips } dismissed tips
    }. Timed puzzles: { $timed }. Applying it replaces your current data.
data-import-done = Your data was replaced.
data-error-malformed = That is not a valid data file: { $detail }
data-error-format = That file is not a Zebra Puzzle data file.
data-error-version = That file has a newer or unknown version of the { $section } section.
data-error-invalid = That file has a value that is not allowed: { $detail }
data-erase-heading = Erase
data-erase = Erase all my data
data-erased = Your data was erased from this device. Files you exported and copies anyone else holds are not affected.
data-notice-unavailable = Your browser is not letting this page store data, so your settings and totals will not be kept.
data-notice-unreadable = Saved data could not be read, so defaults are being used. Importing a file or finishing a puzzle will replace it.
data-notice-save-failed = Your data could not be saved on this device.
setup-error-tiles = A board with { $needed } categories needs { $needed } families that can be played together. The tile sets you turned on give only { $available }.
tileset-short-title = These tile sets cannot fill the board
tileset-clash = Sets that share a tile are never on the same board:
tileset-pair = { $first } and { $second }
tileset-clash-more =
    { $count ->
        [one] And { $count } more pair
       *[other] And { $count } more pairs
    }
tileset-not-with = Not on a board with { $sets }
tileset-enable-all = Turn on every set
tileset-choose = Choose tile sets

menu-label = Menu
menu-settings = Settings
settings-title = Settings
settings-appearance = Appearance
settings-play = While you play
settings-stats = Statistics
theme-label = Theme
theme-system = Match my device
theme-light = Light
theme-dark = Dark
language-label = Language

sound-label = Sound
volume-label = Volume
volume-percent = { $percent }%
timer-toggle = Time my puzzles
timer-help = Shows how long you have played, and keeps your best, average and total times for each kind of puzzle. A puzzle you have already started is not timed. Turning the timer off hides the times you have; you can clear them under “Your data”.
timer-value = Time: { $time }
timer-average = Average for this kind of puzzle: { $time }

help-open = How to play
help-label = Help: { $topic }
help-close = Close
help-example = Example
help-for-example = For example:
help-position-line = { $tile }: position { $position }
help-page-title = How to play
back-to-puzzle = Back to the puzzle
teach-goal-title = The goal
teach-goal-text = Place every tile so that each category has each tile exactly once, using the clues to work out where each one goes.
teach-goal-example = A solved board has every tile exactly once in each category, and every clue is true.
teach-board-title = Using the board
teach-board-text = Tap a tile inside a cell to choose it for that cell or to hide it; tap it again to take that back.
teach-board-example = Here one tile is chosen in a cell and the rest of its category is still undecided.
teach-near-title = Next to
teach-near-text = Two tiles are in neighboring positions, in either order.
teach-directional-title = Left of
teach-directional-text = One tile is somewhere to the left of the other, not necessarily right beside it. While the clue is highlighted, the left tile points left and the right tile points right.
teach-directional-title-turned = Above
teach-directional-text-turned = One tile is somewhere above the other, not necessarily right beside it. While the clue is highlighted, the upper tile points up and the lower tile points down.
teach-vertical-title = Same position
teach-vertical-text = Two tiles from different categories are in the same position, one above the other.
teach-vertical-text-turned = Two tiles from different categories are in the same position, side by side.
teach-either-title = Either
teach-either-text = One tile is in the same position as either of two tiles from another category. Once you know it is not one of them, cross that one out: the clue then says just what is left.
teach-between-title = Between
teach-between-text = One tile is exactly between two others, one position away from each. The outer two can be in either order.
teach-open-title = Open clue
teach-open-text = A clue that shows where a tile goes from the start.
teach-order-either = Either order
teach-order-fixed = This order only
teach-scene-fits = Fits the clue
teach-scene-swapped = Also fits: the other way round
teach-scene-apart = Also fits: further apart
teach-scene-elsewhere = Also fits: another position
teach-scene-gap = Breaks the clue: too far apart
teach-scene-reversed = Breaks the clue: the wrong way round
teach-scene-split = Breaks the clue: different positions
teach-failure-title = Wrong moves
teach-failure-text = You choose what happens after a wrong move when you start a puzzle, and it stays that way until the puzzle ends.
teach-failure-example = A warning refuses the move and lets you keep playing; a loss ends the puzzle on the first wrong move; quiet checks only when the board is full.
note-first-board = Tip: tap a tile to choose or hide it. The ? buttons explain each part.
note-first-warning = A warning means that move would break a clue. Nothing was changed.
note-dismiss = Got it
data-tips = Tips
data-tips-note = Bring back the tips you have dismissed.
data-tips-reset = Show tips again
data-tips-reset-done = The tips will show again.
data-stats-note = Removes every count and time, including the ones you have switched off. Your settings and tile sets stay.
data-stats-clear = Clear my stats
data-stats-cleared = Your stats were cleared.
confirm-stats-title = Clear your stats?
confirm-erase-title = Erase all your data?
confirm-note = This cannot be undone. If you might want it back, download your data first.
data-erase-note = This removes everything stored in this browser. It cannot reach files you exported or copies held elsewhere.

feedback-open = Feedback
feedback-title = Feedback notes
feedback-help = Jot down anything you notice. Notes are saved in this browser as you write and are not sent anywhere.
feedback-placeholder = Write your notes here
feedback-diag-toggle = Diagnostic summary
feedback-diag-help = Nothing is sent automatically. Review the exact text below before copying or downloading it to attach to a report.
feedback-diag-include-seed = Include puzzle seed (off by default)
feedback-diag-preview-label = Diagnostic summary preview
feedback-diag-copy = Copy diagnostic summary
feedback-diag-download = Download summary
feedback-diag-copied = Diagnostic summary copied.
feedback-diag-copy-failed = Could not copy automatically. Select the text above and copy it manually.

stats-title = Stats
stats-overall = All puzzles
stats-by-kind = By kind of puzzle
stats-size = { $categories }×{ $positions } board
stats-time = Time played
stats-played = Puzzles played
stats-wins = Wins
stats-losses = Losses
stats-win-rate = Win rate
stats-percent = { $percent }%
stats-wrong = Wrong moves
stats-flawless = Flawless wins
stats-best = Best time
stats-average = Average time
stats-total = Total time
stats-none = None yet
stats-unchecked = Not checked
stats-empty = No finished puzzles yet. Solve one and it will show up here.
stats-note = Only finished puzzles count. A puzzle you leave part-way adds nothing.
stats-times-note = Best and average times are for puzzles you solved. Time played also counts the ones you lost.
stats-quiet-note = Puzzles checked only when full are not counted in flawless wins or wrong moves.
stats-toggle = Keep stats
stats-toggle-help = Counts your finished puzzles on this device and adds the Stats page to the menu. When this is off, nothing is counted and the page is hidden. What you already have stays until you clear it under “Your data”.
stats-results-toggle = Count wins and losses
stats-results-help = Also gives your win rate, and wrong moves and flawless wins where a wrong move loses the puzzle.
stats-wrong-toggle = Count wrong moves
stats-wrong-help = Also counts your flawless wins, the ones without a wrong move.
stats-choose = You choose what is counted in Settings. Times are kept only while the timer is on.

trial-start = Try a path
trial-short = Try
trial-finish = Finish path
trial-finish-short = Finish
trial-resume = Back to path
trial-active = Trying a path
trial-moves =
    { $count ->
        [one] { $count } change
       *[other] { $count } changes
    }
trial-keep = Keep
trial-discard = Discard
trial-explain = Explain trying a path
announce-trial-started = Trying a path. Moves are not checked until you keep them.
announce-trial-discarded = Discarded the tried path.
announce-trial-kept = Kept the tried path.
cell-trial-answered = { $family }, position { $position }: { $tile }, tried.
cell-trial-locked = { $family }, position { $position }: { $tile }, locked while trying.
candidate-trial-hidden = { $tile }, hidden while trying
candidate-trial-locked = { $tile }, hidden before trying
candidate-trial-ruled-out = { $tile }, ruled out while trying
teach-trial-title = Try a path
teach-trial-text = Test an idea on the board without checking it against the solution. Discard snaps back to where you started; keep applies your changes as real moves.
teach-trial-example = Handy when an either clue leaves two branches: try one branch, follow the clues, and discard if it hits a dead end.

candidate-marked = { $label }, marked to hide
tutorial-list-or = { $first } or { $last }
tutorial-list-and = { $first } and { $second }
tutorial-at-position = { $a } in position { $position }
tutorial-reason-directional-after = If { $a } were in position { $positions }, { $b } would have nowhere to go to its right.
tutorial-reason-directional-after-turned = If { $a } were in position { $positions }, { $b } would have nowhere to go below it.
tutorial-reason-directional-before = If { $a } were in position { $positions }, { $b } would have nowhere to go to its left.
tutorial-reason-directional-before-turned = If { $a } were in position { $positions }, { $b } would have nowhere to go above it.
tutorial-reason-vertical = { $b } cannot be in position { $positions }, and the two go together, so { $a } cannot be there either.
tutorial-reason-either-subject = Neither { $b } nor { $c } can be in position { $positions }, so { $a } cannot be there.
tutorial-reason-either-branch = { $b } cannot go with { $c }, so it must go with { $a }. That cannot happen in position { $positions }.
tutorial-reason-either-other = Position { $positions } must hold { $b } or { $c }, so there is no room for { $a }.
tutorial-reason-near = If { $a } were in position { $positions }, { $b } would have no place right beside it.
tutorial-reason-between-middle = If { $a } were in position { $positions }, { $b } and { $c } could not sit on both sides of it.
tutorial-reason-between-outer = If { $a } were in position { $positions }, there would be no room for { $b } beside it and { $c } just beyond.
tutorial-dead-vertical = There is no position left where { $a } and { $b } can go together.
tutorial-dead-clue = This can no longer be true: { $clue }
tutorial-dead-no-place = { $a } has nowhere left to go.
tutorial-still-fits = Not ruled out: { $a } still fits in position { $position }, for example with { $others }.
tutorial-not-ruled-out-by-clue = { $a } is not ruled out here by this clue, so it has to stay for now.
tutorial-no-clue-rules-out = No clue rules out { $a } there. Hide a tile only when a clue shows it cannot fit.
tutorial-suppose-why = { $a } goes with { $b } or { $c }, and you cannot tell which yet. Pick either branch and see where it leads. Nothing on a path is final.
tutorial-dead-branch = { $reason } So { $a } cannot go with { $b }.
tutorial-cross-why = { $a } cannot go with { $b }, so the other branch of the clue must be true.
tutorial-cross-do = Tap the highlighted clue, then Cross out { $tile }.
tutorial-unproved-why = { $a } is still possible. Cross a branch out only when it cannot be true.
tutorial-unproved-do = Tap the highlighted clue, then Bring back { $tile }.
tutorial-forced-filled = Only one choice was left for { $a }, so it filled in automatically.
tutorial-compare-ask = Could { $a } go with either branch? Check each branch against the other clues.
tutorial-compare-solved = { $clues } So { $a } cannot go with { $b }.
tutorial-compare-cant-tell-wrong = You can tell this time. Pair { $a } with each branch in turn, and read the other clues again.
tutorial-compare-wrong-branch = { $a } is still possible. Cross a branch out only when another clue contradicts it.

tutorial-welcome-title = New here?
tutorial-welcome-text = Learn the clues by solving one small puzzle, with a coach beside you.
tutorial-welcome-start = Try the guided puzzle
tutorial-welcome-dismiss = Dismiss offer
tutorial-help-title = Learn by playing
tutorial-help-text = Solve one small puzzle with a coach beside you, or practice each kind of clue on its own.
tutorial-help-guided = Play the guided puzzle
tutorial-help-drills = Practice every clue
tutorial-practice-clue = Practice this clue
tutorial-try-in-guided = Try one in the guided puzzle
tutorial-back-help = Back to How to play
tutorial-back-setup = Back to New puzzle
tutorial-guided-title = Guided puzzle
tutorial-drills-title = Clue drills
tutorial-coach-label = Coach
tutorial-lesson-label = Lesson
tutorial-chapters-label = Kinds of clue
tutorial-round-label = Round { $number }
tutorial-how-to-hide = Hide each tile marked ✕: tap it, then Hide.
tutorial-habit-near = Ask: with this tile here, is there a free place right beside it?
tutorial-habit-directional = Check the two ends first. The first tile can never be last, and the second can never be first.
tutorial-habit-vertical = Compare the two tiles. Wherever one is out, the other is out too.
tutorial-habit-either = Look for a position where neither of the two can be. Once one of them is out for good, the clue is just “same position”.
tutorial-habit-between = The middle tile can never be at an end, and the outer two are always exactly two apart.
tutorial-verdict-choose = Yes. That follows from: { $clue }
tutorial-verdict-unproved = That is right, but no single clue shows it yet. If it was a guess, undo it and look for the clue that proves it.
tutorial-verdict-wrong-choose = The clues do not put that tile there. Hide what cannot fit first, and the answer is what is left.
tutorial-stage-suppose = No clue helps on its own. Time to try a path
tutorial-stage-dead = Dead end
tutorial-stage-fits = Everything fits
tutorial-stage-loose = This path proves nothing
tutorial-stage-cross = Now you know something new
tutorial-stage-unproved = Nothing rules that branch out yet
tutorial-stage-on-path = On the path: what follows?
tutorial-stage-one-branch = One branch left, so it is now “same position”
tutorial-stage-new-kind = New kind of clue: { $kind }
tutorial-stage-how = Here is how: { $kind }
tutorial-stage-again = { $kind } again. Which tiles are ruled out?
tutorial-stage-alone = Your turn. Which clue rules something out now?
tutorial-alone-tip = Tap a clue to highlight its tiles on the board.
tutorial-suppose-do = Tap the highlighted clue, then Try the branch you pick.
tutorial-dead-do = Press { $finish }, then { $discard }. You will be back where you started.
tutorial-fits-why = Every cell is filled and every clue holds, so this is the answer.
tutorial-fits-do = Press { $finish }, then { $keep }.
tutorial-loose-why = Nothing broke, but that does not make the idea true. Only a dead end proves something.
tutorial-loose-do = Press { $finish }, then { $discard }. Then try the other branch.
tutorial-more-which = Which clue?
tutorial-more-show = Show me
tutorial-guided-done-text = Every step came from a clue. When none helped on its own, you tried a path.
tutorial-guided-done-drills = Practice each kind of clue
tutorial-drill-title-watch = Watch how it works
tutorial-drill-title-turn = Your turn
tutorial-drill-title-alone = Now without help
tutorial-drill-task = Hide every tile this clue rules out.
tutorial-drill-done = That is everything this clue rules out.
tutorial-drill-wrong-choose = Not yet: this clue still leaves other places for that tile. Hide what cannot fit first.
tutorial-drill-next = Next
tutorial-drill-again = Again
tutorial-drill-done-one-title = That is { $kind }.
tutorial-drill-done-one-text = Go back and look for one like it, or run through these again.
tutorial-drill-done-all-title = You know every kind of clue.
tutorial-drill-done-all-text = In a real puzzle they work together: what one rules out gives the next one something to do. When none of them helps, you can try a path. The guided puzzle shows how.
tutorial-drill-done-all-guided = Use them on a small puzzle
tutorial-compare-title = Compare the clues
tutorial-compare-cant-tell = Can’t tell yet
tutorial-compare-one-left = One branch is left, so the clue now says “same position”. No path needed.
tutorial-compare-both-fit-1 = Right: both branches still fit. Leave the clue for now and come back when you know more.
tutorial-compare-both-fit-2 = If no other clue helps either, that is the time to try a path.
tutorial-broken = This lesson could not be loaded.
