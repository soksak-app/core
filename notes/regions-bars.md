# The regions of the bars (F2190)

[한국어](regions-bars.ko.md)

The regions sidebar, status-bar, space-row, project-column and title-bar, by the recipe of
[workbench regions](workbench-regions-plan.md). Each section lists where the page, mygo and gpuikit compose the region differently today,
the decision, and what the engine needs. File lines are those of cb596f3f6c.

## 1. sidebar

The region has three forms, each with its own seat: `window` (a window sidebar, its seat is its card), `card` (a side of a content card,
its seat is the place of the side) and `edge` (the buttons of the hidden sides, their seat is the stage). `state.sidebars` holds the
sidebar of the seat, or one entry for each edge; the row key of the `Each` gives the elements their item.

| Difference | Where | Decision |
| --- | --- | --- |
| A fill section with a caption: the page shares the whole room equally, so in a set of 300 the bodies are 126 and 150; mygo and gpuikit share the room after the captions, 138 and 138 | `scripts/generate-components.mjs:11760` (`flex:1 1 0`), `sidebar_screen.go:129`, `components_sidebar.rs:1963` | the shared case `section-heights.json` says 138 and 138. The page test runs `section-heights.js`, which draws nothing, so it did not find this |
| `plugins.md` said both that a section never shrinks and that a section of a height gives way | `docs/spec/plugins.md:216`, `:218` | it gives way; the first sentence is corrected |
| The name of the frame `core.card`: none on the page, the side id on mygo and gpuikit | `components-card.js:38`, `shell_sidebars.go:44`, `cards.rs` `window_sidebar` | `<side name> 창 사이드바`, as the head has it |
| The head of a plugin override: gpuikit shows the title and the layout word of the general link, the others those of the shown set | `window_sidebars.rs:165` | the shown set, as `external-sidebars.md` says |
| The edges of the hidden sides: gpuikit draws none | `sidebar-edges.js`, `components_work.go:53`, no caller of `SidebarEdge` in gpuikit | all hosts draw them |
| The margin below the tabs: mygo wraps the strip in `sidebarTabsBox`, gpuikit in a column of its own, the page in nothing | `sidebar_screen.go:388`, `components_sidebar.rs:2207`, `sidebar-sections.js:262` | the strip stands in the set and has its margin itself; `sidebarTabsBox` is removed when the hosts draw the region |
| The item of the tab of a missing section: the section id on the page, `<sidebar>/<section>` on mygo and gpuikit | `sidebar-sections.js:279`, `sidebar_screen.go:396`, `components_sidebar.rs:2204` | `<sidebar>/<section>`, as each other tab |
| The hidden sections of a tabs set: hidden elements on the page, absent elements of no item on gpuikit | `sidebar-sections.js:198`, `components_sidebar.rs:236` | the section stays in the tree with `hidden`, so it has its item and its seat is hidden |
| The grip of a folded side is 6 points thick in a room of 5, so it starts at -1 | `app.css:415`, `shell_sidebars.go:196` | it takes the room inside the line, 5 points: the box must not extend beyond its clipped parent |
| `sidebarStatus` and `sidebarLineHold` have no caller: no sidebar has a status line | `docs/spec/example-model.md`, `external-sidebars.md` | not in the tree; they are removed with the host composition |

What the engine needs, with the case that is red without it:

| Need | Component | Why |
| --- | --- | --- |
| The one root node of a region takes the seat | `sidebarWindow` (its `place` has width and height) | it has the height of its content today, so the set has none |
| `padX` as a padding of the left and right side | `sidebarHead` (`card-head-pad`), and `sidebarStatus`, `statusBar` | the generator drops it |
| `grow: 1` of a space | `statusSpacer` | only `grow: true` is read |
| A text of `wrap: ellipsis` gives way: shrink 1, least width 0 | `sidebarHeadTitle`, `sidebarSectionName` | the title pushes the fold control out of the head |
| A node of no place: the prop `hidden` of a look `hidden`; a row of `reveal` while its prop `hovered` is not true; a holder look `hidden`. No rect for it and the nodes under it, and no gap | `sidebarSection`, `sidebarFoldHold`, `sidebarEdge`, `sidebarSet` in a folded `sidebarCard` | the element stays in the tree |
| A holder look: the look of `holders` by the prop of the holder | `sidebarSet` in `sidebarCard` (`side`, `folded`) | the margin of the grip band |
| `margin` by side | `sidebarTabStrip` (`sidebar-tabs-mb`), `sidebarSet` (`divider`) | the generator drops it |
| Numbers of a flex item in place of `sectionHeight`. In a column set a section of `fill` has grow 1, shrink 1, basis content, least height its content, and its body grow 1, shrink 1, basis 0, least height `section-min-h`. A section of a height has grow 0, shrink 1, basis content, least height 0, and its body grow 0, shrink 1, basis `{height}`, least height 0. A caption has shrink 0. In a set of `horizontalList` a section has grow 1, shrink 1, basis 0, least width 0 and the height of the set, and its body grow 1, basis 0 | `sidebarSection` (props `fill`, `hidden`), `sidebarSectionBody` (prop `height`) | see the five shared cases below |
| A box out of the flow with an inset on each side. At the side `left`: top 0, right 0, bottom 0, width `divider`, greatest width 100%; the other sides in the same way, counted from inside the line of the holder | `sidebarGrip` | a band of 6 points, and 5 in the folded side of 6 with its line |
| The same box with an inset of points or of a share of the holder: at the side `left`, left `sidebar-edge-inset`, top and bottom `sidebar-edge-offset` (30%), width `sidebar-edge-w`; and `justify: center` | `sidebarEdge` | the edges stand on the four sides of the stage |
| The border `width: card` as a length of its own | `sidebarWindow` | it is 0 while the seam of the theme is a line, where `bw` stays 1 |

