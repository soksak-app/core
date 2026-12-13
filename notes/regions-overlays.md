# Region specs of the overlays (F2190)

[한국어](regions-overlays.ko.md)

The regions toasts, notice-center, picker, dialogs, layers and debug. Each section names how the hosts differ today, the decision, and
what the engine or a look lacks. The rules stand in the spec text; this file holds only the comparison.

## toasts

Sources: `packages/workbench/notice-view.js:98` (page), `packages/workbench-mygo/src/errors_screen.go:671` (mygo),
`packages/workbench-gpuikit/src/screens.rs:53` (gpuikit), and the generated `toastStack` of each.

| Difference | page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| Actions of a toast | all, `notice-view.js:163` | all, `errors_screen.go:906` | only `카드로 가기`, `screens.rs:111` | all of them |
| What a press of an action runs | the command, then a close by a listener, `notice-view.js:173` | the command, `errors_screen.go:928` | the command, `screens.rs:119` | `core.notices.act {id, action}`, which closes the toast too |
| Item of an action element | none, `notice-view.js:171` | the notice id, the same for two actions, `errors_screen.go:928` | `<id>:<label>`, `screens.rs:116` | `<id>:<n>` |
| Width of the line form | its parts | the whole stack, `errors_screen.go:814` | its parts | its parts, at most the stack |
| Long title in the line form | wraps and is clipped | wraps in a narrowed column | wraps and is clipped | one line with an ellipsis |
| Place of a toast behind in the collapsed deck | in the flow, gap 8 - 10 = -2, so nearly the whole toast shows | the same | the same | the box of the front toast raised by n times 10; the front toast alone takes room |
| Toasts in the collapsed deck | all, `notice-view.js:210` | all | all, `screens.rs:47` | all; the design names no number |
| Gap of the spread deck | 8 + 8 = 16 | 16 | 16 | 8, as the text says |
| Scale of a toast behind | a transform, no place changes | a transform | a smaller layout, `components_errors.rs` `ToastStack::behind` | the one scale 0.96 for every toast behind, about the center of the top edge |
| Toasts when the center opens | those shown stay, `notices.js:105` | they stay, `errors_screen.go:275` | all are hidden, `toasts.rs:191` | they stay |
| Place beside the drawer | under the drawer | under the drawer | not drawn | left of the drawer |
| Color of the info mark | `rail` | `rail` | `rail` | `rail`; the parity text said `focus` |

The seat of the region is the whole window. The numbers of the anchors at the default theme:

| Form | Right edge of the seat | Bottom edge of the seat | Width | Height |
| --- | --- | --- | --- | --- |
| card, deck | offset 12 | offset 24 + 10 = 34 | 330, at most the seat less 24 | at most half of the seat |
| line | centered | offset 24 + 12 = 36 | the same, the line as wide as its parts | the same |
| beside the drawer | offset 380 + 12 = 392 | the same | at most the seat less 404 | the same |

### State

The host gives `form`, `spread`, `drawer`, `shown` (the number of drawn toasts), `rest` (the number of the others), `openNext` (the value
that a press on the count sets), `cards` (the toasts drawn as boxes, the newest last) and `line` (no toast or one). A toast is `id`,
`kind`, `title`, `count`, `text`, `turning`, `actions` (`id`, `action`, `label`; the first only in `line`), `left` (null without a timer),
`time` and `held`. A toast of `cards` also has `behind`, the number of toasts in front of it in the collapsed deck and 0 elsewhere.

### Needed

| Needed | Where | Why |
| --- | --- | --- |
| `toastStack` and `toastBar` in the kinds table | generator, `engineKinds` | the part kinds `stack` and `countdown` are no kind of the engine |
| An anchor of two axes whose offset is a sum of lengths: `right`, `left` and `bottom` as lists of tokens, and the place between left and right (`end`, `center`) | look of `toastStack`, engine | right 12 and bottom 24 + 10; the engine has one edge of one offset |
| `maxWidth` by the room between the left and right offsets | look of `toastStack`, engine | the narrow window |
| `maxHeight` as a share of the seat (`toast-stack-share`) | look of `toastStack`, engine | half of the window, then it scrolls |
| Insets out of the flow: top `behind` times `toast-deck-lift`, bottom the same with the other sign, left and right 0 | params and look of `toastBox`, engine | a toast behind; its `behind` is 0 in the spread deck and in the other forms, which keeps it in the flow |
| Scroll that starts at the end and follows it (`stick` `end`) on a box | look of `toastStack`, hosts | the newest toast stays in view |
| An anchor inside the border and outside the padding, with the width `fill` | look of `toastBar`, engine | the bar lies on the bottom edge of its box |
| `shrink` `width` in the engine, and for a text of `wrap` `ellipsis` | look of `toastHead` and `toastLineTitle` | the title gives way, the action, the count and the close control do not |
| A fixed width is at most the room across its holder | engine | step 3 of the solver says so; a `toastBox` of 330 in a room of 296 stands at 330 today |
| `toastLineTitle`, the title of the line form: `wrap` `ellipsis` | component of `toast.json`, made with the host part | the title of the card form wraps |
| `role` `alert` or `status` with the title as its label | `toastBox`, `toastLine` | the tree has no prop for it |

