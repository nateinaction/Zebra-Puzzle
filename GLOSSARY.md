# Zebra Puzzle

A logic-deduction game (also called Einstein's Puzzle) in which the player uses clues to work out which tile belongs in every cell of a board.

## Language

**Puzzle**:
One generated board with its clues and its single solution. It is identified by its board size, open clue count, generator version and seed.
_Avoid_: Game, level

**Seed**:
The fixed input that, with the other puzzle settings, always produces the same puzzle.
_Avoid_: Random number, key

**Board**:
The whole grid of cells that makes up one puzzle.
_Avoid_: Grid, table

**Category**:
One kind of thing on the board, such as animals or foods. Each category has one tile in every position.
_Avoid_: Row (ambiguous), type

**Position**:
A place in line across the board. Every category has exactly one tile at each position.
_Avoid_: Column (ambiguous), slot

**Cell**:
The spot where one category meets one position. It holds exactly one answer.
_Avoid_: Square, box

**Tile**:
One symbol that can be placed in a cell.
_Avoid_: Piece, icon, card

**Candidate**:
A tile that is still possible for a cell, because the player hasn't hidden it or ruled it out.
_Avoid_: Option, possibility

**Clue**:
A rule shown to the player that limits where tiles can go: near, directional, vertical, either, between, or open.
_Avoid_: Hint, rule

**Near clue**:
A clue saying two tiles are in adjacent positions.

**Directional clue**:
A clue saying one tile is somewhere to the left of another, at any distance.

**Vertical clue**:
A clue saying two tiles of different categories are in the same position.

**Either clue**:
A clue saying one tile is in the same position as either of two distinct tiles from another category.

**Between clue**:
A clue saying one tile is exactly one position from each of two others, in either order.

**Deduction rule set**:
The fixed rules by which a player (or the generator's solver) narrows candidates from the clues: local constraint propagation plus 1-ply `Either` branch refutation (up to 6 sweeps), with no guessing or arbitrary backtracking. A puzzle is solvable when these rules alone determine every cell.
_Avoid_: Solver, strategy

**Open clue**:
A clue that reveals a tile's answer in advance, so the player starts with that cell solved.
_Avoid_: Given, pre-revealed tile

**Tile set**:
A named collection of tile families that gives tiles their art, either emoji or generated colored shapes. Players choose which sets are enabled.
_Avoid_: Theme, icon set, skin

**Tile family**:
A named group of tiles inside a tile set, such as animals. Each category on a board is drawn from one family.
_Avoid_: Category (that is a board row), deck

**Theme**:
The light or dark appearance of the interface. It has nothing to do with tile art.
_Avoid_: Mode, skin

**Win**:
The puzzle is finished with every cell correctly answered.

**Failure setting**:
How the game responds to a wrong guess: warning only, loss on fail, or quiet. It is fixed when a puzzle starts.

**Loss**:
The puzzle ends unsolved: on a wrong guess under "loss on fail", or when the board is full and wrong under "quiet".
_Avoid_: Game over

**Warning**:
Feedback shown for a wrong guess when the failure setting is "warning only". The wrong move is not applied and the puzzle continues.
_Avoid_: Error, penalty

**Quiet**:
The failure setting that checks nothing during play, so wrong tiles can be fixed until the board is full.
_Avoid_: Silent, no-feedback mode

**Timer**:
An optional count of the time a puzzle has been in play. It is off until the player turns it on.
_Avoid_: Clock, stopwatch

**Play time**:
How long the player spent on a timed puzzle. After a win, the timer shows the average over solved puzzles with the same board size, open clue count and failure setting; on the stats page, best and average times cover solved puzzles of a board size and failure setting, while total time played also counts timed losses.

**Wrong move**:
A choice or a hide that the solution contradicts. Under "warning only" each one brings a warning, under "loss on fail" the first one is the loss, and under "quiet" they are not counted.
_Avoid_: Mistake

**Flawless win**:
A win without a wrong move. It is not known under "quiet", which checks none.
_Avoid_: Perfect

**Stats**:
Sums over finished puzzles, for all of them and for each board size and failure setting. A puzzle left part-way counts for nothing. The player can turn off all stats, or only the wins and losses, the wrong moves or the timer.

**Zen mode**:
The default way of playing: no timer and no score, only a win or a loss, with running totals of each.

**Try a path**:
A temporary scratchpad checkpoint where the player can test tentative choices and hides on the board without checking against the solution, then either discard them back to the checkpoint or keep them as real moves.
