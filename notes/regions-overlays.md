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

Plain CSS at the default theme; each number is a token of the spec.

| Component | CSS | Why |
| --- | --- | --- |
| `toastStack` | `position: absolute; inset: auto 12 34 12; max-width: 330; margin-left: auto; max-height: 50%; flex-direction: column; gap: 8; align-items: flex-end; overflow-y: scroll` | the right edge, the narrow window and half of the window |
| `toastStack`, `line` | `inset: auto 12 36 12; margin-right: auto; align-items: center` | one line at the center |
| `toastStack`, `drawer` | `inset: auto 392 34 12` | left of the drawer |
| `toastBox` | `align-self: stretch; flex-shrink: 0` | as wide as the stack |
| `toastBox`, `behind` above 0 | `position: absolute; inset: calc(-10 * behind) 0 calc(10 * behind) 0` | the box of the front toast, moved up |
| `toastBody` | `flex: 1 1 0; min-width: 0` | the close control at the end |
| `toastHead`, `toastTitle`, `toastLineTitle` | `flex-shrink: 1; min-width: 0` | the title gives way |
| `toastLine` | `max-width: 100%; flex-shrink: 0` | the longest line ends at the width of the stack |
| `toastMark`, `toastAction`, `toastMore`, `toastClose`, `toastLineClose` | `flex-shrink: 0` | the controls keep their width |
| `toastBar` | `position: absolute; inset: auto 0 0 0; height: 2` | the bottom edge inside the border |

Beside the CSS:

- Scroll that starts at the end and follows it (`stick` `end`): `toastStack`, hosts.
- `toastLineTitle`, the title of the line form with `wrap` `ellipsis`, a component of `toast.json`.
- The role `alert` or `status` with the title as its label: `toastBox`, `toastLine`.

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

The seat is the whole window. The numbers at the default theme: the bell of a window of 1280
is 24 by 22 at 1248, 7.5, so the popover is at 888, 35.5. Its right end is 12 from the edge, not the 8 of the bell, because `inside` holds it;
its top is 35.5 where the fixed place had 36, and the bell decides. With window buttons of 138 at the right end the popover follows the bell to
754. The drawer is at offset 38 from the top and 0 from the right, 380 wide. The title bar row is `max(38, 36 × frame factor)` high; an earlier
state of these cases had 36 for the drawer and the dialogs, which was wrong.

### State

`style`, `anchor` (the box of the bell in the window), `filter`, `filters` (`value` and `text` of each choice), `allRead`, `quiet`, `quietNext` and `groups`: `group` and its `entries`. An
entry is `id`, `kind`, `title`, `count`, `text`, `source`, `sourceName`, `progress`, `time`, `read`, `closable`, `marked` (the shown entry, or
one that arrived in the last second), `reveal` and `actions`.

### Needed

Plain CSS at the default theme; each number is a token of the spec.

| Component | CSS | Why |
| --- | --- | --- |
| `noticePanel`, first layout | `width: 380; max-height: 460` | the size of the popover, in a seat without an end |
| `noticePanel`, second layout | `position: absolute; left: x; top: y; width: w; height: h` | the box of the placement at the bell, with `inside` 12 |
| `noticePanel`, `drawer` | `position: absolute; inset: 38 0 0 auto; width: 380; max-width: 100%` | as high as the window below the title bar row |
| `noticeHead`, `noticeFilters`, `noticeFoot` | `flex-shrink: 0` | they stay while the list scrolls |
| `noticeGroups` | `flex: 1 1 auto; min-height: 0; overflow-y: scroll` | the list scrolls |
| `noticeEntry` | `gap: 8; align-items: flex-start` | the mark, the body and the side column |
| `noticeEntryBody` | `flex: 1 1 0; min-width: 0` | the body takes the rest |
| `noticeSide` | `flex-shrink: 0; align-items: flex-end; gap: 8` | the side column keeps its width |
| `noticeEntryMark` | `flex-shrink: 0; margin-right: 6` | the mark of 12 points takes a column of 18 |
| `noticeEntryText`, `noticeMeta` | `margin-top: 4` | the rows of the body |
| `noticeProgressBar`, `noticeEntryActions` | `margin-top: 5` | the rows of the body |
| `noticeGroupLabel`, `noticeFoot` | `justify-content: space-between` | the button at the right end |
| `noticeFootText` | `flex-shrink: 1; min-width: 0` | a long text leaves the button its width |
| `noticeSpacer` | `flex: 1 1 0` | the space after the title |
| `noticeUnreadDot` | `position: absolute; inset: 15 auto auto 5` | the dot of an unread entry |