### Replay on the page

With the current engine each toasts case with a toast stops at `the engine has no kind
toastStack`. The row of each node passes in every case. The boxes of the toasts solved alone in a seat of the stack width give the rects of
the cases (the width of the line apart, which that seat stretches), except where `shrink` and the bound of a fixed width are missing.

## notice-center

Sources: `packages/workbench/notice-view.js:240` (page), `packages/workbench-mygo/src/notice_center_draw.go:41` (mygo) and
`notice_center` and `center_entry` of `packages/workbench-gpuikit/src/screens.rs` (gpuikit).

| Difference | page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| `지우기` of the group `진행 중` | none | none | drawn, though the command refuses the group | none; the text said each group and is changed |
| `모두 지우기` and the progress entries | keeps them, `notices.js:504` | keeps them, `notice_store.go:309` | removes them, `notices.rs:880` | keeps them; the text said every entry and is changed |
| Close control of an entry | while the notice shows | always, `drawNoticeEntry` | while the notice shows | while the notice shows, as the text says |
| Press of an entry | reads, and a listener focuses the card | reads, then focuses | reads, then focuses | one command `core.notices.open {id}` |
| Action of an entry | its command | its command | its command | `core.notices.act`, with the item `<id>:<n>` |
| Row of no action | drawn, 5 points high | drawn | drawn | not drawn |
| Label of the close control | the title with its count | the same | the title | the title |
| Groups | a holder per group | a holder per group | rows in the panel | a holder per group |
| What scrolls | the whole panel, the head too | the same | the same | the list between the filter and the foot |
| Foot of the drawer | after the last entry | the same | the same | at the bottom of the window |
| Highlight of an entry that arrives | none | none | none | `bg` for one second, which the text asks for |
| Width in a narrow window | 380, beyond the left edge | the same | the same | at most the window less 24, the drawer at most the window |

The seat is the whole window. The numbers at the default theme: the top edge of both forms at offset 36 from the top edge of the seat; the
popover at offset 12 from the right edge, 380 wide and at most 460 high; the drawer at offset 0, 380 wide and 36 less than the seat high.

### State

`style`, `filter`, `filters` (`value` and `text` of each choice), `allRead`, `quiet`, `quietNext` and `groups`: `group` and its `entries`. An
entry is `id`, `kind`, `title`, `count`, `text`, `source`, `sourceName`, `progress`, `time`, `read`, `closable`, `marked` (the shown entry, or
one that arrived in the last second), `reveal` and `actions`.

### Needed

| Needed | Where | Why |
| --- | --- | --- |
| Offsets from the top and the right edge by tokens, with the modifier `drawer` | look of `noticePanel`, engine | its `place` takes lengths of the host today; `below` and `room` then leave the params |
| `maxWidth` by the room between two offsets; `maxHeight` as the least of a token and the room below the top offset; `height` as that room | look of `noticePanel`, engine | the popover, the drawer and the narrow window |
| `shrink` `height` with `scroll` `y`, and `grow` in the modifier `drawer` | look of `noticeGroups`; `noticePanel` then scrolls no more | the list scrolls, the rest stays |
| Columns `[length, fr, auto]` | look of `noticeEntry`, which has no kind in the table, engine | the mark, the body and the side column |
| `margin` | `noticeEntryText`, `noticeProgressBar`, `noticeMeta`, `noticeEntryActions`, engine | the rooms of 4 and 5 points between the rows of the body |
| `justify` `between` | `noticeGroupLabel`, `noticeFoot`, engine | the button at the right end |
| `grow` `1` read as `true` | `noticeSpacer`, `engineLook` | the space between the title and the buttons takes no room today |
| A `place` of two offsets inside the border, outside the flow and the columns | `noticeUnreadDot`, engine | the dot at 5 and 15 |
| `shrink` `width` of a text that wraps | `noticeFootText`, engine | a long foot text leaves the button its width |
| Values inside an array of a prop | surface spec | the texts of the filters stand in the state and not in the tree |

