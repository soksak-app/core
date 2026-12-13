# Regions of the work group (F2190)

[한국어](regions-work.ko.md)

The regions home, work-empty, card, group, plane, work-area and document, read at cb596f3f6c. Each row is a disagreement of the hosts or of
a host with the spec, and the decision. The trees stand in `docs/spec/regions` and the cases in `docs/spec/cases/regions`.

## work-empty

| Disagreement | Where | Decision |
| --- | --- | --- |
| A body too low for the line and the button: the page and mygo wrap the line out and keep the button; gpuikit gives the column its content height, so nothing wraps and both are cut | `components-card.js:208`, `components_work.go:104`, `components_work.rs:430` | the spec: the button alone. `workEmptyState` and `workPlaceholder` take `grow`, so the column has the height of the body on each host |
| The row of the button is a box of inline styles on each host | `components-card.js:213`, `components_work.go:105`, `components_work.rs:447` | the component `workEmptyAction` |
| The item of the button: the card on mygo and gpuikit, none on the page | `components_work.go:112`, `cards.rs:2042`, `components-card.js:214` | the card, because two cards can be empty at once; the region takes a list `bodies` of one row, whose key is the item |
| The reason `host` is known only to the page | `plane.js:608` | it stays in the tree; mygo and gpuikit have a native host and never send it |

The heights of the spec are written out: 19 + 13 + 10 + 30 = 72 points.

## home

| Disagreement | Where | Decision |
| --- | --- | --- |
| gpuikit shows the title 최근 without a pinned project | `home_page.rs:82`; `home.js:262`, `home_page.go:79` | the spec: only with a pinned row |
| gpuikit never shows the last-opened day | `home_page.rs:248` | the spec: the day stands under the space count |
| mygo counts days by 24 hours and the page by calendar days, so a project opened 6 days and 23 hours ago reads 6일 전 on one and a date on the other | `home_page.go:88`; `day-label.js:3` | calendar days of the local time; 2 to 6 days read <n>일 전 |
| The buttons of the path row and the address row are 28 points high on each host; the spec says small for one and the design small for the other | `home.js:268`, `components_home.go:160`, `home_page.rs:123` | both small, 24 points |
| The items of the two answers: none on the page, `<id>` and `<id>:yes` on mygo, `<id>:no` and `<id>:yes` on gpuikit | `home.js:198`, `components_home.go:246`, `home_page.rs:220` | `<id>:no` and `<id>:yes` |
| A list without a row is a box of two border lines on each host | `home.js:95`, `home_page.go:33`, `home_page.rs:159` | not drawn; the tree takes `entries` and draws the list while it is not empty |
| A row has the role option on the page, written by hand, and group on the natives | `home.js:193` | option, because its holder is a listbox; the component needs the role |
| The label git 저장소 가져오기 has a capital in the spec | `projects.md` | the label of the hosts and the design |

The spec was silent on a path longer than its row: it takes the rest of the row and breaks there, and the button keeps its width.

## work-area

| Disagreement | Where | Decision |
| --- | --- | --- |
| The settings tab in front: the page keeps the column of the project tabs and takes the row away, mygo and gpuikit take both away | `components-shell.js:104`, `bar-tabs.js:150`; `shell.go:1583`; `shell.rs:12636` | both stay, as the tabs of `top` do; the tab takes the room of the space row and the stage |
| The row of the project tabs stands inside the work screen on the page and under the columns on the natives | `components-shell.js:104`; `components_work.go:31`, `components_work.rs:73` | inside, under the space row and the stage; a window has one place of the tabs, so no column stands beside the row |
| The line between the stage and a right column, a bottom row or the status bar at the seam: two lines on each host | `app.css:243`, `cards.go:25` | one line; the spec asked for one line on each side and named two of the four |

The tree is `workArea` with the column of `left`, the `workScreen` and the column of `right`; the work screen holds the settings tab, or the
space row and the stage, and then the row of `bottom`. Rects by hand, area 1200 x 700, column 64, space row 31, row 35 (the numbers of the
regions project-column and space-row), `bw` 1:

| State | Space row | Stage with a gap | Stage at the seam |
| --- | --- | --- | --- |
| `top` | 0, 0, 1200, 31 | 0, 31, 1200, 669 | 0, 30, 1200, 671 |
| `left` | 64, 0, 1136, 31 | 64, 31, 1136, 669 | 63, 30, 1137, 671 |
| `right` | 0, 0, 1136, 31 | 0, 31, 1136, 669 | 0, 30, 1137, 671 |
| `bottom` | 0, 0, 1200, 31 | 0, 31, 1200, 634 | 0, 30, 1200, 636 |

The tree is not written yet. Each of its leaves is another region (project-column, space-row, plane, settings-frame), and a surface spec has
no node that gives a seat to a region; `planeStage` is no kind either.

## Can one tree express the card grid?

Compared on random slicing trees of depth 3 (300 per line, less those of one card; a one-off script, no tool of the repository) between the grid library (`packages/soksak`) and a flex tree in which a cut is a
row or a column of gap `u`, a kid of a fraction a `fill` of that weight and a group card a column padded `[head-h + gap, u, u, u]`.