Beside the CSS:

- Values inside an array of a prop: until the tree can state them, the texts of the filters stand in the state.

### Replay on the page

The nine cases resolve without a problem and each row has its key. Five stop at `the engine has no kind noticeEntry`. The four
without an entry are drawn at other rects, and the cause is known: Chrome with the table above less these properties gives the rects of the
engine for each of the 19 nodes in each of the four cases, so nothing else differs.

| Component | Property that the kinds table lacks | What the engine gives |
| --- | --- | --- |
| `noticePanel` | `position`, `left`, `top`; in the drawer `inset` and `max-width` | 380 wide and as high as its content at 0, 0 |
| `noticeSpacer` | `flex-grow` | 0 wide, so the buttons follow the title. Its look says `grow: 1`, and the generator reads only `grow: true` |
| `noticeGroups` | `flex-grow` | in the drawer the list is as high as its content |
| `noticeFoot` | `justify-content` | the button follows the text; its look says `justify: between`, which the generator does not write |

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

Plain CSS at the default theme; each number is a token of the spec.

| Component | CSS | Why |
| --- | --- | --- |
| `pickerLayer`, first layout | `width: max-content; min-width: 168; max-width: 264; max-height: 238` | the size of the layer, in a seat without an end |
| `pickerLayer`, first layout, `grouped` | `max-width: 304; max-height: 480` | the size with groups |
| `pickerLayer`, second layout | `position: absolute; left: x; top: y; width: w; height: h` | the box of the placement below |
| `pickerList`, new | `flex: 0 1 auto; min-height: 0; flex-direction: column; overflow-y: scroll` | the question stays; mygo and gpuikit lay it out by hand |
| `pickerHead`, `pickerItem`, `pickerGroup` | `flex-shrink: 0; min-width: 0` | a row keeps its height and cuts its name; `pickerGroup` is a leaf |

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
| Low window | the card has no rule | the head and the places keep their height, the card gives way and its content scrolls |
| Dim of the title bar | none, the seat leaves it out | none; the backdrop covers it, blurs it and takes its pointer |

`modalFrame` and `dialogFrame` are view frames of a document; the tree names `modalBox` as the holder of the head, the places and the
card. `frameSheet` and `kitSheet` hold style sheets and stand in no tree. The dim belongs to the seat.

### State

`kind` (`dialog` or `modal`), `tab`, `plugin`, `title` (null before the view reports one), `waiting` and `places`, each with `key`, `kind`
(`card` or `side`), `label`, `card` and, for a side, `side`.

### Needed

Plain CSS at the default theme; each number is a token of the spec.

| Component | CSS | Why |
| --- | --- | --- |
| `dialogBackdrop` | `position: absolute; inset: 0` | the window |
| `dialogSeat` | `position: absolute; inset: 38 0 0 0` | a leaf below the title bar row |
| `modalBox`, new | `position: absolute; inset: 38 0 0 0; flex-direction: column; padding: 16` | the frame |
| `modalHead` | `flex-shrink: 0` | it keeps its height |
| `modalPlaces` | `flex-wrap: wrap; flex-shrink: 0` | it keeps its height |
| `modalTitle` | `flex: 1 1 0; min-width: 0` | the buttons stay in the head |
| `modalSeat`, new | `flex: 1 1 0; min-height: 0` | the card, a leaf of the height that is left |

### Replay on the page

The five cases resolve without a problem and each row has its key. One stops at `the engine has no kind dialogSeat`, four at `modalBox`.