### Replay on the page

Five cases stop at `the engine has no kind noticeEntry`. The three cases without an entry are solved: each size and each inner place is that
of the case, and every node lies at the missing offset of the panel. The rects of an entry are computed by hand only.

## picker

Sources: `openLayer` of `packages/workbench/plane.js:1084` and `packages/workbench/picker-layer.js` (page),
`packages/workbench-mygo/src/components_picker.go` (mygo) and `packages/workbench-gpuikit/src/components_picker.rs` (gpuikit).

| Difference | page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| Area that bounds the layer | the plane, 2 points inside | the window, by the popover of mygo | the window, 0 points inside | the window, 2 points inside |
| No room below the anchor | moves up over its button | the popover of mygo decides | stands above the anchor | above the anchor, when the room there is larger |
| Menu at a point near an edge | moves until it fits, by its size | moves by the largest size, so it leaves the point early | flips | moves until it fits, by its size |
| What scrolls | the question and the items | the items | the items | the items |
| Empty question | no row | no row | an empty row, `picker_head` | no row |
| Window lower than the layer | no limit for a layer without groups | the same | the same | the room on the side of the anchor |
| Window narrower than 172 | the least width goes over the edge | the same | the same | the window less 4 |
| Element names of the items of the tab and status menus | own names | own names | own names | own names, the cases of a Switch |

`topLayerCopy` and `topLayerSheet` belong to the layer document of the page hosts, which copies drawn parts of the main page. They are
no part of a tree, and neither is the hand layout of `overlay.html` and `top-layer.html`: the rects of the copied part place the copy.
`tooltipFrame` follows the pointer over any element of any region, so it has no seat of its own and stands in no tree.

### State

`title` (empty for no question), `grouped`, `anchor` (the box in the window), `align` (`start` or `end`) and `rows` in the drawn order. A
row has `kind`: `group` with `key`, `name`, `depth` and `map`, or `item`, `keep`, `layer`, `waiting` or `fold` with `key`, `name`, `index`,
`icon`, `mark`, `depth`, `active` and `highlighted`.

### Needed

| Needed | Where | Why |
| --- | --- | --- |
| An anchor at a box of the state: `anchor`, `align`, the gap `u-3`, above when the room below is too low, `u-1` inside the window | params and `place` of `pickerLayer`, engine | the place of every menu |
| `maxWidth` and `maxHeight`, the second the least of a token, the window less a token and the room of the side; the window wins over `minWidth` | `pickerLayer`, whose `maxHeight` `kinds.json` leaves out, engine | the size rules |
| Component `pickerList`: a column of `scroll` `y` and `shrink` `height` | `menu.json`, engine | the question stays; mygo and gpuikit lay it out by hand |
| A leaf in place of a holder | `pickerGroup`, whose icon and name are parts | the table calls it a holder, so its height would be its padding |

### Replay on the page

The nine cases resolve without a problem and each row has its key. Each of them stops at `the engine has no kind pickerList`.

## dialogs

Sources: `packages/plugin-api/modal-frame.js` (the frame, in the document of the view on every host), `dialog_seat` in
`packages/workbench-gpuikit/src/placement.rs:786` and `dialogSeat` in `packages/workbench-mygo/src/dialog_surface.go:154`.

The seat of a dialog is the same on the three hosts: the content of the window below the title bar. The frame of a modal has one
implementation, so the hosts do not differ on it. What was open:

| Question | Today | Decision |
| --- | --- | --- |
| Frame of a modal of a spec surface, which has no view | no host draws it: I found no use of `modalHead` outside the view kit | the window draws the same frame around the tree |
| Numbers of the frame | only in the look `modalFrame`, `u-8` | 16 points, now in the text |
| Top of the card before the frame is measured | `set-card-top`, 72 | the bottom of the row of the places, which the engine gives in the first frame |
| Low window | the card has no rule | the rest of the height, from 0 |
| Dim of the title bar | none, the seat leaves it out | none; the backdrop covers it, blurs it and takes its pointer |

`modalFrame` and `dialogFrame` are view frames of a document; the tree names `modalFrame` as the holder of the head, the places and the
card. `frameSheet` and `kitSheet` hold style sheets and stand in no tree. The dim belongs to the seat.

### State

`kind` (`dialog` or `modal`), `tab`, `plugin`, `title` (null before the view reports one), `waiting` and `places`, each with `key`, `kind`
(`card` or `side`), `label`, `card` and, for a side, `side`.

### Needed

