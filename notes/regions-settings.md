# The regions of the settings (F2190)

[한국어](regions-settings.ko.md)

The trees and the cases of the group `settings` of [the region plan](workbench-regions-plan.md). Lines are those of 5b204e8ef5.

## settings-rows

The region is two trees. `settings-row.json` is one line of a box, and `settings-rows.json` the sections of a page, whose box holds a
`settings-row` for each line. A sub row holds the same tree again, and a search result will show one line by itself, so a line is a tree of
its own. The state of a line is what the host reads from its model: `shape`, `form`, the values and the scope marks. Every text stands in
the tree.

| Part | Page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| a row of no label | `components-form.js:315` draws an empty name | `components_settings.go` `drawRowLabel` draws none | `components_settings.rs` `label_parts` draws none | none: an empty text is no element |
| the browse button of a folder | `settings-pages.js:34` md, 28 | `settings_pages.go:56` md, 28 | `settings_tab_view.rs` sm, 24 | sm: `controlsFolder` names the small button |
| the line of a secret | `settings-components.js:410` a class without a rule, so the parts stack | the parts in the wrapping control column | `secret_control` one line, `u-4` | one line, `settingsAccountKey`, the same object as the key of an account |
| the warning of a choice | `settings-declared.js:220` an item of the wrapping column, beside the control when it fits | a column under the controls, at the end | draws none: no file of `src` reads `warnIf` | a line of its own under the control, from the start of the column |
| the rule between two lines | a border inside the second line | a row of its own | `controlsBox` | inside the second line |
| the buttons up and down | label `왼쪽 위로`, item the key of the order for all | label `위로`, item `order:<key>:<index>:up` | label `왼쪽 위로`, item `<key>:<index>:up` | label `위로` (the spec text), item `<key>:<side>:up` |
| the icon of the reset under an order | `settings-sides.js:73` `reset` | `settings_sides.go:124` and `:133` no icon | `settings_tab_view.rs` `settings-reset` | `settings-reset`, the icon of every reset of the tab |
| the place of the reset of the workspace order | the line under the box | `settings_sides.go:124` a fifth row of the list | the line under the box | the line under the box (the spec text) |
| a reset in the row of an overridden side | none | `settings_sides.go:88` one for each side | none | none: the order rows of the spec list none, and the line under the box resets the keys together |
| the switch of a side of a project | disabled when the scope cannot store it | `settings_sides.go` sets no disabled state there | never disabled | disabled, as every control |

The acceptance text of the spec said that the first row has no ↑; the text of the order rows says that it is disabled. The second holds.

### Needed from the surface spec

The trees are written in the decided grammar: `name` and `state` of a `Region` stand in its `props`, `slot` is a member of the child, each
`Each` has a `key`, and the only place of a component is `children`, whatever the name of its param. The renderers do not read it yet.

1. `slot`: a child names the slot of its holder (`label`, `control`, `marks`, `moves`, `badge`). A `Switch` and an `Each` hand it to the
   nodes that they draw.
2. `Region` `{name, state}`: a region tree inside another, with `/` on `state`. It is resolved when it is drawn, since a sub row holds its own
   tree.
3. `command` of an event slot as a value: a Button, a Chip, a Search, a Status and a Folder run the command of their declaration.
4. `commit.on` takes `input` (already in the plan): the Search runs at each change.
5. `select` of `controlsSliderRange`: the value at the release.

### Needed from the engine