No part of the spec names a least size of a window, and no host sets one, so no case stands at that size.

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

`layers` in the order of their raises: `tab`, `plugin`, `title`, `icon`, `activity`, `badge`, `home`, `homeName`, `frame` and `overlays`
(`overlay`, `label`, `shown`, `next`). `badge` is the activity; it and `home` are null below a frame width of 480, and `overlays` is empty
below 320. `target` is the box of the card under a drag, or null. `ghost` is `x`, `y` and `title`, or null.

### Needed

Plain CSS at the default theme; each number is a token of the spec.

| Component | CSS | Why |
| --- | --- | --- |
| `layerStack`, new | `position: absolute; inset: 0` | the window; it takes no pointer outside its children |
| `layerBox`, new | `position: absolute; left: x; top: y; width: w; height: h; flex-direction: column` | the stored frame, from the props |
| `layerDropTarget` | `position: absolute; left: x; top: y; width: w; height: h; border: 2` | the card under the drag, from the props |
| `layerChipGhost` | `position: absolute; left: x; top: y` | a leaf at the point |
| `layerChip` | `flex: 0 1000 auto; min-width: 62; max-width: 50%` | the chip gives way before the toggles; its grip is a child of it with `flex-shrink: 0` |
| `layerChipTitle` | `flex-shrink: 1; min-width: 0` | the title gives way first |
| `layerMove` | `flex: 1 1 0; align-self: stretch` | the move area |
| `layerToggles`, new | `gap: 6; flex: 0 1 auto; min-width: 0; overflow-x: scroll`, each child `flex-shrink: 0` | more toggles than the room holds scroll |
| `layerBody`, new | `flex: 1 1 0; min-height: 0` | the tree or the view, a leaf |
| `layerLine` | `position: absolute; inset: 0` | the line |
| `layerEdge`, a side, such as `n` | `position: absolute; inset: 0 6 auto 6; height: 4` | the edges |
| `layerEdge`, a corner, such as `ne` | `position: absolute; inset: 0 0 auto auto; width: 6; height: 6` | the corners |

### Replay on the page

The eleven cases resolve without a problem and each row has its key. Each of them stops at `the engine has no kind layerStack`.

## debug

Sources: `packages/workbench/debug-ui.js` and `debugCard` of `packages/workbench/components-debug.js` (page),
`packages/workbench-mygo/src/debug_screen.go` (mygo), `debug` of `packages/workbench-gpuikit/src/screens.rs:561` and `components_debug.rs`
(gpuikit).

| Difference | page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| 모두 저장 and 타임라인 | in every view, the template of `debugCard` | in every view, `drawDebugPane` | in the list only | in the list only |
| Progress of a save | in every view | in every view | in the list only | in every view |
| Bar of a file, a state file or the timeline | in the part that scrolls, with the look `sticky` | in the part that scrolls, with the look `sticky` | outside the part that scrolls | outside the part that scrolls |
| Time of a file | `2026/12/13 오후 2:05:09` | by the locale, `2026. 12. 13. 오후 2:05:09` | the same as mygo | the `instant` text of the application, `2026. 12. 13. 14:05` |
| Window lower than about 340 | 74% of the window from 72, so the card passes the bottom edge | the same look | the same look | ends 16 above the bottom edge |
| Window narrower than 672 | 640 wide, by the look | the same look | the same look | the window less 32 |

### State

`view` (`list`, `file`, `state` or `timeline`), `saving`, `progress` (`fraction` and `text`, or null), `files` (`path`, `size` and `time` as
texts, `state`), `file` (`path`, `size`, `truncated`, `text` or `image`, `tail`), `state` (`path`, `with`, `options`, `differences`,
`lines`) and `timeline` (`following`, `older`, `omitted`, `filter`, `rows`). An error of a step is a toast and not a part of this tree.

### Needed

Plain CSS at the default theme; each number is a token of the spec.