| Needed | Where | Why |
| --- | --- | --- |
| The components of the family `frames` in the kinds table | `kinds.json`, which holds none of them | `modalHead`, `modalTitle`, `modalWaiting`, `modalPlaces`, `modalPlacesCaption` |
| `modalFrame` as a column of `padding` `u-8`, below `chrome-row-h`, as high as the rest | look of `modalFrame`, engine | the place of the frame |
| Component `modalSeat`: a leaf that takes the rest of the height, from 0 | `frames.json`, engine | the card |
| A seat as a leaf that fills its holder, below `chrome-row-h` | `dialogSeat`, engine | the seat of a dialog |
| `cover`: the holder fills the window | `dialogBackdrop`, engine | the root |
| `grow` `1` with a text that gives up its width first | `modalTitle`, `engineLook` | the buttons stay in the head |

### Replay on the page

The six cases resolve without a problem and each row has its key. One stops at `the engine has no kind dialogSeat`, five at `modalFrame`.

## layers

Sources: `packages/plugin-api/layer-frame.js` (the head, in the document of the view on every host), `spec_layer_frame` in
`packages/workbench-gpuikit/src/components_top.rs:132`, `drawLayerDrop` in `packages/workbench-mygo/src/layers.go:959` and in
`packages/workbench/plane.js:4570`, and `layer_drop_parts` in `packages/workbench-gpuikit/src/shell.rs`.

| Question | Today | Decision |
| --- | --- | --- |
| Head of a layer of a spec surface | gpuikit draws the tree without a head, a line or edges, so the person cannot move or end the layer | the window draws the same head, and the tree starts below it |
| Head of a narrow layer | nothing gives room except the title; the buttons leave the frame of a layer of 200 | the chip gives up its title; below 480 no badge and no button of the home card, below 320 no toggle |
| Edges | 4 points along a side, 6 at a corner, on every host | the same |
| Drop target and chip ghost | the same boxes on the three hosts: the card under the point, and the point | the same |

The frame of a layer is its stored frame in the window, which the person set, so the state holds the box and no edge anchors it.
`layerSlot` keeps parts of the document that the page replaces; the tree names its items themselves. `layerSeat` is the seat of a view,
the whole frame, and stays with the hosts.

### State

`layers` in the order of their raises: `tab`, `plugin`, `title`, `icon`, `activity`, `home`, `homeName`, `frame` and `overlays` (`overlay`,
`label`, `shown`, `next`). `target` is the box of the card under a drag, or null. `ghost` is `x`, `y` and `title`, or null.

### Needed

| Needed | Where | Why |
| --- | --- | --- |
| A box by the lengths `left`, `top`, `width` and `height` of the props | `layerFrame`, `layerDropTarget`, `layerChipGhost`, engine | the frame of a layer, the target and the ghost |
| Component `layerStack`: fills the window and takes no pointer outside its children | `frames.json`, engine | the root |
| Component `layerBody`: a leaf seat that takes the rest of the height; `layerFrame` as a column | `frames.json`, engine | the tree or the view below the head |
| Component `layerToggles`: a row of `gap` `u-3` | `frames.json`, engine | one holder to leave out |
| `maxWidth` by a share of the holder, and a child that gives up its width first | `layerChip` (`layer-chip-max-w`), `layerChipTitle`, engine | the chip and its title |
| A look that leaves a node out below a width of the holder: 480 and 320 | `layerHead`, engine | the narrow head |
| A part of a holder takes room beside its children | `layerChip`, whose grip is a part, engine | the width of the chip |
| A leaf in place of a holder | `layerChipGhost`, whose grip and title are parts | the table calls it a holder |
| `place` by two or three edges, over the border and outside the flow | `layerLine`, `layerEdge`, engine | the line and the edges |
| `alignSelf` `stretch` | `layerMove`, engine | the height of the move area |

### Replay on the page

The seven cases resolve without a problem and each row has its key. Each of them stops at `the engine has no kind layerStack`.

## debug

Sources: `packages/workbench/debug-ui.js` and `debugCard` of `packages/workbench/components-debug.js` (page),
`packages/workbench-mygo/src/debug_screen.go` (mygo), `debug` of `packages/workbench-gpuikit/src/screens.rs:561` and `components_debug.rs`
(gpuikit).

| Difference | page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| 모두 저장 and 타임라인 | in every view, the template of `debugCard` | in every view, `drawDebugPane` | in the list only | in the list only |
| Progress of a save | in every view | in every view | in the list only | in every view |
| Bar of a file, a state file or the timeline | in the part that scrolls, with the look `sticky` | in the part that scrolls, with the look `sticky` | outside the part that scrolls | outside the part that scrolls |
| Time of a file | `2026/12/13 오후 2:05:09` | by the locale, `2026. 12. 13. 오후 2:05:09` | the same as mygo | the form of the page |
| Window lower than about 340 | 74% of the window from 72, so the card passes the bottom edge | the same look | the same look | ends 16 above the bottom edge |
| Window narrower than 672 | 640 wide, by the look | the same look | the same look | the window less 32 |