| Key | Component | Why |
| --- | --- | --- |
| the parts of a kind with their looks, at `<path>/<key>` | settingsRow, settingsRowWide, settingsSideRow, settingsOrderRow, settingsStatusRow | the label and the control column |
| `breakpoints` by the width of the box, with `items`, `direction` and `minHeight` | settingsRow, settingsRowWide, settingsRowPad | a narrow box |
| `maxWidth`, a length or a share of the holder | settingsRow label, controlsSectionDescription, settingsSectionNote | 45 percent, 600 points |
| `justify` `end` | settingsRow control | controls at the end |
| `padStart`, `padEnd` of a modifier | settingsRow `sub`, settingsRowWide `sub`, settingsRowPad `sub`, controlsChip `removable` | 36 and 3 points |
| `between`, and `borderTop` with `skipFirst` | controlsBox, settingsSideList, settingsStatusList, settingsOrderRow | the rule line takes 1 point of the line |
| `margin` | settingsSection, controlsKeyLine, controlsHelpLine | 22, 8 and 4 points |
| `gapY` | controlsKeyLine | 6 points between lines |
| a `fill` child of a wrapping row takes a line of its own | settingsRow control | the marks under a Select |
| `width` `fill` | controlsSelect | the table has none, so it takes its content |
| `grow` | controlsSliderRange | the track takes the room beside its box |
| a text leaf shrinks to the room that is left | controlsHelpText | a long message wraps after its icon |

### Needed from the component specs

- `controlsStepButton` takes a title: the page writes `줄이기` and `늘리기` by hand on the element.
- `controlsStepButton` has no look key for its height; it stretches in its box.

## settings-frame

One tree, `settings-frame.json`: the menu, the head, the pane and the foot. The pane holds the region settings-rows with the state of the page,
then the line of a search without a match and the card of the catalog. The seat is the work area.

| Part | Page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| the head of a search | `settings-search.js:35` the first part of the pane, so it scrolls and is padded twice | above the pane | above the pane | above the pane |
| the group name of a search result | `settings-search.js:43` a line of the box of its own, without padding, with a rule line under it | `components_settings.go:17` over the row, outside its padding | `components_settings.rs:303` as mygo | the first line of the label area, in line with the label |
| a plugin setting in a search | `settings-search.js:50` a section for each setting | `settings_search.go:280` as the page | a group for each plugin | a section for each plugin (the spec text) |
| the plugins counted in the head of a search | the installed | the installed | `settings_tab_view.rs:1695` the installed and the catalog | the installed |
| the badges of the menu | a tone, a title, a count | a tone, a title, a count | `settings_tab_view.rs:657` gives a page no badge and no count; `components_settings.rs:641` draws every badge neutral | as the menu table of the spec |
| the item of a page in the menu | `nav:<page>` | `nav:<page>` | `<page>` | `nav:<page>` |
| the title block of the head | a class without a rule | a column that does not shrink | a column that does not shrink | `settingsHeadText`, new: a column that shrinks, so a description wraps |
| the head of a page without settings | an empty side, and the folder in the project scope | an empty side | an empty side | no side and no folder |

`settingsSurface`, `settingsFold`, `settingsFoldTitle` and `settingsFoldBox` stand in no tree: the settings tab has no folding section, and
`settingsSurface` is the document of a plugin view. They belong to the form kit of plugins, not to a region. `settingsToolSearch` and
`settingsToolFill` stand in the toolbar of Installed, in settings-plugins.

### Needed for settings-frame

| Need | Component | Why |
| --- | --- | --- |
| a spec kind, its scroll a local value of the renderer | settingsBody | it has no kind, since its `position` is a param of the kind `scroll` |
| a scroll key, whose change starts the scroll at the top | settingsBody | another page, scope, plugin, set or search |
| the place of the children `end`, at the end of the item | settingsMenuItem | a button has one slot and no look in the table |
| `justify` `between` | settingsPageHead, settingsFoot, settingsBrowseBox | the side and the toast at the end |
| shrink of a holder in a row | settingsHeadText, settingsHeadScope, toastUndo | a wrapped text, a cut toast |
| `grow` | toastUndoText | the undo button at the end |
| `after` | settingsBackLink | 4 points under the link |
| the size of a dot | settingsMenuDot | 6 points |
| the name of a segment | controlsSegmented | the box is `core.settings-tab.segmented` and a segment `core.settings-tab.scope` |
| a `label` param | settingsMenu | the page names the menu `설정 메뉴` by hand |
| Escape empties a field and commits | controlsSearchField | the page does it by hand |

