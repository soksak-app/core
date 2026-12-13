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

Plain CSS at the default theme; each number is a token of the spec. A node has `display: flex`, `box-sizing: border-box` and `position: relative`
where the table says nothing else.

| Component | CSS | Why |
| --- | --- | --- |
| `sidebarWindow` | the seat; `flex: 1 1 0; min-width: 0; min-height: 0; flex-direction: column; border: 1` | |
| `sidebarHead` | `align-items: center; gap: 6; height: 28; padding: 0 10; flex-shrink: 0` | |
| `sidebarHeadOrder`, `sidebarHeadLayout`, `sidebarFold` | `flex-shrink: 0` | |
| `sidebarHeadTitle`, `sidebarSectionName` | `flex-shrink: 1; min-width: 0` | the title gives way before the fold control |
| `statusSpacer` | `flex: 1 1 0` | |
| `sidebarFoldHold` | `flex-shrink: 0`; `display: none` while `hovered` is not true | the element stays |
| `sidebarSet` | `flex: 1 1 auto; min-height: 0; flex-direction: column; overflow-y: scroll`; `flex-direction: row` with `horizontalList` | |
| `sidebarSet` in `sidebarCard` | `margin: 0 6 0 0` at `left`, the inner side at the others; `display: none` while `folded` | the band of the grip |
| `sidebarTabStrip` | `flex-wrap: wrap; gap: 4; margin-bottom: 6; flex-shrink: 0` | |
| `sidebarSection` | `fill`: `flex: 1 1 auto`; a height: `flex: 0 1 auto; min-height: 0`; in a `horizontalList`: `flex: 1 1 0; min-width: 0`; `hidden`: `display: none` | the five cases below |
| `sidebarSectionHeader` | `align-items: center; gap: 6; height: 24; padding: 6 8 2; flex-shrink: 0` | |
| `sidebarSectionBody` | `fill`: `flex: 1 1 0; min-height: 32`; a height: `flex: 0 1 {height}; min-height: 0`; in a `horizontalList`: `flex: 1 1 0; min-height: 0` | |
| `sidebarCard` | the seat; `flex-direction: column`; a border of 1 at the inner side | |
| `sidebarGrip` | at `left`: `position: absolute; inset: 0 0 0 auto; width: 6; max-width: 100%`; the others in the same way | 5 points in the folded side |
| `sidebarEdge` | at `left`: `position: absolute; inset: 30% auto 30% 2; width: 22; align-items: center; justify-content: center`; `display: none` while `hovered` is not true | |

Beside the CSS:

- The node `Region` in the resolver. The elements of the set keep the item of the sidebar that holds the node.

The five shared cases of `docs/spec/cases/layout/section-heights.json` follow from the numbers of the sections, computed by hand:

| Case | Bases | Result of the bodies |
| --- | --- | --- |
| 160 and 100 in 400 | 160, 100 | nothing grows: 160, 100 |
| 160 with a caption, then fill, in 400 | 184, 32 | the fill section takes the 184 left: 160, 216 |
| 160 and 100 in 130 | 160, 100 | 130 too much, shared as 160 to 100: 80, 50 |
| 160, then fill with a caption, in 100 | 160, 56 | the fill section stays at its least height of 56: 44, 32 |
| fill with a caption and fill in 300 | 56, 32 | each takes 106 of the 212 left: 138, 138 |

The set is a region of its own, `docs/spec/regions/sidebar-set.json`. `window` and `card` hold it as a `Region` node with the sidebar as its state. The
root of a `Region` stands at the path of the node, so the paths of the cases are the same. The renderers do not know the node yet, so the page
replay of the sidebar fails at it, and `region-styles.mjs` puts the tree in its place.

## 2. status-bar

Both bars of `statusBar` in `docs/spec/components/status.json` are written by the generator for each host, so the order and the texts are
already equal. The region holds the same slots as one tree, with the cases `work` and `home` of `state.screen`. The host chooses the form
of the layer buttons before it draws, by the steps of the overflow, and gives it in the state.