| Component | CSS | Why |
| --- | --- | --- |
| `debugScrim` | `position: absolute; inset: 0; flex-direction: column; align-items: center; padding: 0 16` | the middle of the window |
| `debugCard` | `width: 640; max-width: 100%; max-height: 74%; margin: 72 0 16; flex: 0 1 auto; min-height: 0` | the share counts the window, as the scrim has no padding above and below |
| `debugPane` | `flex: 0 1 auto; min-height: 0; flex-direction: column; padding: 14 18 0` | the bar stays |
| `debugBody`, new | `flex: 0 1 auto; min-height: 0; overflow-y: scroll; padding-bottom: 18` | the content that scrolls |
| `debugView`, new | `flex-direction: column; flex-shrink: 0` | the parts of a view; gpuikit lays them out by hand in `debug_rows` |
| `debugFileRow` | `gap: 12; align-items: center` | the cells of a file; the path takes the rest |
| `debugFileActions` | `gap: 8; flex-shrink: 0`, each child `flex-shrink: 0; width: 56` | the actions of a file |
| `debugFilterRow` | `flex-wrap: wrap` | the filter |
| `debugFilterRow`, each child | `flex: 1 1 152; min-width: 0` | the items of the filter |
| `debugTitle`, `debugPath`, `debugLine`, `debugFileSpace`, `debugProgressBar`, in a row | `flex: 1 1 0; min-width: 0` | the text of a row |
| `controlsSelect`, in `debugChoiceRow` | `flex: 1 1 0; min-width: 0` | the compared state file |
| `controlsTextInput` | `width: 100%; min-width: 0` | the field takes the rest of the bar |
| `debugActions` | `margin-bottom: 10` | the room below the actions |

Beside the CSS:

- `debugImage` in the table of kinds.

### Replay on the page

The ten cases resolve without a problem and each row has its key. Each of them stops at `the engine has no kind debugPane`.

## Rects in Chrome

Each case was laid out by Chrome 159 with the CSS of the tables above, the leaves at the sizes of the case: 402 of 402 stated rects are the
rects of Chrome, toasts 68, notice-center 78, picker 40, dialogs 34, layers 92 and debug 90. A case measures only leaves that its tree draws. One rect by hand was wrong and is corrected:
the thirteenth place button of a modal still fits the first line. Three forms were chosen by what Chrome did:

- A box with both insets and `max-height: 460` is 460 high with a content of 120, because the insets stretch it. So the popover has no insets:
  the placement gives its box.
- A wrapping row with a clipped height does not give the order of the layer head. At a frame of 200 the toggles are cut and never leave,
  because the first item of a row does not wrap; with a chip of 121.5 the move area is gone below 412; a wrapped button keeps the keyboard focus
  with `overflow: hidden` and with `overflow: clip`. So the state leaves the controls out.
- A grid is not needed: the three grids of these regions, an entry, a file and its actions, are one row each, and with flex Chrome gives the
  same 402 rects.
- The share 74% of `debugCard` counts the content box of its holder, so `debugScrim` has no padding above and below.

## The CSS in the component specs

`docs/spec/components` holds the tables above as the field `css` of each component and modifier, and Chrome gives the same 402 rects from
those files: `node packages/layout/css/region-styles.mjs overlays`. The six shared controls of the settings and the card hold their CSS too.

- The measure of a leaf is its whole box: the host draws the padding and the border of a leaf inside it, so the run leaves them out.
- `modifiers` replace properties while a prop holds; `items` is the style of each child of a holder.
- `placed` holds in the second layout of the picker and the notice popover, with the box of the placement.
- The height of the title bar row is a length of the state, `below`, since a host computes it. `layer-chip-min-w` (62) is declared.
- `layerFrame` and `modalFrame` are frames of the document of a view, so the boxes that the window draws are `layerBox` and `modalBox`.
- Seven components keep `place` beside `css`, each with `placeFor`. The kit fixes `layerHead`, `layerLine` and `layerEdge` in the document of a
  view (`view-document`). Hand code of the hosts places `layerDropTarget`, `layerChipGhost`, `noticePanel` and `noticeUnreadDot` (`host`).