## settings-look

One tree, `settings-look.json`, with the parts `themes`, `preview` and `sets`. `settings-row` holds it: `themes` in the control of a wide
row, `preview` and `sets` as a line of its own. A section of `box` `bare` draws its lines without a box.

| Part | Page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| the last line of the set editor | `settings-components.js:946` the line on saving in the label column, 72 wide, the button in the value column | as the page | as the page | the line in the value column, as the design draws it, and the button under it |
| the select of the sections when none is left | absent | not compared | disabled | disabled (the spec text) |
| the font of a sample span | `--ui-font` | `ui-font` | `ui-font` | the font of the font setting; the look of `settingsPreviewSpan` said none, so the generator gave the UI font |
| the text of the sample body | texts and spans with line breaks | a row for each line | a row for each line | `settingsPreviewLine`, new, for each line |
| the name of a sample card | a bare text | a bare text | a bare text | `settingsPreviewName`, new |
| the line of a list without a set | `settings-sets.js:95` | none | none | on every host |
| the item of a section chip | the section, the same in the card and in the editor | `chip:<set>:<index>` | `chip:<set>:<index>`, the same in both | `chip:` in the card and `edit:` in the editor |
| the item of `완료` in the editor | none | `done:<set>`, the same in the card | `done:<set>` | `editor:<set>`, the key of the line; in the card the set |

A set without a name shows `(이름 없음)`. The text stands in the state, because the accessible name of the card is the same text.

The replay agrees with every rect of the cases but those that need the first four lines below. The shared line of two cards at the gap 0 has no
case: the lengths of a case file are the same for all its cases.

### Needed for settings-look

| Need | Component | Why |
| --- | --- | --- |
| `columns` with a least width | settingsThemeGrid | the engine lays the swatches on one line |
| the place of the children of a button | settingsThemeSwatch | the preview over the name |
| `padX` | settingsPreviewHead | 10 points at each side |
| `padEnd` of the modifier `removable` | controlsChip | 3 points in place of 8 |
| `edge` as a border of 1 point | settingsThemeSwatch | the preview stands 1 + 4 points inside |
| `place` with an anchor at the edge of the box, over its padding | settingsThemeRail, settingsThemeDot | the bar at the start, the dot in the corner |
| the seam: no gutter, and the second card one line back | settingsPreview, settingsPreviewCard | the gap 0 |
| a `label` param and the role `radiogroup` | settingsThemeGrid | the page names the group `테마` by hand |

## settings-plugins

One tree, `settings-plugins.json`, with the parts `installed`, `browse`, `before` and `after`, the card of a plugin page before and after
its installation, and `sections`. `settings-row` holds it as the line `plugins` of a section of `box` `bare`; `sections` is a line of a box.
Lines are those of 51d635f253.