### State

`view` (`list`, `file`, `state` or `timeline`), `saving`, `progress` (`fraction` and `text`, or null), `files` (`path`, `size` and `time` as
texts, `state`), `file` (`path`, `size`, `truncated`, `text` or `image`, `tail`), `state` (`path`, `with`, `options`, `differences`,
`lines`) and `timeline` (`following`, `older`, `omitted`, `filter`, `rows`). An error of a step is a toast and not a part of this tree.

### Needed

| Needed | Where | Why |
| --- | --- | --- |
| `cover`: the holder fills the window | `debugScrim`, engine | the middle of the window |
| `maxWidth` by the window less `u-8` twice; `maxHeight` as the least of 74% of the window and the room below the card less `u-8` | `debugCard`, whose `maxHeight` `kinds.json` leaves out, engine | the size of the card |
| `debugPane` in the kinds table: a column of `grow` and `shrink` that scrolls no more, without its bottom padding | `debugPane`, engine | the bar stays |
| Component `debugBody`: `scroll` `y`, `grow`, `shrink`, with `dbg-pane-pad-bottom` | `debug.json`, engine | the content that scrolls |
| Component `debugView`: a column of `width` `fill` | `debug.json`, engine | the parts of a view; gpuikit lays them out by hand in `debug_rows` |
| Columns `[fr, auto, auto]` and three of `dbg-act-w` | `debugFileRow`, `debugFileActions`, engine | the cells of a file |
| `wrap` with a `basis`, whose items grow | `debugFilterRow`, engine; `kinds.json` leaves `wrap` out | the filter |
| `margin` | `debugActions`, engine | 10 below the actions |
| `grow` `1` read as `true`, along a row only | `debugTitle`, `debugPath`, `debugLine`, `debugFileSpace`, `engineLook` | the title, the path and the text of a row |
| `width` `fill` of a select in a row, and no `fill` of the filter items | `controlsSelect` in `debugChoiceRow`, engine | the compared state file |
| `debugImage` in the kinds table | `debug.json` | the image of a file |

### Replay on the page

The ten cases resolve without a problem and each row has its key. Each of them stops at `the engine has no kind debugPane`.

## Engine fields

Every need above, in general fields of a layout node that map to taffy. Each length is a sum of tokens, of length props and of a token times
a count prop.

| Field | Maps to | Used by |
| --- | --- | --- |
| `position` `absolute` with `inset` `[top, right, bottom, left]`, each a length or `auto` | `position`, `inset` | `toastStack`, `toastBox`, `toastBar`, `noticePanel`, `noticeUnreadDot`, `modalFrame`, `layerFrame`, `layerLine`, `layerEdge`, `layerDropTarget`, `layerChipGhost`; insets of 0 for `dialogBackdrop`, `debugScrim` and `layerStack` |
| `size`, `min` and `max` on each axis: a length, a share of the holder, or the least of several | `size`, `min_size`, `max_size` | `toastStack`, `noticePanel`, `pickerLayer`, `layerChip`, `debugCard` |
| `grow`, `shrink` and `basis` as numbers | `flex_grow`, `flex_shrink`, `flex_basis` | the titles, `noticeGroups`, `pickerList`, `modalSeat`, `layerBody`, `debugBody`, `debugFilterRow` |
| `margin` on each side, with `auto` | `margin` | `noticeEntryText`, `noticeProgressBar`, `noticeMeta`, `noticeEntryActions`, `debugActions`, the center of `toastStack` |
| `justify` `between`, `alignSelf` | `justify_content`, `align_self` | `noticeGroupLabel`, `noticeFoot`, `layerMove` |
| `columns` of lengths, `fr` and `auto` | `grid_template_columns` | `noticeEntry`, `debugFileRow`, `debugFileActions` |
| `scroll` `y` together with `grow` and `shrink` | `overflow` | `toastStack`, `noticeGroups`, `pickerList`, `debugBody` |
| `display` `none` below a width of the holder, the `below` that looks have today | `display` | the badge, the home button and the toggles of `layerHead` |

The menu is the one part that needs more than these: whether it stands below or above its anchor depends on its solved height. That is a
step after the solver, one function of the anchor, the size and the window that every host shares, and no field of the engine.