- The look of each component stands beside its `css` until the engine reads the CSS, so the hosts draw as before.
- The grip of `layerChip` is a part inside the component and stands in no tree; the run gave it 11.5 by 11.

## Placement of a menu

The placement is a pure function outside the engine ([place of a menu](../docs/spec/example-model.md#place-of-a-menu)). Floating UI, MIT,
does the same work, so it was run first:

| Run | Result |
| --- | --- |
| `@floating-ui/core` 1.8.0, its tests at its tag | 27 of 27 pass |
| `offset` 6, `flip` without the cross axis and the alignment, `shift` 2, `size` 2, on the nine picker cases | 9 of 9 equal to the stated rects |
| The same on 100000 random anchors, sizes and windows | 100000 equal to the function |
| The Rust port `floating-ui-core` at 0.6.0, the port of 1.7.3: its tests with `floating-ui-utils` | all pass; 9 of 9 picker cases and 2000 of 2000 random boxes equal to the function |
| Time of one call in Node 26 | 0.1 microseconds for the function, 9 to 30 for Floating UI, 3.5 for the Rust port |
| taffy 0.15.1 with the forms of the popover, content 120 and 900, windows 1280 by 800 and 300 by 300 | the rects of Chrome, the stretch by both insets too |

Decision: learn from it. The function has eight lines and needs no element, no platform object and no promise, and the JavaScript package
answers with a promise, which a synchronous layout step cannot wait for. The Rust port answers at once and gives the same boxes, but it serves
one of the three languages, and the page and mygo would keep the function beside it. No Go version was looked for or run. Floating UI stays the
reference: a change of the function is compared with it again.

## Old paths of a notice press

[The commands of a notice press](../docs/spec/exposure.md#commands-of-a-notice-press) replace these, and the host part removes them:

| Host | Place | What it does today |
| --- | --- | --- |
| page | `packages/workbench/notice-view.js:173` | a listener closes the toast after the command of the action |
| page | `packages/workbench/notice-view.js:363` to `369` | the entry runs `core.notices.read`, and a listener focuses the card |
| page, mygo | the actions of an entry and of the card status line | run the command of the action, and close nothing |
| mygo | `packages/workbench-mygo/src/notice_center_draw.go:170` | the entry runs two commands |
| gpuikit | `packages/workbench-gpuikit/src/screens.rs:524` to `533` | the entry runs two commands |
| gpuikit | `packages/workbench-gpuikit/src/screens.rs:111` to `119` | a toast draws `카드로 가기` alone, without the actions of the notice and without `자세히` |

## Margins of the collapsed deck to delete

The spec gives the deck one token with one meaning: `toast-deck-lift` is 10 points, and the look of the deck subtracts it. Today the declaration
says -10px, and each host uses it as a margin. These lines go when the host draws the stack from the tree, and the value of the declaration
(`packages/workbench/workbench.json:1516` and its copies) changes in the same commit, because 10px as a margin would push the deck apart:

| Host | Place |
| --- | --- |
| generator | `scripts/generate-components.mjs:10108` (page), `:10158` (mygo), `:10239` (gpuikit) |
| mygo | `packages/workbench-mygo/src/errors_screen.go:836`, the field `toastDeckLift` of `shell.go:211` and `:533`, and `tests/notice_path_test.go:279` |
| gpuikit | `packages/workbench-gpuikit/src/components_errors.rs:382` and `:461` |
| tests | `packages/workbench/test/error-display.test.mjs:88`, `scripts/test/generate-toast-stack.test.mjs:99` |

## Rules of the spec that changed

These are changes of the text and not readings of it:

| Rule | Before | Now | Reason |
| --- | --- | --- | --- |
| `지우기` of a group | each group | each group but `진행 중` | a progress entry ends with its work, and its command refuses it |
| `core.notices.clear-all` | every entry | every entry but the progress entries | the same |
| Head of a layer and frame of a modal of a spec surface | no workbench draws them | the window draws them | such a surface has no view, so the person could not move or end it |
| Head of a narrow layer | no rule | the two limits of the width | the buttons left the frame of a layer of 200 |