| Part | Page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| the badges of a row | all seven | all seven | `settings_tab_view.rs:1850` draws no `개발 빌드`, `필요한 플러그인 없음` and `불러오지 못함` | all seven (the spec text) |
| the button of a missing dependency | `settings-plugins.js:191` the id | `settings_plugin_pages.go:212` the id | the id | the name (the spec text) |
| its key with two missing plugins | the same key twice | the same key twice | the same key twice | the key names the required plugin |
| the core row | a plugin row; a notice is a line of the box without padding | `settings_plugin_pages.go:375` a caption over a wrapping line, the notices between the badge and the buttons, a running update a row of its own | a plugin row, the notices under it without padding | a plugin row; the operation and the notices in its head |
| the buttons of the core row | ghost md and secondary sm | md and md | ghost md and secondary sm | sm and sm |
| the place of the tool row | over the card | under the update rows | over the card | over the card (the spec text) |
| the action of a held operation | in the row of the plugin | `settings_plugin_pages.go:456` a row of its own over the list | in the row | in the row (the spec text) |
| the line of no match | without padding | a setting row | without padding | the padding of a setting row |
| the card of the rows of Browse | none | none | none | a card, as the design draws it |
| the name of the switch that hides the installed | the accessible name alone | the same | the same | visible text after the switch, as the design draws it: `settingsBrowseHide` and `settingsBrowseHideText`, new |
| the description in Browse | wraps | wraps | wraps | one line (the spec text): `settingsPluginAbout`, new |
| the meta line in Browse | `settings-plugins.js:477` a caption that wraps | a caption that wraps | `settingsPluginMeta` | `settingsPluginMeta` |
| the categories in that line | while `전체` is chosen | `settings_plugin_pages.go:730` always | while `전체` is chosen | while `전체` is chosen (the spec text) |
| the button `설치` in Browse | md | sm | md | sm (the spec text) |
| the button of the next rows | sm | md | sm | md, as the design draws it |
| the value of an info row | under the label | under the label | a caption in the control column | the control column, at `set-text-sm` in fg2, as the row `필요` |
| the contributions | lines of the box without padding | a box of their own | `settings_tab_view.rs:141` as the page | the first lines of the box, padded |
| the button `<name> 설치` of the row `필요` | md | sm, secondary | md | primary sm (the spec text) |
| the label of the update button | `1.1.0 로 업데이트` | `1.1.0로 업데이트` | `1.1.0로 업데이트` | without the space (the spec text) |
| the controls of the row `사용` | the control column | the control column | a line of 260 points inside it | the control column |
| a narrow list | the actions keep 260 points, so a lead of 300 points keeps none | the same | the same | the actions stand under the lead below `bp-row-narrow` |

The text of Browse named two meta lines for a row; the longer one, which every host draws, holds. `settingsPluginPage`, new, is the column of
the parts of a page: the generic `Column` has a gap of its own.

### Needed for settings-plugins

The replay stops at `slot`. The parts of the trees that use no slot were compared by hand with the engine; each difference is one of these.

| Need | Component | Why |
| --- | --- | --- |
| the part `lead` at `<path>/lead` with its `gap` and `shrink` | settingsPluginRow, settingsPluginPreviewRow | 10 and 12 points, beside 16 between the columns |
| `between` `rule` | settingsPluginList | the rule line takes 1 point of the row |
| `breakpoints` with `direction`, `align` and `gap` | settingsPluginRow, settingsPluginPreviewRow | the narrow list |
| `grow` of a `space`, which measures nothing | settingsToolFill | the free room before `모두 업데이트` |
| `push` `end` | settingsBrowseCount | the count at the end of its line |
| `basis` in a wrapping row | settingsBrowseSearch | the search takes a line of its own below 358 points |
| a line of a wrapping row stretches to `minHeight` | settingsPluginLab | the name stands in the middle of 22 points |
| the press of a row | settingsPluginRow | the spec text opens the plugin page by a click on a row of Browse |

## setup

One tree, `setup.json`: the summary over the list of the parts. `settings-row` holds it as the control `setup` of the wide row `연동 상태`.
Lines are those of aa622ab3b7.

| Part | Page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| a part | `settings-declared.js:170` a setting row: the name at the left, the badge over the file in the control column | `components_settings.go:2636` the same | `components_setup.rs:180` the same | a row of a Status, `settingsStatusRow`, which was made from this list of the design (`.integ-row`); a Status of `core.setup` on the page draws it so already |
| the place of the summary | under the parts | under the parts | over the parts | over the parts, as the design draws it |
| the order of the buttons | `다시 확인`, `모두 설치` | `모두 설치`, `다시 확인` | `다시 확인`, `모두 설치` | `다시 확인`, `모두 설치` (the spec text) |
| their place | after the badge | after the badge | after the badge | at the end of the line, as the design draws it |
| the gap of the summary | 4 points | 4 points | 4 points | 8 points, as the design draws it |
| the size of `모두 설치` | md | sm | sm | sm (the spec text) |
| the icon of `다시 확인` | none | none | `settings-refresh` | `settings-refresh` (the spec text) |
| the icon of `모두 설치됨` | none | none | `badge-ok` | `badge-ok` (the spec text) |
| the button `끄기` | secondary sm | secondary md | secondary sm | ghost sm, as the design draws it |
| the label of a failed part | `오류` | `components_setup.go:17` the error text in the state, `오류` in the badge | `오류` | `오류`; the error text goes through the error display |