The five shared cases of `docs/spec/cases/layout/section-heights.json` follow from the numbers of the sections, computed by hand:

| Case | Bases | Result of the bodies |
| --- | --- | --- |
| 160 and 100 in 400 | 160, 100 | nothing grows: 160, 100 |
| 160 with a caption, then fill, in 400 | 184, 32 | the fill section takes the 184 left: 160, 216 |
| 160 and 100 in 130 | 160, 100 | 130 too much, shared as 160 to 100: 80, 50 |
| 160, then fill with a caption, in 100 | 160, 56 | the fill section stays at its least height of 56: 44, 32 |
| fill with a caption and fill in 300 | 56, 32 | each takes 106 of the 212 left: 138, 138 |

The set stands twice in the tree, under `window` and under `card`, and the two copies are equal. No outer node can hold the difference:
`sidebarWindow` has a border on each side and a radius, `sidebarCard` one line by its side, and a `Switch` replaces a whole node. The copies become
one when a tree can refer to a shared part by its name.

## 2. status-bar

Both bars of `statusBar` in `docs/spec/components/status.json` are written by the generator for each host, so the order and the texts are
already equal. The region holds the same slots as one tree, with the cases `work` and `home` of `state.screen`. The host chooses the form
of the layer buttons before it draws, by the steps of the overflow, and gives it in the state.

| Difference | Where | Decision |
| --- | --- | --- |
| The top line of the bar at a gap of 0: mygo draws none, the page and gpuikit draw `bw` | `statusbar.go:38`, `app.css:185`, `chrome.rs:303` | the bar always draws it. The stage shares it, as it shares the line of the bar above it; this is the bottom edge of the region work-area |
| The layer and fold buttons are 24 points high in a room of 23, so the border of a fold button ends half a point below the window | `status.json` `statusLayerIcon`, `statusFold` (`button-sm-h`) | they are as high as the room, 23 points |
| A name of the project that is longer than the bar pushes the key hint out of the window on every host | `status.json` `statusText` (`wrap: none`) | the name of the project gives way, and no other item |

What the engine needs:

| Need | Component | Why |
| --- | --- | --- |
| `borderTop` as the border of the top side | `statusBar`, `sidebarStatus` | the generator reads only `border` and `sides`, so each item stands half a point too high |
| `padX`, `grow: 1`, as for the sidebar | `statusBar`, `statusSpacer` | |
| A flag `cut` whose look is `wrap: ellipsis` | `statusText` | the name of the project gives way |
| `fillHeight` in place of the height `button-sm-h` | `statusLayerIcon`, `statusFold` | the room inside the line |
| A new part `statusLayer`: a row of `gap: statusbar-gap`, `align: center`, `fixed`, `fillHeight` | status family | an `Each` draws one node for each element, and a layer has its activity icon and its button |
| `activityIcon` as a spec kind, and a length prop that names a token (`text: statusbar-text`) | `activityIcon` | a named icon has no drawer in the kinds table |

## 3. space-row

| Difference | Where | Decision |
| --- | --- | --- |
| The greatest width of 220 points: on the page it is the width of the tab, on mygo and gpuikit the width of its name | `app.css:461`, `components_cards.go` `spaceTab`, `components_cards.rs:1272` | the width of the tab, as the 200 points of a card tab are |

The three hosts agree that a short row cuts its last tabs and the add button. The spec text now says so. A person then has no press that
shows such a tab, so a row that scrolls to the tab in front is a change of behavior of its own and is not part of this region.

What the engine needs:

| Need | Component | Why |
| --- | --- | --- |
| A tab as a plain row: `height`, `padX`, `gap`, the greatest width of 220 with the padding, shrink 0. Its name is a child of its own, the new part `barTabName` (the font and size of a bar tab, `wrap: ellipsis`: shrink 1, least width 0), between the activity icon and the close control | `spaceTab`, `projectTab`, `projectColumnTab`, `barTabName` | no rule of its own for a tab; the prop `label` is its accessible name and its tooltip |
| The close control as a leaf with `padX` and shrink 0 | `spaceTabClose`, `projectTabClose` | |
| The rename field as a leaf with `height` and `width`, and by the flag `fill` the width of its holder | `tabRenameField` | |
| Events of a node: `doublePress`, the end of an edit (Enter and the loss of the focus run `core.rename.commit`) and `cancel` (Escape), beside the commit of each input | `spaceTab`, `projectTab`, `projectColumnTab`, `tabRenameField` | `core.rename.begin`, `core.rename.commit` and `core.rename.cancel` have no slot in a tree; `commit` holds one command |

## 4. project-column

The tree holds the three places outside the title bar: `left`, `right` and `bottom`. The tabs of the place `top` stand in the region title-bar.

| Difference | Where | Decision |
| --- | --- | --- |
| The rename field in the column: the room of the column on the page and mygo, 180 points on gpuikit, which the column cuts | `app.css:458`, `chrome.go` `drawProjectTab`, `cards.rs` `project_column` | the room of the column |
| The greatest width of 220 points of a tab of the row, as in the region space-row | `home.css:165`, `components_home.rs:3512` | the width of the tab |

What the engine needs, beside the needs of the region space-row:

| Need | Component | Why |
| --- | --- | --- |
| The width of the holder and `justify: center` | `projectColumnTab` | the icon and the name stand in the middle together |
| A box out of the flow with the insets top and right `project-tab-x-inset` | `projectColumnTabClose` | |
| A color prop that takes a color of the state, not only a token | `projectTab`, `projectColumnTab` (`tint`) | the color of a project is its own |
| An event slot for a drag of a row of `Each` onto another row | `projectTab`, `projectColumnTab` | the order of the projects, `core.project.move {id, delta}` |

## 5. title-bar

| Difference | Where | Decision |
| --- | --- | --- |
| The project tabs stand at 5.5 on the page and gpuikit, at the top of a row of 26 points, and at 6.5 on mygo | `app.css:566`, `components_chrome.rs:2311`, `components_chrome.go` `drawChrome` | 6.5, the middle: the design `.tb` centers its items, as the tools and the chip of the settings tab stand |
| The name of the settings button: 설정 열기 on the page, 설정 on mygo and gpuikit | `index.html:596`, `components_chrome.go` `drawChromeTools`, `chrome.rs` `chrome_bar` | 설정 열기, the spec text |
| The chip of the settings tab on the project home: after the logo on the page and gpuikit, which take the row of the tabs away, and before the tools on mygo | `app.css:104,568`, `components_chrome.rs:2325`, `components_chrome.go` `drawChrome` | before the tools on every screen; the row of the tabs stays without tabs |
| The group of the chip gets a border when the tab comes to the front and grows by 2 points | `app.css:113`, `components_chrome.go` `chromeSettingsChip` | the group always keeps the room of the border, and the open button has no border of its own, as `.tgroup .tchip` of the design |
| The number of the bell has 10 points at each side on every host, the design `.tb-n` has 3 | `menu.json` `chromeBellCount` (`toast-more-pad-x`) | 3 points |

What the engine needs, beside the needs of the region space-row:

| Need | Component | Why |
| --- | --- | --- |
| `titleBar`: the length prop `controls` added to the start padding | `chromeBar` | |
| The margin `u-1` after the logo in the look of `chromeBrand`, in place of the part `lead` | `chromeBrand`, `chromeBar` | a holder of a tree has one list of children |
| `align: center`, `alignSelf: center`, `shrink: width` with the clip; without `alignItems: stretch`, `paddingBlock` and `hidden` on the project home | `projectTabs` | |
| `fixed` as no shrink | `chromeTools`, `chromeSettingsChip` | |
| `icon.width`, `icon.height` and `icon.square` as the size of a button, and its icon in the middle | `chromeAct`, `chromeSwitch`, `chromeBell`, `chromeSettingsChipClose` | these kinds have no size in the engine |
| The kind `rule`: `length` high, `bw` wide, `inset` at each side | `chromeToolSeparator` | |
| The margin `start`, and the child `badge` out of the flow at `offset` from the top right corner | `chromeBell` | the bell is a leaf today |
| A padding of 3 points as a new token `notice-badge-pad` | `chromeBellCount` | |
| `border` in both states, its color only while `active`; no `edge` | `chromeSettingsChip`, `chromeSettingsChipOpen` | |
| `height: {text, space}` | `chromeSettingsChipOpen` | 24 points from the line of the base text |
| Without the push of the project home | `chromeTools` | the row of the tabs takes the room |
