# The card grid outside the layout engine (F2190)

[한국어](card-grid.ko.md)

The rules of the sizes are R5 of `packages/soksak/docs/layout.md`. They stand in three copies: `packages/soksak` (TypeScript), the `layout`
package of mygo (Go) and the `layout` module of gpuikit (Rust).

## What plain CSS gives

`node packages/card-grid/css/compare.mjs --seed 7 --count 300` writes random slicing trees as flex styles (`css/grid-css.mjs`) and compares
Chrome with the library. The styles need no size of the plane: a share times 100 as `flex-grow`, the frames as `flex-basis`, the costs inside
as a minimum, a px size that shrinks in its proportion, a fixed card that shrinks last, and beside a px size the part of one least card that
each kid holds. 300 trees per cell; the cell is the trees that differ by more than 0.25 points, and in brackets those where each cut holds
its costs and the gap is whole.

| Trees | 1600 x 1000, gap 1 | gap 12 | 900 x 600, gap 1 | gap 12 | 200 x 150, gap 1 | gap 12 |
| --- | --- | --- | --- | --- | --- | --- |
| shares | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 8 (0) |
| px sizes | 0 (0) | 0 (0) | 4 (0) | 6 (0) | 194 (24) | 228 (18) |
| group cards | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 12 (0) | 191 (0) |
| px sizes and group cards | 0 (0) | 8 (5) | 25 (13) | 51 (18) | 236 (7) | 271 (3) |

The trees in brackets that were read (three of 900 x 600 at gap 1) are case B below: the room is less than one least card. The others were
not read one by one. Where they agree the largest difference is 0.03 points, which is the 1/64 grid of Chrome. Taffy was not run on these styles.

## Three cases that differ, gap 12, least card 126 x 96

| Case | Library | CSS |
| --- | --- | --- |
| A. Two rows in 900 x 600, each with a column of a card of height 400 over a card | the rows have 294 each and the card 186 | the rows keep 412 each and the second leaves the plane |
| B. A card of width 100 beside a card of a share in 80 x 600 | 0 and 68 | 0 and 126, which leaves the plane |
| C. Eight cards side by side in 80 x 600 | the gap is 80 / 7 = 11.43 | the gap stays 12 and the last card stands at 84 |

Each is one thing: the room of a cut is less than what its styles ask for, and R5 covers the plane exactly. The answer depends on the room of
that cut, which follows from the cuts above it, so a step before the placement has to size the tree from the root down, and then nothing is
left for flex to decide.

## Decision

1. One function `sizes(tree, plane, gap, least, heads, frames)` gives R5 whole, not a correction of it. The operations of the grid need that
   answer too and without a placement: a split, a close and a drag size a trial tree and refuse it below the least card (`derive` has 15
   callers in `soksak.ts` beside its own). Two ways to size the same tree would be a fourth copy.
2. The styles stay as the second opinion of its cases: Chrome confirms each case in which every cut has room.
3. `lines(cards, gap)` gives the rules and the dividers over the rects.

## A rule of R5 that the code does not follow

"A cut that still cannot hold its corridors and frames narrows the corridor of its axis by halves": `derive` ends its loop when the capped gap
equals the gap, also when a cut reported that it has no room (`soksak.ts:342`, the same loop in `lay.go` and `grid.rs`). Case A ends with the
whole gap of 12. Were the loop to run, case A would lose its gaps although its px sizes are the cause. So the rule is wrong, not only the code:
the corridor is the largest `u` up to the gap at which the gaps, frames and heads of every chain fit the plane, and px sizes never narrow it.
That is one number from the tree and the plane, without passes.

## The copies and who calls them

| Copy | Called by |
| --- | --- |
| `packages/soksak/src/geometry.ts`, `derive`, `lay` and `kidSizes` of `soksak.ts` | `soksak.ts`; over it `dom.ts:334`, `plane.js:2270`, `group-tree.js`, `stored-layout.js`, `verify.js` |
| `lay.go`, `geometry.go` of mygo | `grid.go`, `cuts.go`, `state.go`; over them `group_cards.go:95` and `:126` |
| `geometry.rs` and the sizing half of `grid.rs` of gpuikit | `grid.rs`; over it `cards.rs:702`, `groups.rs:708` |
| `device-grid.js`, `device_grid.go`, `device_grid.rs` | `plane.js:2294`, `:2300`, `:2428`, `:2431`; `cards.go:41`; the caller in gpuikit is not traced |

`grid.go` and `grid.rs` hold the operations beside the sizing (split, close, drag, targets). The two functions replace the sizing; the
operations stay until they move as a whole.
