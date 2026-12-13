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