| Difference | Where | Decision |
| --- | --- | --- |
| The top line of the bar at a gap of 0: mygo draws none, the page and gpuikit draw `bw` | `statusbar.go:38`, `app.css:185`, `chrome.rs:303` | the bar always draws it. The stage shares it, as it shares the line of the bar above it; this is the bottom edge of the region work-area |
| The layer and fold buttons are 24 points high in a room of 23, so the border of a fold button ends half a point below the window | `status.json` `statusLayerIcon`, `statusFold` (`button-sm-h`) | they are as high as the room, 23 points |
| A name of the project that is longer than the bar pushes the key hint out of the window on every host | `status.json` `statusText` (`wrap: none`) | the name of the project gives way, and no other item |

Plain CSS at the default theme; each number is a token of the spec. A node has `display: flex`, `box-sizing: border-box` and `position: relative`
where the table says nothing else.

| Component | CSS | Why |
| --- | --- | --- |
| `statusBar` | `align-items: center; gap: 14; height: 24; padding: 0 10; border-top: 1` | |
| `statusText` | `flex-shrink: 0`; with the new flag `cut`: `flex-shrink: 1; min-width: 0` and an ellipsis | the name of the project gives way |
| `statusLayer`, new | `align-items: center; gap: 14; align-self: stretch; flex-shrink: 0` | a layer has its activity icon and its button |
| `statusLayerIcon`, `statusFold` | `align-self: stretch; flex-shrink: 0` | 23 points, the room inside the line |
| `statusButton`, `statusWaiting`, `activityIcon` | `flex-shrink: 0` | |
| `statusSpacer` | `flex: 1 1 0` | |

Beside the CSS:

- A length prop that names a token: `text` of `activityIcon`, which is also a kind that a tree may name.

## 3. space-row

| Difference | Where | Decision |
| --- | --- | --- |
| The greatest width of 220 points: on the page it is the width of the tab, on mygo and gpuikit the width of its name | `app.css:461`, `components_cards.go` `spaceTab`, `components_cards.rs:1272` | the width of the tab, as the 200 points of a card tab are |

The three hosts cut the last tabs and the add button in a short row or column, so a person cannot press them. That is a defect on each host: the tabs
scroll, the active tab is brought into view and the add button always shows (F2197).

Plain CSS at the default theme; each number is a token of the spec. A node has `display: flex`, `box-sizing: border-box` and `position: relative`
where the table says nothing else.

| Component | CSS | Why |
| --- | --- | --- |
| `spaceRow` | `align-items: center; gap: 4; height: 31; padding: 0 8; border-bottom: 1` | the padding above and below is gone, so the scrolled part is 30 high and does not cut the rename field of 26 |
| `barTabs`, new | `flex: 0 1 auto; min-width: 0; align-self: stretch; align-items: center; gap: 4; overflow-x: scroll` | the part that scrolls |
| `barTabs`, `place: column` | `flex: 0 1 auto; min-height: 0; flex-direction: column; gap: 4; overflow-y: scroll` | |
| `spaceTab`, `projectTab` | `align-items: center; gap: 6; height: 22` (`projectTab` 24)`; padding: 0 10; max-width: 220; flex-shrink: 1` | the least width is that of its content: 59 with the close button |
| `barTabName`, new | `flex-shrink: 1; min-width: 24` and an ellipsis; `min-width: 0` in the column | the new token `bar-tab-name-min-w`, declared when the component specs read it; a text that is cut has the least content width 0, every other text its own width |
| `spaceTabClose`, `projectTabClose` | `flex-shrink: 0` | |
| `tabRenameField` | `height: 26; width: 180; flex-shrink: 0`; `width: 100%` with `fill` | |
| `chromeBarAdd` | `height: 22` at `space`, else 24; `flex-shrink: 0` | |

Beside the CSS:

- `reveal` of a tab and of the rename field: the holder that scrolls [brings it into view](../docs/spec/projects.md#scroll-of-the-tabs).
- The events `doublePress` (`core.rename.begin`), the end of an edit by Enter or the loss of the focus (`core.rename.commit`) and `cancel` by Escape (`core.rename.cancel`), beside the commit of each input.

## 4. project-column

The tree holds the three places outside the title bar: `left`, `right` and `bottom`. The tabs of the place `top` stand in the region title-bar.

| Difference | Where | Decision |
| --- | --- | --- |
| The rename field in the column: the room of the column on the page and mygo, 180 points on gpuikit, which the column cuts | `app.css:458`, `chrome.go` `drawProjectTab`, `cards.rs` `project_column` | the room of the column |
| The greatest width of 220 points of a tab of the row, as in the region space-row | `home.css:165`, `components_home.rs:3512` | the width of the tab |

Plain CSS at the default theme; each number is a token of the spec. A node has `display: flex`, `box-sizing: border-box` and `position: relative`
where the table says nothing else.

| Component | CSS | Why |
| --- | --- | --- |
| `projectColumn` | `flex-direction: column; gap: 4; width: 64; padding: 5`; a border of 1 at the inner side | |
| `projectRow` | `align-items: center; gap: 4; height: 35; padding: 0 5; border-top: 1` | as `spaceRow` |
| `projectColumnTab` | `align-items: center; justify-content: center; gap: 6; height: 36; padding: 0 4; flex-shrink: 0` | |
| `projectColumnTabClose` | `position: absolute; inset: 2 2 auto auto` | |

Beside the CSS:

- A color prop that takes a color of the state: `tint` of a project tab.
- An event of a row of `Each` dragged onto another row: `core.project.move {id, delta}`.

## 5. title-bar

| Difference | Where | Decision |
| --- | --- | --- |
| The project tabs stand at 5.5 on the page and gpuikit, at the top of a row of 26 points, and at 6.5 on mygo | `app.css:566`, `components_chrome.rs:2311`, `components_chrome.go` `drawChrome` | 6.5, the middle: the design `.tb` centers its items, as the tools and the chip of the settings tab stand |
| The name of the settings button: 설정 열기 on the page, 설정 on mygo and gpuikit | `index.html:596`, `components_chrome.go` `drawChromeTools`, `chrome.rs` `chrome_bar` | 설정 열기, the spec text |
| The chip of the settings tab on the project home: after the logo on the page and gpuikit, which take the row of the tabs away, and before the tools on mygo | `app.css:104,568`, `components_chrome.rs:2325`, `components_chrome.go` `drawChrome` | before the tools on every screen; the row of the tabs stays without tabs |
| The group of the chip gets a border when the tab comes to the front and grows by 2 points | `app.css:113`, `components_chrome.go` `chromeSettingsChip` | the group always keeps the room of the border, and the open button has no border of its own, as `.tgroup .tchip` of the design |
| The number of the bell has 10 points at each side on every host, the design `.tb-n` has 3 | `menu.json` `chromeBellCount` (`toast-more-pad-x`) | 3 points |

Plain CSS at the default theme; each number is a token of the spec. A node has `display: flex`, `box-sizing: border-box` and `position: relative`
where the table says nothing else.

| Component | CSS | Why |
| --- | --- | --- |
| `chromeBar` | `align-items: center; gap: 12; height: {height}; padding: 0 8 0 calc(12 + {controls}); border-bottom: 1` | |
| `chromeBrand` | `margin-right: 2; flex-shrink: 0` | in place of the part `lead` |
| `projectTabs` | `flex: 1 1 88; min-width: 0; height: 36; align-items: center; gap: 4` | no `stretch`, no block padding, not hidden on the project home |
| `chromeSettingsChip` | `align-items: center; padding-right: 2; border: 1; flex-shrink: 10000` | only the color of the border depends on `active` |
| `chromeSettingsChipOpen` | `height: 24; flex-shrink: 1; min-width: 46`; no border | its icon with the paddings and the gap; the name ends with an ellipsis, and the accessible name stays whole |
| `chromeSettingsChipClose` | `width: 20; height: 20; flex-shrink: 0` | |
| `chromeTools` | `align-items: center; gap: 2; flex-shrink: 0` | no push on the project home |
| `chromeAct`, `chromeSwitch`, `chromeBell` | `width: 24; height: 22; flex-shrink: 0`; `chromeBell`: `margin-left: 2` | |
| `chromeToolSeparator` | `width: 1; height: 16; margin: 0 4; flex-shrink: 0` | |
| `chromeBellCount` | `position: absolute; inset: -3 -3 auto auto; height: 14; min-width: 14; padding: 0 3` | the new token `notice-badge-pad` |

## The width that the title bar needs

The cases of the widths 480 and 560 state every rect of the title bar. Without
the tabs it takes 391 points: the start padding 12, the window buttons 69, the mark with the name 80 and its margin 2, the gap 12, the gap 4
and the add button 25, the gap 12, the tools 167 and the end padding 8. The rest of the window is the room of the part that scrolls the tabs,
89 points at 480. A tab takes 35 points and its name: two paddings of 10, the gap of 6 and the close button of 9. Its name has 24 points at
least, so the smallest tab has 59. Without window buttons the sum is 322. The chip of the settings tab adds 106. The bar with the
chip and the smallest tab takes 556 points, and the smallest window has 560. In a narrower
holder the bar gives way in this order, by flex values alone. The tabs shrink to the smallest tab, at 556 points. The name of the chip shrinks to
nothing, at 532. Then the part of the tabs shrinks, to nothing at 473. 88 is the room of the smallest tab, the gap and the add button; the
great `flex-shrink` of the chip puts its name before that room.

## Hand-written CSS that goes away

No rule outside a generated block names a class of the five regions: the page draws them by generated rules, and the generator changes those
with the specs. What a person wrote for them is the set of variables in `:root` of `app.css` and two assignments in scripts.

| Region | Goes away in the commit that moves the region on the page |
| --- | --- |
| sidebar | `--section-height` (`sidebar-sections.js:184`) with `section-heights.js`; `flex` gives the heights |
| status-bar | nothing |
| space-row, project-column, title-bar | `--bar-tab-font-size` (`app.css:20`) and `--chip-hover` (`app.css:40`), with the last of the three |
| title-bar | `--controls-w` (`app.css:78`, `index.html:518`); `--chrome-row` (`app.css:86`) too, once `dialogSeat` and `notice-view.js:258` do not read it |

`--inset` (`sidebarFold`) and `--text-caption` serve other regions too and go away with the last reader. No rule of the core
reads `--chip`, `--chip-on` and `--chip-sel` (`app.css:39,41,42`), but plugins name them: `--chip` in jipil (`ui/jipil.css:30`), `--chip-on` in
editor (`ui/editor.js:33`), `--chip-sel` in agents (`ui/tree-view.js:59`) and files (`ui/tree.js:81`). A surface module draws in a shadow root of
the page (`surface-modules.js:1175`) and inherits them. The document of a view gets only `themeTokens`, which holds none of the three.

## Rects in Chrome

`node packages/layout/css/region-styles.mjs bars` compares the cases with Chrome; its table `regions/bars.mjs` holds the CSS above until the
component specs state it. Each case was laid out by Chrome 159 with the CSS of the tables above and the leaves at the sizes of the case: 325 of 325 stated rects are the rects
of Chrome, sidebar 89, status-bar 40, space-row 30, project-column 34 and title-bar 132. No rect had to change. Two sizes of the cases did, because
the size of a leaf is its whole box: the button of the settings chip is 70 by 24 and the number of the bell 12 by 14.

The wrong coordinates of the page replay come from declarations that the current engine does not take. In the 13 cases whose kinds it knows it
gives 85 wrong rects, and Chrome gives 84 of them too when these are left out:

- the width and the height of the root of a region
- the side padding of `sidebarHead` and `statusBar`, and the `border-top` of `statusBar`
- `flex-grow` of `statusSpacer`, and each flex number of `sidebarSection` and `sidebarSectionBody`
- `flex-shrink` of every node, and the `margin` of `sidebarTabStrip`
- `display: none`, and the insets, the size and `justify-content` of `sidebarEdge`

The last one is the body of a hidden section, which has a width of 140 in the engine and of 0 in that run; it must have no box.
