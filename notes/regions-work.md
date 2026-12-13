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

The tree is `docs/spec/regions/work-area.json`. The stage belongs to this region and not to the plane: which bar it shares a line with is known
here, so the state holds the place of the project tabs once. `planeStage` takes `place`, `seam` and `inset`, the room between its line and the
plane: the gap less that line, 0 at the seam. The settings tab is a `Seat` until a tree `settings-frame` exists, because a `Region` whose name
has no tree is refused at the mount; then it becomes that `Region`.

## card

| Disagreement | Where | Decision |
| --- | --- | --- |
| The sidebar controls of a card stand in the frame of the tools on the page and in mygo, and before the frame in gpuikit, where each keeps its place in every stage | `plane.js:4167`; `cards.go:370`; `components_cards.rs:372` | the first buttons of the frame. They fold into ⋯ with the tools: a card of the least width, 126, has room for the grab part of a tab and ⋯ alone, so four controls cannot stay |
| `example-model.md` says that a control stays in the header while its side is folded | the same | it stays while the head shows its tools; the text names the fold of the side, not of the head, and gets that sentence with the tree |
| The kept tools beside ⋯: the page keeps the frame of the tool row with a clear border, so the strip is 2 narrower than `fitHead` counts; the natives draw the buttons as items of the head | `app.css:337`; `cards.go:374`; `components_cards.rs:489` | items of the head; `fitHead` counts no border |
| A head without a tab in view: ⋯ follows ≡ on the page and ends the row on the natives | `app.css:328` and `:335`; `cards.go:336`; `components_cards.rs:348` | it ends the row; the strip keeps the rest of the row with no tab |
| A card lower than its head and status line: the page and mygo give both the same part, gpuikit keeps the head whole and lays the status line over it | `app.css:251`, `cards.go:169`; `components_cards.rs:2960` | the same part up to the height of each, as the rows of CSS grid do. Superseded by the tree: each gives way in proportion to its height, because the status line stands between the sides and flex shares room among siblings alone |
| The corner marks of the focus: around the surface on the page, around the surface and the sidebars of the card on the natives, where mygo writes the thickness 1 in the code | `chrome-metrics.js:35`; `shell_statuses.go:439`; `cards.rs:669` | around the surface (`settings.md`: outside the body); the thickness is `focus-mark-t` |

`sides` of the natives and the grid of the page agree: left and right run from the head to the bottom, the status line lies between them.

Rects by hand, card 400 x 300 with a gap (line 1 on each side), tools add, two splits, the pair, fullscreen and close, one tab of 92 x 25,
status line 22:

| Part | Rect |
| --- | --- |
| head, with its line | 1, 1, 398, 28 |
| dot | 11, 11.5, 6, 6 |
| ≡ | 25, 4.5, 20, 20 |
| strip | 53, 1, 174, 27 |
| tab | 53, 2, 92, 25 |
| tool row: 3 x 20, pair 2 x 20 + 1 + 2 + 2, 2 x 20, 5 gaps of 1, padding 2, border 2 | 235, 0.5, 154, 28 |
| surface | 1, 29, 398, 248 |
| status line | 1, 277, 398, 22 |
| with a left side of 200 and a folded right side of 6: left, surface, status line, right | 1, 29, 200, 270; 201, 29, 192, 248; 201, 277, 192, 22; 393, 29, 6, 270 |
| the same card 42 high: head, surface, status line | replaced: 27.5 high gives head 1, 1, 398, 14.5 and status line 1, 15.5, 398, 11 |

The tool row is 28 high in a head of 27, so the head cuts half a point above and below. The frame stands whole when the head is 29.

The tree is `docs/spec/regions/card.json`.

- Each tool is its own node and not a row of an `Each`: the key of an element follows the repeat, and the key of `core.card.add` is the card.
- A folded tool, a hidden tab and the folded toggles are `hidden`: they take no place and stay elements, as on each host today. The host gives
  the leader button and fullscreen once, in `tools` or in `kept`.
- `cardMiddle`, `cardColumn`, `cardSideColumn` and `cardSideRow` are new components, the boxes that the grid of the page and the numbers of the
  natives stood for. `cardTabName` is the text of a tab, which `cardTab` draws inside itself today.
- The box of a surface is the body without a padding; the padding in the look of `cardBody` belongs to content that the page draws in it.
- The notice of the status line is a `Seat` until its region has a tree.

## group

The three hosts agree in the rects: the header is the top `head-h` of the card, the frame is drawn over it, and the header pads
`card-head-pad` and the line of the frame, which is none at the seam. The fold is `fitHead` with the name as its one tab. Two rows of the
table of card hold here too: the kept tools and ⋯.

