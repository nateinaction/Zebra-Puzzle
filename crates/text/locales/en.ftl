# English. Every sentence the game says is built from this file.

title = Zebra Puzzle

tile-subject = The { $name }
tile-def = the { $name }
tile-of = the { $name }

clue-near = { $a } is next to { $b }.
clue-directional = { $a } is somewhere to the left of { $b }.
clue-vertical = { $a } is in the same position as { $b }.
clue-between = { $a } is directly between { $b } and { $c }.
clue-open = { $a } is in position { $position }.

warning-broken = That move breaks clue { $number }: { $clue }
warning-unknown = That move is not right.
won = You solved it.
lost = The puzzle is lost. The solution is shown.
failure-warning-only = Warn me about wrong moves
failure-loss-on-fail = A wrong move loses the puzzle
failure-quiet = Check only when the board is full

family-animals = Animals
family-fruit = Fruit
family-food = Food
family-vehicles = Vehicles
family-nature = Nature
family-objects = Objects
family-sea = Sea life
family-clothes = Clothes
family-red = Red shapes
family-blue = Blue shapes
family-green = Green shapes
family-orange = Orange shapes
family-purple = Purple shapes
family-yellow = Yellow shapes

board-label = Board
cell-answered = { $family }, position { $position }: { $tile }.
cell-given = { $family }, position { $position }: { $tile }, given.
cell-open = { $family }, position { $position }: { $count } candidates.
cell-detail = Candidates: { $tiles }. Clues that apply: { $clues }.
cell-detail-none = No candidates left.
candidate-open = { $tile }, candidate
candidate-hidden = { $tile }, hidden
candidate-ruled-out = { $tile }, used elsewhere in this row
announce-chosen = { $tile } chosen for { $family }, position { $position }.
announce-hidden = { $tile } hidden.
announce-restored = { $tile } restored.
announce-cleared = Position { $position } of { $family } cleared.
announce-refused = Nothing changed.
action-choose = Choose
action-hide = Hide
action-restore = Restore
action-clear = Clear
action-close = Close
new-puzzle = New puzzle
clues-heading = Clues
solution-heading = Solution
puzzle-code = Puzzle code

clue-kind-near = Next to
clue-kind-directional = Left of
clue-kind-vertical = Same position
clue-kind-between = Between
clue-kind-open = Given position
clue-view-label = Clue view
clue-view-pictures = Pictures
clue-view-words = Words
clue-mark-used = Mark as used
clue-unmark-used = Unmark
clue-used = used
clue-broken = broken

setup-heading = New puzzle
setup-size = Board size
setup-categories = Rows (categories)
setup-positions = Columns (positions)
setup-open = Given positions
setup-open-help = Positions revealed at the start. Fewer given positions make a harder puzzle. At most { $max } for this board size.
setup-preset-label = Fill in the number of given positions
setup-preset-many = Many
setup-preset-some = Some
setup-preset-none = None
setup-failure = When you make a wrong move
setup-failure-note = This is fixed once the puzzle starts.
failure-warning-only-help = The move is refused and a warning names the clue it breaks. You can keep playing.
failure-loss-on-fail-help = The first wrong move ends the puzzle as a loss, and the solution is shown.
failure-quiet-help = Nothing is checked until the board is full. Then it is a win or a loss.
setup-start = Start
setup-error-number = Please enter whole numbers for the size and given positions.
setup-error-too-few-categories = A board needs at least { $min } rows.
setup-error-too-few-positions = A board needs at least { $min } columns.
setup-error-too-large = A board can have at most { $max } rows and { $max } columns.
setup-error-too-many-open = At most { $max } given positions fit this board size.
setup-error-no-puzzle = No puzzle with these settings was found. Try fewer given positions.
setup-error-internal = Something went wrong making the puzzle. Please try different settings.