The spec text named `core.settings-tab.setup-check` and `core.settings-tab.setup-change` as commands. They are elements; the commands are
`core.setup.check` and `core.setup.change`.

`setupControl` and `setupFile` stand in no tree, since a part is a row of a Status. They go when the hosts draw this region.

### Needed for setup

The replay stops at `slot`. Further needs: the parts `badge` and `body` of `settingsStatusRow`, with its two texts; `between` `rule` of
`settingsStatusList`; `margin` of `setupSummary`; `grow` of `settingsToolFill`.

## The regions in Chrome

`node packages/layout/css/region-styles.mjs settings` lays the 71 cases of the seven regions out in Chrome with the layout of
`packages/layout/css/regions/settings.mjs`: all 587 stated rects are those of Chrome. The comparison found these faults:

| Place | Fault | Decision |
| --- | --- | --- |
| settingsPluginRow, settingsPluginPreviewRow under `bp-row-narrow` | the lead kept `flex: 1 1 0` in a column and had no height, so the actions stood over it | the lead has the height of its content |
| settingsAccountKind, settingsAccountKindBox | the column of 110 points gave way to the fields beside it (94.8 in the case) | the column keeps its width |
| the end mark of settingsMenuItem | the tree named the slot `end`, which the resolver refuses | no `slot`, since it is the only place |
| the tool row of Installed | the empty filler took a line of its own when the filters filled theirs, 8 points of nothing | the filler stands only with the button that it moves to the end |

`settingsThemeGrid` is a grid, `repeat(auto-fill, minmax(theme-swatch-min-w, 1fr))`. The form of a case has no grid, so its two cases are
compared with Chrome and are not in `cases/regions-settings.json`.

No hand-written rule of CSS is left for the settings regions: `settings.css` holds generated blocks alone. What goes away with the trees is
the generated CSS and the code that composes the components on each host.

### Rows that fold without breakpoints

A row folds by `flex-wrap` and the `flex-basis` of its parts. The bases put the fold at the widths of the design: 176 + 16 + 260 + 28 = 480
for a plugin row, and 116 + 16 + 160 + 28 = 320 for a setting row, whose label and control grow 3 to 5 until the control has its 260 points,
at 480. The cases hold 700, 481, 480, 479, 320 and 319 points. `set-row-label-min` (116), `set-row-control-min` (160) and
`set-plugin-lead-min` (176) are lengths of the cases and no chrome metrics yet. The hosts still draw the breakpoints of the look.

A plugin row and its preview are as the design at every width, and every row is so from 480 points. Below 480 these stay apart from
[the spec text](../docs/spec/settings.md), since a wrapping row changes neither its padding nor the place of its controls:

| Row | Design | With the fold |
| --- | --- | --- |
| a select, 424 points, a label of 230 | row 36 high, label x 12 w 180, control x 204 w 208 | row 48 high, label x 14 w 155, control x 185 w 225 |
| a refused address, 300 points | row 86 high, control x 12 y 30 w 276 | row 90 high, control x 14 y 32 w 260 |
| the switch of a plugin page, 422 points | at the start of the control column, x 204.09 | at its end, x 375 |
| a line of text and a wide row, 479 points | padding 4 and 12 | padding 10 and 14 |