Rects by hand, group card 400 x 300 with a gap, tools two splits, pair, fullscreen and close: header 0, 0, 400, 28; tool row 133 wide at 256;
name 11, 237 wide; with the icon of an activity (icon 13, gap 5.5, half the text size) the name starts at 29.5 without its start padding and is 218.5 wide.

The tree is `docs/spec/regions/group.json`. The cards inside a group card are parts of the plane. The name, the rename field and the choices of
the owner stand before the tools.

## plane

The cards, the group cards, the rules and the dividers come from `soksak-placement` (`notes/card-grid.md`, branch feat/card-grid-F2190). The
parts around them:

| Disagreement | Where | Decision |
| --- | --- | --- |
| The page pads the stage so that the plane starts and ends on device pixels; the natives place it at the inset | `app.css` `planeGutter`, `device-grid.js`; `components_cards.go:420`, `components_cards.rs:1998` | the inset alone. The engine gives points and each host rounds the edges that it paints, as for every other region; a padding of one region moves its cards against the rects of the engine |
| The stage at the seam lies on the line above it and on the line of a left column | `app.css:243`, `components_cards.go:765` | on the line of each neighbour, as decided in work-area |

Rects by hand, stage 1200 x 669: gap 12, the plane is 12, 12, 1176, 645, with the line of the stage in the inset; at the seam it is
1, 1, 1198, 667.

The tree is `docs/spec/regions/plane.json`, in paint order: rules, group cards, cards and window sidebars, rail, dividers, drop preview.

- Each part stands in a `planeSeat`, the one component that takes a rect of the card grid, and fills it. So a rule, a card and a sidebar need no
  placement props of their own, and `planeRailBox` has no use when the hosts draw the tree.
- `planeFocusMark` goes around the surface of a card, and `planeDropLabel` is the label of the drop target of a layer (`plane.js:4573`), so
  neither is in the tree: the first moves to the region card, the second to layers.
- A card and a group card are the regions card and group. A window sidebar is the region sidebar in the state of its card.
- The drag of a divider (`core.boundary.move`, `core.boundary.center`) stays in `planeDivider`: a spec has no event of a drag.

## document

One box over the window, the background in the same box behind every part. The three hosts agree; a window of 1200 x 700 gives both
0, 0, 1200, 700. `viewTheme` and `surfaceModuleHost` place nothing: the first carries the tokens, the second is the body that the host draws in
the seat of a surface, `{"kind": "Seat"}`.

The tree is `docs/spec/regions/document.json`: the background, the title bar, the home or the work area, and the status bar, each a region in its
own part of the state. The top layers (toasts, menus, dialogs, the notice center) stand over the window and are no part of this flow.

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
| `Region` and `Seat` nodes, `slot` on a child | work-area | the column, the space row, the plane and the settings tab are regions |
| `flex-shrink: 0` | `chromeBar`, `statusBar` in the document | the bars keep their height over a low window |
| `margin` below zero | `planeStage` | the stage shares the line of each bar at the seam |
| a kind | `cardFrame`, `cardHead`, `cardTab`, `cardTabName`, `cardBody`, `cardTabStrip`, `groupCard`, `groupName`, the parts of the plane but `planeDropLabel`, the parts of the document | `SPEC_DRAWN_FAMILIES` of `generate-components.mjs` leaves them out |
| `margin` | `workEmptyLine`, `workPlaceholderLine` (below, token `size`), `homeBrand` (below, `home-brand-below`) | the room under the line |
| `justify-content: center` | `workEmptyState`, `workPlaceholder`, `workEmptyAction` | the middle of the body |
| `flex-wrap: wrap-reverse` of a column | `workEmptyState` | the button stays in a low body |
| `width: 100%` with `max-width`, `align-items: center` of the holder | `homePanel` (`home-w`) | the launcher stands in the middle |
| `flex: 1 1 0` with `min-width: 0` on `homeRowMain` | `homeRow` | the middle column takes the rest |
| `align-self: flex-start` | `homeRowName` | the press area is the name |
| `flex-grow: 1` | `homeRowQuestion` | the buttons stand at the end |
| `flex-shrink: 1` with `min-width: 0` | `homeEntryValue`, `homeRowName` | a long text leaves its siblings their room |
| `flex-basis` with `flex-shrink: 1` and `min-height: 0` | `cardHead` (`head-h`), `cardMiddle` and `cardStatus` (`foot-h`) | a low card shares its height between its head and its status line |
| `margin-right` below zero | `activityIcon` in `groupHead` | its gap is half the text size, less than the gap of the head |
| the innermost press only | `homeRow` with its buttons | a press of the pin also opens the project today (`spec-surface.js:881`) |
| the role `option` with its selected state | `homeRow` | the rows of a listbox |