| Trees | 1600 x 1000, gap 12 | 900 x 600, gap 12 |
| --- | --- | --- |
| cards of a share | 2.8e-13 points | 2.3e-13 |
| with group cards | 4.6e-13 | 2.3e-13 |
| with px sizes, where the plane holds them | 2.6e-13 | 1.7e-13 |
| with px sizes, all | off in 30, by up to 402 points | off in 92 |

- **The seats: yes.** One tree gives the rect of each card and each group card, with the gap, the frames and the heads. The flex base of a
  group card is its own padding, so equal fractions draw equal sizes inside the frames without a new key. The engine gives the same within
  1.8e-4 points (it counts in f32).
Superseded: the engine takes CSS only, so none of the three additions goes into it. Shares times 100 replace the first and a least size
the second while the plane has room; the sizes and the lines become two functions outside the engine (`notes/card-grid.md`, branch
feat/card-grid-F2190). The additions as first written:

- **Not without three additions of the engine**, which are rules of R5 and not of flex:
  1. The weights of the fills of a holder need a sum of at least 1. A sum that rounding leaves just below 1 moves the cards: a row of
     three (shares 0.498, 0.256, 0.246) loses its 2 points of gap at gap 1, and the largest shift measured at gap 12 is 42 points. The engine divides by the sum, as step 6 of
     its spec says.
  2. A fill kid is at least the costs inside it (its gaps, heads, frames and px sizes), and its siblings share the rest.
  3. Px sizes that leave the fraction kids less than one minimum (126 wide, 96 high) scale by one factor; a level of px sizes alone is scaled
     to its room both ways; a fixed card scales last. The corridor of an axis is capped at the extent over its lines and then halves until
     each cut holds it. This is a pass over the whole tree before the placement.
- **The rules, the dividers and the marks: no, not as nodes of the cuts.** A line belongs to the plane and not to one cut. The even 2 x 2
  grid of 800 x 500 cards at gap 12 has one divider `x:1:0` at `{800, 0, 12, 1012}`, which drags both seams; its two rows would hold two, at
  `{800, 0, 12, 500}` and `{800, 512, 12, 500}`. The pixels of the rules agree: `{805.5, 0, 1, 1012}` is the middle `(12 - 1) / 2 = 5.5` of
  the gap, and two rules that run half a gap past their cards meet at 506. The virtual rule crosses the cards of other cuts. So the lines are
  a second function of the engine over the solved rects of the cards: `lines(cards, gap) -> rules, dividers`, the one copy of
  `geometry.ts`, `geometry.go` and `geometry.rs`.
- **The innermost mark of a seam line.** At gap 0 the gap `u` is `bw` and the frames take nothing. A mark is the box of its card or group
  card grown by `bw` on each side: for the card `{801, 0, 800, 500}` it is `{800, -1, 802, 502}`, whose left side is the rule
  `{800, 0, 1, 1001}`. Marks that end on one line have the same side there, so the innermost is the one painted last: the rules, then the
  marks from the outermost group card in, then the ring of the focused card. The tree states this by its order; it needs an anchor that
  covers its holder with an outset.

So the plane is one tree of seats, with the lines drawn over it from the answer of the engine. Its spec waits for the form of these additions.

## Needed of the engine and the generator

| Key | Component | Why |
| --- | --- | --- |
| a node that gives a seat to another region | work-area | the column, the space row, the plane and the settings tab are regions |
| `margin` below zero, by a holder rule | `planeStage` | the stage shares the line of each bar at the seam |
| a kind | `cardFrame`, `cardHead`, `cardTab`, `cardBody`, `cardTabStrip`, `groupCard`, `groupName`, the parts of the plane but `planeDropLabel`, the parts of the document | `SPEC_DRAWN_FAMILIES` of `generate-components.mjs` leaves them out |
| `margin` | `workEmptyLine`, `workPlaceholderLine` (below, token `size`), `homeBrand` (below, `home-brand-below`) | the room under the line |
| `justify: center` | `workEmptyState`, `workPlaceholder`, `workEmptyAction` | the middle of the body |
| `reverse` with `wrap` of a column | `workEmptyState` | the button stays in a low body |
| `maxWidth` of a fill, placed by `cross` of the holder | `homePanel` (`home-w`) | the launcher stands in the middle |
| `columns` (`mark`, `fr`, `auto`, `auto`), or the `fr` column as a grow of `homeRowMain` | `homeRow` | the middle column takes the rest |
| `alignSelf: start` | `homeRowName` | the press area is the name |
| `grow: 1` of a text | `homeRowQuestion` | the buttons stand at the end |
| `shrink` of a text that is cut or wraps | `homeEntryValue`, `homeRowName` | a long text leaves its siblings their room |
| the innermost press only | `homeRow` with its buttons | a press of the pin also opens the project today (`spec-surface.js:881`) |
| the role `option` with its selected state | `homeRow` | the rows of a listbox |
