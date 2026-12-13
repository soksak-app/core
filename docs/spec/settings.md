# Settings tab

[한국어](settings.ko.md)

The settings tab is the contract of the settings of the application and of the plugin pages. It is a tab of the main window, beside the project tabs. Scopes and storage files are defined in [projects](projects.md#settings), the drawing rules of the tab in [native modals](native-modals.md), the window sidebars in [external window sidebars](external-sidebars.md), the plugin declarations in [plugins](plugins.md), and the plugin operations in [plugin operations in the application](installation.md#plugin-operations-in-the-application). [Features](../features.md) records implementation and validation.

The settings tab has one menu, one page at a time and one content pane. While the window lives, the tab keeps its page, its plugin search, its selected plugin and its edited set when it is closed and reopened. No file stores them.

## Opening and closing

- `core.settings.open` opens the settings tab beside the project tabs, or brings the open tab to the front. The tab shows the chip `⚙ 설정` with a close control; its ⚙ is the settings icon of the title bar ⚙ at the same size and stroke. The chrome button (element `core.chrome.settings`), the app menu item 설정… and `cmd+,` run this command.
- Each project window has one settings tab. The tab stands after the project tabs in every position of `projectTabs`. Its scope is the project of its window. When the window shows the project home, no project is selected and the page head has no scope control ([page head](#page-head)).
- The close control of the chip (element `core.settings-tab.close`) runs `core.settings.close`. The command closes the tab and brings the work screen of the window to the front. The control is the design `.tchip-x`: a square of the icon box of `size-control` and twice `u-2` with the radius `set-r-in`, right after the chip with no gap and `u-1` before the end of the group, drawing the icon `settings-close` of `set-menu-icon` in `fg3`; while the pointer is over it, it fills with `line2` and the icon takes `fg`.
- The chip draws its icon and its text in the fg token while the tab is in front, and in the fg2 token while the tab is behind another screen, as the design's `.tgroup.on .tchip` and `.tchip` do (docs/design/settings-projects-plugins.html).
- While the settings tab is in front, the surfaces of the window are not drawn and keep their sessions, as a hidden tab keeps them.
- A press on a project tab while the settings tab is open brings the work screen to the front and keeps the settings tab open behind it. `core.projects.browse` and `core.home.show` bring the project home to the front in the same way. The chip then shows the inactive look of the design `.tchip`: its label and gear in `fg2` and its border transparent. A press on the chip (`core.settings.open`) brings the tab to the front again, and the chip then shows the active look: `fg` ink, the group surface `bg4` and the border `line2`.
- The title bar shows the tools of the screen in front only. The work screen shows four sidebar toggles, a separator and the ⚙ button. The project home shows the ⚙ button. The settings tab in front shows no tool. The ⚙ button runs `core.settings.open`, so each screen has one settings entry.
- The commands of the content of the tab need the tab. While the window has no settings tab, `core.settings-tab.scope`, `core.settings-tab.plugin`, `core.settings-tab.back`, `core.settings-tab.browse`, `core.settings-tab.search`, `core.settings-tab.filter`, `core.settings-tab.find`, `core.settings-tab.edit`, `core.settings-tab.confirm`, `core.settings-tab.undo`, `core.settings-tab.account-id` and `core.settings-tab.account-kind` are refused with -32000 `the settings tab is not open` after the check of their params, and change nothing, so a closed tab keeps no state that nobody sees, and the caller opens the tab with `core.settings.open` first. `core.settings-tab.nav` opens the tab ([menu](#menu)), and `core.settings-tab.find.focus` needs the tab in front. While the tab is open behind the work screen or the project home, the commands run as in front and the status reports their result ([status](#status)). The cases `closed` and `behind` of `docs/spec/cases/settings-tab-commands.json` hold this rule, and the page, the mygo workbench and the gpuikit workbench run them.
- The settings tab has no drag and no rectangle of its own. Its content is the content of the main window.

## Menu

The menu stands at the left of the tab. Its top holds the search field.

The menu follows the menu of the settings design: it is 204 points wide and starts at the top of the tab with the padding 10 by 8; the search field is the Search of the component set ([controls](#controls)), the field height (28) with the search icon at its start; a group label is a paragraph of small muted text at the strong weight (`weight-strong`, 600), `settingsMenuLabel` of the components spec; an item is 30 points high, with the declared icon of its page at its start (a plugin item has a chevron), its name, and its badge, count or dot at the end; a count without a tone is one text of no element at `set-text-help` in the muted color on one line, the description text of the design (`.c-desc`), `settingsMenuCount` of the components spec; the item of the shown page is bold on the selection color. The menu stands on the `card` surface, the `bg2` of the design's `.c-nav`, with a `rule` line at its right, and the rest of the tab stands on `bg1`, the surface of the design's window (`.win`). No two elements of the menu overlap.

| Element | Text | Command |
| --- | --- | --- |
| Search field | placeholder `설정 찾기`, shortcut `core.settings-tab.find.focus` (its key shows as the hint, ⌘F on macOS) | `core.settings-tab.find {query}` |

The menu has two groups and one list of plugins.

Group `설정`:

| Page | Item | Badge |
| --- | --- | --- |
| `look` | 모양 | none |
| `workspace` | 작업 공간 | none |
| `sets` | 사이드바 세트 | none |
| `behavior` | 동작 | none |
| `agents` | 에이전트 연동 | warn, the number of setup parts that are not `ok` |
| `diag` | 진단 | none |

Group `플러그인`:

| Page | Item | Badge |
| --- | --- | --- |
| `installed` | 설치됨 | warn with title `문제 <n>` when a plugin has a problem; else acc with title `업데이트 <n>` when a plugin has an update; else the `folders` count of `pluginsState()` as plain text, updated by `plugins-folders-changed` |
| `browse` | 찾아보기 | the catalog count as plain text |

The catalog holds the plugins that the registry index lists with a version that is not revoked, and the plugins that are installed or loaded ([registry index](installation.md#registry-index)).

Group `설정이 있는 플러그인`: one item for each installed plugin (`installed.json` lists it or the window loaded it), in the order of the plugin ids, labelled with the plugin name and a chevron icon before the name. An enabled plugin shows a dot at its end (title `사용 중`, in the accent color, as the web draws it); a disabled plugin shows the badge `꺼짐` (neutral). Each item is the element `core.settings-tab.plugin-item` with the item `plugin:<id>`. Every installed plugin has its plugin page, whether or not it declares settings or accounts.

Each page item runs `core.settings-tab.nav {page}`. `core.settings-tab.nav` also takes the optional `group`, the `id` of a group of that page ([rows](#rows)): the page scrolls the group to the top of the view. The command brings the settings tab to the front, also when the tab is closed, as core.settings.open does, so the gear of the notice center can run it. An unknown group is refused with -32602 and the page does not change. Each plugin item runs `core.settings-tab.plugin {plugin}`. Every plugin of the plugin state has a plugin page: an installed plugin, and a catalog plugin that is not installed, whose page is the page [before installation](#plugin-page), opened from a row of 찾아보기. `core.settings-tab.plugin` refuses a plugin that the plugin state does not list with -32602 (invalid params) and the error `plugin <id> is not listed`, the text of every workbench, and `core.settings-tab.back` refuses while no plugin page is shown; the page does not change. Decision: the earlier sentence allowed only installed plugins, while the same file draws the page before installation and opens it from a row of 찾아보기; the page that the rows open is the contract. The item of the page in front is selected: its background is the accent tint and its text is bold. A search shows no selected item.

## Page head

The head of a page shows the title, a one-line description and the scope control.

- The scope control is the Segmented ([controls](#controls)) `전역 | <project name> · <n>` with the accessible label `설정 범위`; its box is the element `core.settings-tab.segmented` with the item `scope`, and each segment is the element `core.settings-tab.scope`. `<n>` is the number of settings of the page that the selected project overrides. The segment runs `core.settings-tab.scope {scope}` with `common` or `project`. The segment shows only while a project is selected and the page has a setting that a project can override. On the project home no project is selected, so the segment is absent there. `core.settings-tab.scope {scope: "project"}` while no project is selected is refused with -32602 (invalid params) and the error `no project is selected`, the text of every workbench, and the tab keeps the common scope; a `scope` other than `common` or `project` is refused by the declared enum.
- A page that has a setting but no setting a project can override shows the badge `전역 전용` (neutral) in place of the segment.
- A page without settings shows neither: 설치됨, 찾아보기 and a plugin page before installation.
- The title of a core page is its declared `title`, and its description is its declared `description` with `<N>` replaced by the catalog count, which is the number of catalog plugins that the page lists (docs/spec/settings.md#pages). A plugin page draws the name and the description of its plugin.
- The title is the heading of level 2 `core.settings-tab.title`, whose text is the title: `settingsPageTitle` of [`components/settings.json`](components/settings.json), at `set-head-title` and the weight `set-head-title-weight` (650) in `fg`, wrapping within the head. The page draws it as `h2` and mygo and gpuikit record the role `heading` with the level 2, so every workbench exposes the same heading.
- The description is one paragraph, `settingsPageDescription` of [`components/settings.json`](components/settings.json): text at `set-text-sm` in `fg2`, `set-head-desc-gap` below the title, wrapping anywhere within the head. A line break of the description, as a manifest description of several lines holds, is a break of its lines inside the one paragraph and no element of its own. A paragraph holds no blank line, so a blank line of the description shows as no empty line, and each line shows no space at its ends and one space between its words. On a plugin page the paragraph is the element `core.settings-tab.plugins.about`; the description of a core page has no element name. Every workbench draws the paragraph as one element: the page as `p`, mygo and gpuikit as one text of the role `paragraph`.
- A plugin page shows a back link above its title. Its title is the plugin name and its description is the description of the plugin, drawn as the title and the description of every page; the design draws a plugin page with the head of every page (`title=c.name; desc=c.desc`). The link is `설치된 플러그인` when the page was opened from 설치됨 or the menu, and `찾아보기` when it was opened from 찾아보기. It is the design link `.vs-link.bl-back`: the icon `settings-left` of `set-menu-icon` and the text at `set-text-sm`, both in the accent color, the step `u-4` apart, with `set-back-pad-y` above and below and `set-back-space` below it, and no border or fill. Its text is underlined while the pointer is over it. The link runs `core.settings-tab.back`, which returns to the page named by the `back` status.
- In the project scope, a caption directly under the scope control shows the folder of the project (element `core.settings-tab.folder`). The side of the head stacks the scope control, or the badge in its place, and the caption with no space between them or under them. The folder is the only mark of the project that the scope stores into. Two projects can end in the same name, so the caption shows the whole path inside the width of the pane. A line breaks at a space, after a hyphen and after a path separator (`/` or `\`), and a name wider than the line breaks at the end of the line. The caption is never shortened with an ellipsis, never runs past the pane and is never cut off. The caption is a path of the tab: the UI mono font at `set-text-xs` in the muted color, as the paths of the design are.
- Every case of `docs/spec/cases/settings-tab-scope.json` gives the segments of the scope control of the look page, the folder caption, the value that each row shows, the rows that are disabled, the scope marks of the rows with the command and the params of each mark that takes a press, and the command and the params of a press of a swatch, a switch and a segment, which write the shown scope ([scope of a control](#scope-of-a-control)), after the segment of each scope runs, and the file gives the refusal of the project scope while no project is selected; the page, the mygo workbench and the gpuikit workbench run the cases and the refusal.
- The head has two parts, the title block and the side, and [the tree of the tab](regions/settings-frame.json) and its [cases](cases/regions/settings-frame.json) hold them on every host. The title block, `settingsHeadText`, is as wide as its widest line and at most the room of the head, where its texts wrap. The side stands at the end of the line of the title block, its top at the top of the block; when the two and the step `u-8` (16 points) do not fit the room, the side stands `u-8` under the block, at its start.
- A head without a scope control and without a badge has no side: it shows no folder caption and leaves no room for one.
- The head of a search result is the same part of the tab, above the pane, so it stays while the result scrolls.
- A change redraws the content and keeps its scroll position. Showing another page, scope, plugin page or edited set starts at the top. The `scroll` status reports the position.

## Rows

A setting is a row. The row shows its label in bold, its description under the label and its control in the control column at the right. The control column is 260 points wide. A row without a label keeps an empty label cell, so its control stays in the control column. Wide controls (the theme swatches, the account list, the setup state) take the whole row. A unit is part of its control.

A row lays out by the width of the box that holds it: the box of a group and the surface of a view page are query containers of their width. In a box of the breakpoint `row-narrow` of the scale (480 points) or more the row is as above, and the settings tab draws its boxes that wide. In a narrower box the label keeps its own width up to `set-row-label-max` (45 percent) of the row and is never cut to nothing, the control starts 12 points after it and takes the rest of the row, where a path and a long text elide, and the row is as high as its parts, 4 points above and below them. Below the breakpoint `row-stack` (320 points) the label stands above its control, which takes the whole row. A container query reads no custom property, so the generator writes these rules into the breakpoints of `settingsRow` in `settings.css` with the widths of the breakpoints of the scale.

The numbers of a row, which [the tree of a row](regions/settings-row.json) and its [cases](cases/regions/settings-row.json) hold on every host:

- The share `set-row-label-max` is of the width of the row inside its padding.
- A control that fills its column, the Select, the Text, the Slider, the Folder and the secret line, takes a whole line of the control column, and the scope marks stand on the next line, `u-4` (8 points) under it, at the end of the column. The marks stand after another control on its line while they fit.
- The rule line between two lines of a box is 1 point high at the top of the second line and inside its height, so a least height of a row holds it.
- The warning line of a choice takes a line of its own after the control and its marks, `u-4` + `u-2` (12 points) under them, from the start of the column. The error line of a field stands `u-2` (4 points) under its field.
- A secret row is one line: the field, which takes the width that is left, the badge of the state, `설정` and `지우기`, `u-4` (8 points) apart.
- The button `찾아보기` of a Folder is the small Button (`sm`, 24 points); it stands `u-4` after the path, and on the next line when the path takes the whole line.
- The line under a box, the shortcuts, the badge and the reset of an order or the fix button of a rule, stands `u-4` (8 points) under the box.
- A label of no text and a description of no text draw no element.

Every control is usable from the keyboard, shows its focus and has a disabled state. Korean text wraps at spaces.

Each group of a page has an `id`, unique within its page, in the rows declaration of `workbench.json`. The `id` names the group for `core.settings-tab.nav {page, group}`; the group name is only its title.

A group with a title draws the title at `set-text-sm` (12 points) in the weight `set-grp-t-weight` (650), and its description below it at `set-text-help` (11.5 points), which wraps within the reading width `w-reading` of the scale (600 points). The title is the heading of level 3 `core.settings-tab.section-title`, one for each titled section, on one line that ends in an ellipsis: `controlsSectionTitle` of [`components/controls.json`](components/controls.json); the description is one paragraph of no element name, `controlsSectionDescription`. Both stand `set-grp-indent` (2 points) in from the start of the group. The page draws the title as `h3` and the description as `p`, and mygo and gpuikit record the role `heading` with the level 3 and the role `paragraph`, so every workbench exposes the same heading; a Section of a plugin view names no title element. The description starts `set-grp-t-gap` (2 points) under the title and ends `set-grp-d-gap` (8 points) above the card of the rows. The card has a line edge, the card fill and the radius of the design. The groups of a page stand `set-grp-gap` (22 points) apart.

A row of the form `stepper` may declare `step`, a positive integer that is the change of each of its buttons. A row without `step` changes by 1, and a `step` below 1 is refused with the row name.

### Scope of a control

A control of a setting in the window chrome shows the applied value of its setting and the scope that the value comes from, and it writes to that scope: a setting that the selected project overrides takes its value from the project scope, and every other setting takes its value from the common scope. A control of the settings tab shows and writes the scope of the tab:

- In the project scope a row whose setting the project overrides shows the badge `<project> 값` (acc) and the reset control ↺, the small ghost icon-only Button (`size` sm, 24 points) with the design icon `settings-reset`, titled `<label> 전역 값으로 되돌리기`. The reset control runs `core.settings.reset {keys, scope}` with the one key of its row, which removes the project value. The control shows the project value.
- In the project scope a row whose setting the project does not override shows the value of the common scope. A change of that row adds a project value.
- In the project scope a global setting is disabled and shows the badge `전역 전용`.
- In the common scope a row whose setting the selected project overrides shows the common value and the chip `<project>: <value>` (warn badge) at the row's end. The chip runs `core.settings-tab.scope {scope: "project"}`, which opens the project scope. The chip has the element name `core.settings-tab.applied` and the key `applied:<setting>`.
- In the common scope every control writes the common value. The common scope never adds a project value and never removes one.
- A link control follows `links` and offers the sets of the scope of `links`. The set list, its buttons and the set editor follow `sets`. The theme swatches follow `theme`. An order row follows its key. The chip of `links` stands after the link controls, the chip of `sets` after the set list, where it reads `<project>: 세트 <n>개` with the number of the sets of the project value, the chip of `theme` in the swatch grid and the chip of an order on its first row.
- The chrome switches of the window follow the rule of the window chrome above: a side switch and the fold control of a window sidebar follow their side ([window tools](external-sidebars.md#window-tools)), and the mode of the window follows `mode`.

A setting that the shown scope does not store shows its default. The default of `gap`, `radius`, `font` and `size` is the value of the shape of the default theme, whatever theme the settings store, as the applied look takes it ([values](#values)); the theme sets the four values when it is chosen. Every case of `docs/spec/cases/settings-row-values.json` gives the value that each row of the look page shows for its stored settings, and the page, the mygo workbench and the gpuikit workbench run the cases.

## Saving and undo

- Every change is saved when it is made. The page has no save button.
- The foot of the tab, on the `bg1` surface of the design's `.c-foot`, shows the check-circle icon `badge-ok` in the ok tone, then the text `바꾼 값은 바로 저장된다`.
- A change of a setting shows a toast `<label>: <old> → <new>` with the button `되돌리기` for 5 seconds (5000 ms). The button `되돌리기` (`core.settings-tab.undo`) runs the command of the change with the old value and removes the toast. A new toast replaces the one that is shown. The toast has no close control and disappears when its time ends. The toast is the element `core.settings-tab.toast`, drawn in the foot of the tab with its text and the button `되돌리기`; the foot is the row below the page body.
- The toast of a side switch reads `왼쪽 사이드바 보이기: 켬 → 끔`. The toast of a sidebar order reads `배치 순서: 왼쪽 → 오른쪽 → 위 → 아래`. The toast of a plugin order reads `창 사이드바 배치 순서: <sides>` or `카드 사이드바 배치 순서: <sides>`, where `<sides>` joins the side names with ` → `. A plugin order is a visible change that the person can undo, so its change shows the toast like any other setting; the label of its toast is `창 사이드바 배치 순서` or `카드 사이드바 배치 순서`, and its undo writes the old order.
- A slider does not show a toast while it is dragged. It shows one toast when the drag ends.
- The toast follows the values that the tab shows, not the command that changed them. A change by any command, such as `core.settings.change`, `core.settings.set`, `core.settings.reset`, `core.settings.theme`, `core.settings.choose-folder` or a step of the text size, that changes the value that the tab shows for one key shows the toast of that key, and a change of the theme shows the toast of the theme. A change of several keys at once shows no toast and leaves the toast that is shown, and so does a change of only `sets`, `links`, `diagnostics.log` or `diagnostics.performance`. The undo button runs its change without a toast of its own. The cases `toasts` of `docs/spec/cases/settings-tab-commands.json` hold this rule, and the page, the mygo workbench and the gpuikit workbench run them.
- The toast appears while the settings tab is open and in front only ([opening and closing](#opening-and-closing)). A change made while the tab is closed, or open behind the work screen or the project home, such as a sidebar shortcut on the work screen, shows no toast and writes the same stored value; bringing the tab to the front afterwards shows no toast either. The cases `undo` of `docs/spec/cases/settings-tab-commands.json` hold this rule, and the page, the mygo workbench and the gpuikit workbench run them.

## Search

`core.settings-tab.find {query}` searches the settings and the plugins. The query is trimmed of leading and trailing spaces. A match is a case-insensitive substring.

- The setting rows of the core pages are the items of the sections of `settingsPages`, the one declaration of the pages: each item is a row with its label, its description, the label of its section as its group name, and its key, or its command for an item without a key. No second list of rows exists, so a search result names the label that the page draws.
- A setting matches by its label, its description, its group name and its key. The key of a core setting is its name in the [values](#values) table. The diagnostic switch has no key in the values table, so its key in the search is its command, `core.settings.debug`. A plugin setting matches by its label, description, group and plugin name.
- An installed plugin matches by its name, its id, its description and its category name.
- A catalog plugin that is not installed matches by its name, its id and its description. It is counted, not listed.

The result shows the heading `“<query>” 찾기`. The line under the heading shows `<N>개 설정`, followed by ` · 플러그인 <M>개` when installed plugins match, `<M>` the number of them; the card of the catalog counts the others. The scope segment shows when a result has a setting that a project can override. Otherwise the badge `전역 전용` shows.

- Setting results are grouped by page. Each group has a heading: the page name for a core setting (`모양`, `작업 공간`, `동작`, `에이전트 연동`, `진단`), and `플러그인 › <plugin name>` for a plugin setting. Each row shows its group name above its label, as the first line of its label area, `u-2` (4 points) over the label, then its label, description and control. The group name of a core setting is `<page name> · <section label>`, and that of a plugin setting `플러그인 › <plugin name>`.
- Installed plugins matching the query form the group `설치된 플러그인`, with rows like the rows of 설치됨.
- Catalog plugins that are not installed and match form a card `찾아보기에 <N>개 더 있다`. A line under the card lists up to four names joined by `, `, followed by ` …` when more match. The button `찾아보기에서 보기` runs `core.settings-tab.browse {query}`, which opens 찾아보기 with the query.
- A query without a match shows `일치하는 설정이 없다.`
- A search does not match the content of the set list or of the installed list.
- A search shows no selected menu item. Clearing the query returns to the last page.
- The search field of a Search item with `shortcut` shows the `key` of the `shortcuts.json` entry that the `shortcut` names, in the key text of the platform ([keyboard shortcuts](exposure.md#keyboard-shortcuts)), as its hint. While that entry has an empty `key`, the field shows no hint, and a Search without `shortcut` shows no hint.
- The search runs over the loaded data at each input event. It uses no timer.

## Pages

The settings tab draws every page from its declaration and the [component set](#controls); no page has its own markup or code path. The core pages are declared in `packages/workbench/workbench.json` and the plugin pages in the `settings` of `plugin.json` ([declarations](#declarations)). The menu is `settingsMenu`: its groups in order, each with its label and its pages in order; neither host keeps its own list of groups, pages or labels. A core page with an icon in its `settingsPages` entry takes its menu entry (label and icon) and its page from that entry; a core page without an icon still takes its menu entry from `rows.pages` until it declares one. The diagnostics page draws its sections from `settingsPages`. The text of each page, section and item is the declared text, shown to the person.

The settings tab draws its text in the UI font, the chrome metric `ui-font`, and draws code values (addresses, paths and keys) in the mono font, the chrome metric `ui-mono-font`. A section shows its label and its description above a box with a border and rounded corners, which holds the rows of the section with one line between two rows. A row label is in the text color, at `set-text` in the weight `set-row-name-weight` (550), one text of no element on one line that ends in an ellipsis: `controlsRowName` of [`components/controls.json`](components/controls.json).


The pages follow the menu order. The text in quotation marks is the label shown to the person.

### Look

The group `미리보기` (no description) holds the LookPreview of the page: the two sample cards, drawn with the applied theme. The group draws no title: its label `미리보기` is the accessible name of the preview box, and no text of the page shows it. Decision: the design draws the preview as `miniPreview` of `docs/design/settings-projects-plugins.html`, a box `.c-pv` with `aria-label` `미리보기` and no heading, while every other group of the design draws its name as the heading `.c-grp-t` (`groupC`). The preview shows the applied look and needs no title to be understood; the accessible name keeps it named for assistive technology. The page gives the box the attribute `aria-label`, mygo gives its column the label, and gpuikit gives its element the accessibility label.


The page 모양 has the title `모양` and the description `테마와 모드, 카드의 간격·모서리·글꼴.`

The top of the page is a preview: two sample cards headed `터미널` and `브라우저`, drawn with the applied theme, gap, radius, font and size. The sample text is fixed. A gap of 0 makes the cards share one line. The colors follow the design's card rules: the container is `bg0` with a `line` border, each card is `bg1` with a `line2` border, the head rule is `line`, the head dot is the rail accent, and the head and body text are `fg2`. The container is 128 px high with a 10 px radius (`set-preview-radius`, `set-preview-height`), and it has the group gap of 22 px below it. The preview is its own box: its group draws no title and no box of rows. The body text is the font of the font setting, in every span: the bold and the accent span change the weight and the color only. The head text is the mono font of the font setting (`mono-system` when the setting is a sans font) at 11.5 px at the base text size, scaled with the size setting. The head takes the metrics of the card head: its height `head-h`, its padding `card-head-pad`, its gap `card-head-gap`, its dot `cardHeadDot` at the step `u-3`, and its text size `card-tab-at-base`. The declaration holds each value once. Every case of `docs/spec/cases/settings-look-preview.json` gives the name of each sample card and its lines, each a list of spans with their text and tone; the page, the mygo workbench and the gpuikit workbench run the cases.

### Theme

Group `테마`, description `테마가 색과 형태의 기본값을 정하고, 모드는 그 테마의 밝은 쪽과 어두운 쪽을 고른다.`

| Label | Control | Choices | Default | Scope |
| --- | --- | --- | --- | --- |
| `테마` | Swatches | The ten themes `midnight`, `nord`, `solar`, `forest`, `ember`, `slate`, `mist`, `grape`, `sand` and `paper`; each swatch shows the theme colors and its name | `midnight` | common and project |
| `모드` | Select | `어두움` (`dark`), `밝음` (`light`), `시스템 따름` (`system`) | `어두움` | common and project |

The choices of the mode control are the values of `settings.choices.mode` in `workbench.json`: `dark`, `light` and `system`. The palette modes (`modes` of `workbench.json`) are `dark` and `light` only, because each theme palette has one scheme for each of them.

The swatches are the Theme of the component set, drawn as `.c-themes` and `.c-theme` of the design file `docs/design/settings-projects-plugins.html`, lines 237 to 246: a radio group `테마` whose swatches stand in as many columns of at least `theme-swatch-min-w` as the row holds, `theme-grid-gap` apart, and share the width of the row, also when fewer swatches fill the columns. Each swatch is the element `core.settings-tab.theme` with the key `theme:<name>`, in the order of the catalog, a radio named by its theme. It holds the preview of its theme in the scheme of the shown mode, `theme-box-h` high: the box in `bg1` with the `line` edge, the bar in the accent `rail` at its start and two cards in `bg2` with the `line2` edge, the first with the dot in `rail`; under the preview stands the name of the theme. The swatch of the theme of the shown scope is selected: its edge is `rail` and its fill `acc-soft`, and its name is `fg` at weight 600. A press of a swatch runs `core.settings.theme {name, scope}` with its theme and the shown scope. The press names no mode, so the command keeps the stored mode of the scope, `system` included. Every case of `docs/spec/cases/settings-theme-swatches.json` gives the swatch that is selected after a press, and every case of `docs/spec/cases/settings-theme-swatch-tokens.json` gives the token of each part of a swatch, from the theme of the swatch for the preview and from the theme of the window for the chosen swatch; the page, the mygo workbench and the gpuikit workbench run the cases.

The mode `시스템 따름` (`system`) makes the effective mode the appearance of the system. The settings store `system`; the page and the window take the effective mode, `dark` or `light`, that the status `core.appearance` reports ([workbench statuses](exposure.md#workbench-statuses)). The host publishes the status at start and on each change of the system appearance, and the workbench follows each published value; no reader polls it. The window takes no appearance of its own in this mode, so the system draws it.

The status tokens `ok` and `warn` take the values of the design file `docs/design/settings-projects-plugins.html`, lines 592 to 594, for each mode: dark `ok` `#4cc38a` and `warn` `#f0a33a`, light `ok` `#17784c` and `warn` `#9e5000`. Every theme declares both tokens for both modes with these values in `workbench.json`. The settings set them on the root with the other colors, and the success and warning notice icons draw them.

The surface token `bg4` of a chip, the hover fill of a secondary or ghost button and the hover fill of a theme swatch, and the border token `line2` of a chip group, take the design formulas of `docs/design/settings-projects-plugins.html` for each theme, with the hue `h` and the saturation `s` of the theme in its `THEMES` table: dark `bg4` is `hsl(h s 16%)` and `line2` is `hsl(h s 25%)`; light `bg4` is `hsl(h s*0.7 93%)` and `line2` is `hsl(h s*0.5 79%)`. Every theme declares both tokens for both modes in `workbench.json`, and the values are computed from those formulas. The surface token `bg2` of the workspace status bar takes the design formulas too: dark `bg2` is `hsl(h s 11.5%)`, light `bg2` is `hsl(h s*0.6 97%)`, and every theme declares it for both modes in `workbench.json`.
The tokens `bg1`, `fg2`, `fg3` and `acc-soft` are declared in every theme for both modes in `workbench.json`, with the design formulas of `docs/design/settings-projects-plugins.html`: dark `bg1` is `hsl(h s 9%)`, `fg2` is `hsl(h 8% 71%)`, `fg3` is `hsl(h 6% 56%)`; light `bg1` is `hsl(h s*0.5 99.5%)`, `fg2` is `hsl(h 10% 32%)`, `fg3` is `hsl(h 8% 42%)`. `acc-soft` is the theme accent `a` (dark) or `al` (light) at alpha 0.17, written as an 8-digit hex value. `fg2-inv` is the inverted secondary foreground, the color that relates to `bg` as `fg2` relates to `fg`: the hue and the saturation of `fg2` at the lightness of `bg` moved toward `fg` by the lightness that `fg2` moves `fg` toward `bg`, L(`fg2-inv`) = L(`bg`) − (L(`fg2`) − L(`fg`)) (dark `hsl(h 8% 29%)`, light `hsl(h 10% 80%)`). On an inverted surface, which `fg` fills, every foreground token is inverted too: the text is `bg` and the secondary text is `fg2-inv`. The settings theme variables `--bg1`, `--fg2`, `--fg3` and `--acc-soft` carry these values. The accent `rail` of every theme is the design's `a` in dark mode and `al` in light mode, and the error `no` is the design's fixed `#ff6b6b` in dark mode and `#c62828` in light mode.
The surface and text keys of every theme take the design token they play in `docs/design/settings-projects-plugins.html`, with the same formulas: `bg` takes `bg3` (dark `hsl(h s 7%)`, light `#ffffff`), `card` takes `bg2` (dark `hsl(h s 11.5%)`, light `hsl(h s*0.6 97%)`), `edge` takes `line2`, `rule` takes `line` (dark `hsl(h s 17%)`, light `hsl(h s*0.6 89%)`), `muted` takes `fg3`, `fg` takes `fg` (dark `hsl(h 8% 93%)`, light `hsl(h 15% 12%)`), `rail` is the accent, and `no` is the error. The keys `bg0` (dark `hsl(h s*0.8 5%)`, light `hsl(h s*0.6 88%)`) and `bg2` are declared in every theme for both modes. `focus` and `fail` have no token in the design, so they keep their values. `packages/workbench/settings.css` takes every color of the design through this mapping: a design color that a key takes is that key, and the design colors that no key takes, `bg0`, `bg1`, `bg4`, `fg2` and `acc-soft`, are the tokens of their own names. The selection fill of the design (`.c-nav-i.on`, `.c-seg-b.on`, `.c-opt.hi`) and the ring of a focused field are therefore `acc-soft`, not `chip-on`, the chip fill of the workbench chrome.
The stylesheet `packages/workbench/app.css` declares no color value. The settings set every color variable on the root element from the theme; a variable that the theme does not set stays unset and is shown as missing, never as an older color.

Group `형태`, description `테마가 준 값에서 시작한다.`

| Label | Control | Range | Default | Scope |
| --- | --- | --- | --- | --- |
| `통로` (description `카드 사이 간격. 0이면 카드가 선 하나를 공유한다.`) | Slider with unit `px` | 0–32 | the shape value of the default theme | common and project |
| `모서리` (description `카드 모서리의 둥글기.`) | Slider with unit `px` | 0–20 | the shape value of the default theme | common and project |
| `폰트` | Select | `시스템 고정폭` (`mono-system`), `JetBrains Mono` (`mono-jet`), `D2Coding` (`mono-d2coding`), `시스템 기본` (`sans-system`) | the shape value of the default theme | common and project |
| `글자 크기` | Stepper `− value +` with unit `px` | 10–20 | the shape value of the default theme | common and project |
| `글자 크기 단계` | Select of the text size steps | 0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3 | 1 | global only |

Group `표시`:

| Label | Control | Choices | Default | Scope |
| --- | --- | --- | --- | --- |
| `포커스 표시` | Segment | `border`, `corner` | `border` | common and project |
| `경계선` | Segment | `under`, `over`, `none` | `under` | common and project |
| `포커스 밖 흐리게` | Switch | on, off | off | common and project |

The choices of `focusInd` and `fullRule` are shown by their values, because the page declares no label for them.

### Workspace

The page 작업 공간 has the title `작업 공간` and the description `프로젝트 창, 탭 위치, 사이드바 배치와 크기.`

Group `프로젝트`, description `프로젝트를 여는 방식. 모든 프로젝트에 적용되며, 이미 열린 창은 그대로 둔다.`

| Label | Control | Choices | Default | Scope |
| --- | --- | --- | --- | --- |
| `열기 방식` | Select | `별도 창` (`windows`), `현재 창의 새 탭` (`tabs`), `현재 창 교체` (`replace`) | `별도 창` | global only |

Group `프로젝트 폴더`, description `새 프로젝트와 Git 저장소 가져오기가 시작하는 폴더. 모든 프로젝트에 적용된다.`

| Label | Control | Choices | Default | Scope |
| --- | --- | --- | --- | --- |
| `프로젝트 폴더` | Folder | any folder | `~/Projects` | global only |

Group `위치`, description `프로젝트 탭이 놓이는 위치. 바꾸면 카드 배치도 함께 바뀐다.`

| Label | Control | Choices | Default | Scope |
| --- | --- | --- | --- | --- |
| `프로젝트 탭 위치` | Select box | `위` (`top`), `아래` (`bottom`), `왼쪽` (`left`), `오른쪽` (`right`) | `위` | common and project |

Group `사이드바`, description `위에 있는 줄부터 자리를 잡는다. 먼저 놓인 변이 그 변의 전체 길이를 쓰고, 다음 변은 그만큼 빠진다. 끈 변도 자기 순서를 지킨다.`

Group `사이드바 크기`, description `처음 폭은 최소 폭과 최대 폭 사이여야 한다. 위·아래 사이드바에는 높이로 적용된다.`

| Label | Control | Range | Default | Description | Scope |
| --- | --- | --- | --- | --- | --- |
| `최소 폭` | Slider with unit `pt` | 80–400 | 120 | none | common |
| `최대 폭` | Slider with unit `pt` | 200–800 | 480 | none | common |
| `처음 폭` | Slider with unit `pt` | 80–800 | 190 | `카드 안 사이드바와 저장된 크기가 없는 창 사이드바가 여는 크기.` | common |

The three widths are common settings, the global scope of the design (G1): a project settings file that holds one of them is refused (`workspace.settings.rejects-project-global-keys`) ([layout values](#layout-values)).

The group checks the common values:

- When the minimum is not less than the maximum, the group shows the line `최소 폭(<값>pt)이 최대 폭(<값>pt)보다 작아야 한다.`
- When the first width is outside the range from the minimum to the maximum, the group shows the line `처음 폭 <값>pt가 범위 <최소>–<최대>pt 밖이다.` and the button `범위 안으로 맞추기`. The button (element `core.settings-tab.fix`) runs `core.settings.change {key: sidebarWidth, value, scope: "common"}` with the value cut to the range. When the minimum is not below the maximum, the group shows `최소 폭(<최소>pt)이 최대 폭(<최대>pt)보다 작아야 한다.` and no button. The line is an error of the tab and shows in the error display, and it is withdrawn when the widths are valid.

### Secret settings

A plugin setting of type `secret` holds a value that is never written to the settings files, the settings page, or the log.

- Declaration: a Text item of the plugin's `settings` with `kind` `secret` and `consumer` set to the plugin id; the declaration reads as `{ "type": "secret", "consumer": "<plugin id>" }`. `consumer` names the one plugin that may read the value. A secret item takes no `default`, `maxLength` or `scope` field, because its value is never a project value, and an item whose `consumer` is missing or not a plugin id is refused by the manifest reader with its plugin, page and key.
- Storage: the value is one generic password of the macOS keychain, and on Linux one item of the Secret Service of the session bus with the attributes `service` and `account` ([Linux state](hosts.md#linux-state)), with the account `<plugin id>/<key>` and the service of the application configuration directory. The service is `app.soksak.plugin-secret` when the configuration directory is the default configuration directory of the host ([persistence](projects.md#persistence)), and `app.soksak.plugin-secret.<hash>` for any other directory, where `<hash>` is the first 12 lowercase hexadecimal digits of the SHA-256 of the UTF-8 bytes of the configuration directory path: the canonical path that the host uses, absolute, with symbolic links resolved and no trailing slash. For the directory `/srv/soksak/test-a` the hashed string is `/srv/soksak/test-a` and the service is `app.soksak.plugin-secret.d95be5b1a12b`. The host computes the default directory with the same function that picks its directory without `--config-dir` (the user configuration directory of the system joined with the application identifier) and compares it after the same normalization; a default directory that does not exist is compared as its absolute path without a trailing slash, a `--config-dir` that names the default directory uses `app.soksak.plugin-secret`, and a host whose system names no user configuration directory has no default directory and uses the hashed service. So a test or stack instance with its own configuration directory never reads, writes or removes an item of the application of the default directory. The settings files hold no entry for it: a change of the key through `core.settings.change` is refused with `Invalid setting <plugin id>.<key>: secret value is never stored in the settings files` and stores nothing, and a value of the key in the `settings` of the environment declaration is refused at load with the same error (`settings.plugin-values.declared-by-the-loaded-plugins`). A read of a key with no stored value returns no value and is not an error.
- Host calls: the commands call the keychain through the host calls `secretSet`, `secretGet` and `secretDelete` of the [host contract](host-contract.md#contract-cases) (`settings.secret.host-calls`); the page and the commands never read the value for display.
- Settings page: the row draws a masked text field (element `core.settings-tab.secret`) with the buttons `설정` (set, runs `core.settings.secret.set {plugin, key, value}`) and `지우기` (clear, runs `core.settings.secret.clear {plugin, key}`). The field shows the stored state as a status `core.settings.secret` with the value `set` or `unset`, never the value itself. Enter in the masked field runs the same command as the button `설정`, that is `core.settings.secret.set {plugin, key, value}` with the typed text as `value`; the field runs no other command. The typed text is sent once and is not kept in the page after the set command returns. The control holds, in one line `u-4` apart, the masked field, which is always empty, has the item label as its label and no placeholder, and takes the rest of the line; the badge of the stored state (element `core.settings-tab.secret-state`), `설정됨` (ok) for `set` and `설정 안 됨` (neutral) for `unset`, drawn only while the key has a state; the button `설정` (primary, sm, element `core.settings-tab.secret-set`); and the button `지우기` (default variant, sm, element `core.settings-tab.secret-clear`). The plugin of the commands is the part of the setting name before its first dot. A `dependsOn` that is off disables the field and both buttons.
- Reading: `core.settings.secret.read {plugin, key}` returns `{value}`, the stored value or `null` for a key without a stored value, only when the caller is the plugin named by `consumer`. Any other caller receives the error `secret <plugin>.<key> is read by <consumer> only`. The value is not written to the application log.
- Sessions: `core.session.secrets {session, secrets}` puts the values of secret settings into the environment of a deferred owned session for their consumer, also of a session that another surface owns; the core reads each value itself and sends it only to the sidecar of the session ([owned sessions](plugins.md#owned-sessions)).
- Status: `core.settings.secret` reports `set` or `unset` for each declared secret key. When the settings page opens, the workbench reads every declared secret key with the host call `secretGet`, so a key that no command touched also has the stored state; a command of the workbench that sets, clears or reads a key then updates its state. A key whose read fails has no state, and its failure is shown through the error display path. The value is never part of the status. A key that is not a declared secret setting is refused by `secret <plugin>.<key> is not a declared secret setting` before the keychain is called, and a value that is not a text by `secret <plugin>.<key>: the value is not a text`.
- Errors: a keychain failure is shown through the error display path as `error: secret <plugin>.<key>: <text>`, and the stored state stays as it was. Platforms other than macOS and Linux return `not implemented on <os>` from the platform code, and the page shows the set and clear buttons as disabled with that reason: once a keychain call answers that refusal, every secret row draws its field and both buttons disabled, and its description line, under its label, shows the refusal in place of the declared description. The refusal of each call goes through the error display path as any keychain failure does.

### Sidebar sets

The page is drawn from its declaration. Its section has no label, so the group has no title and no description, as the design's renderSets draws the rows without a heading. The SetList item draws one row per set, the editor of the edited set directly under its row, and the button New set last. The rows stand directly on the page, without the card of a group, `u-4` apart, and the button New set stands at the start of the line under them at its own width, as the design draws `.sets`. In the project scope the scope marks of the sets stand on the line under the button. A list without a set shows the line `세트가 없다. 새 세트를 만들어 사이드바에 보여 줄 섹션을 고른다.` over the button. [The tree of the list](regions/settings-look.json) and its [cases](cases/regions/settings-look.json) hold it on every host. The SetEditor component draws that editor; the page declares no SetEditor item.


The page 사이드바 세트 has the title `사이드바 세트` and the description `사이드바에 보여 줄 섹션 묶음. 어느 변에 놓을지는 작업 공간과 플러그인에서 고른다.` The scope control shows, because the sets follow the scope rule.

### Behavior

The page 동작 has the title `동작` and the description `언어, 메모리, 알림.` Every row of the page is global only, so its head shows the badge `전역 전용` in place of the scope control.

Group `언어`, description `애플리케이션 메뉴의 언어. 자동은 시스템 언어를 따르고, 목록에 없으면 영어다.`

| Label | Control | Choices | Default | Scope |
| --- | --- | --- | --- | --- |
| `언어` | Select | `자동 (시스템)` (`auto`), `한국어` (`ko`), `English` (`en`), `日本語` (`ja`) | `auto` | global only |

Group `메모리`, description `메모리 절약을 켜면 숨긴 지 정한 시간이 지난 탭을 내리고, 다시 보일 때 저장된 상태로 연다.` Every row of the group is global only.

| Label | Control | Choices or range | Default | Dependency |
| --- | --- | --- | --- | --- |
| `보기 프로세스` (description `새로 여는 보기부터 적용된다.`) | Segment | `플러그인마다 하나` (`plugin`), `카드마다 하나` (`view`) | `plugin` | none |
| `메모리 절약` | Switch | on, off | on | none |
| `숨긴 뒤 내리기까지` | Slider with unit `분` | 5–480 | 120 | Indented. Disabled while `메모리 절약` is off |

Group `알림` (`id` `notices`) follows [notifications](notifications.md#settings). Its keys are `toastStyle`, `noticeCenterStyle`, `quietToasts`, `autoDismissProblemToasts` and `problemToastDismissSeconds`, and every row of the group is global only.

### Diagnostics

The page 진단 has the title `진단`, the description `문제를 추적할 때만 켠다.` and the badge `전역 전용`.

`diagnostics.performance` is the permanent performance trace ([performance trace](performance-trace.md)). It is a boolean that defaults to false, so a release records no trace unless its person turns it on. While it is false no layer performs any performance logging work: no event is built and none is stored. Setting it true makes the layers store the events of the trace in the event files under `logs/`, and setting it back false stops the storing at the next event boundary. The event files and their rotation belong to the [event contract](logging.md#files), not to the setting.

`diagnostics.log` is the [policy](logging.md#policy) of the event log: an object that names the least severe level (`off`, `error`, `warn`, `info`, `debug` or `trace`) that is stored for some of the classes `lifecycle`, `input`, `call`, `io` and `frame`. A class that it does not name takes the default policy, which stores only `error`, and it defaults to `{}`, which stores only `error` in every class, so the record of every error that the display path shows remains. It is set through the settings file; a class outside the five and a value outside the six levels are refused with an error that names the setting. The page sends the policy to the host, which writes `<config-dir>/log-policy.json`, and every process applies the file when it changes.


## Plugins

The plugin pages hold the settings of the loaded plugins, because a plugin's settings, sections and sidebar choices come from its loaded manifest. A plugin is one unit that contributes its surface, its sections, its settings and its accounts. Each control of a plugin setting that holds a plugin reference shows the badge `<id> 필요` (warn) when its value names no loaded plugin ([dependency and validation rules](#dependency-and-validation-rules)). A plugin that is not loaded declares no window or card selectors, so its plugin page draws its info card and no sidebar group. A plugin setting without a value shows the choice `선택`, whose value is empty, as the selected choice: the select lists `선택` first and then the loaded and enabled plugins of the category by name, and a setting with a value lists the plugins only. The accessible name of the select is the label of the item. Every case of `docs/spec/cases/settings-category-select.json` gives the choices and the shown text of a category select (`settings.plugins.category-select-lists-the-prompt` of the [workbench cases](host-contract.md#workbench-cases)).

The plugin pages are 설치됨, 찾아보기 and one page for each plugin. The pages show the plugin descriptions, versions and sidecars, and they run the plugin operations. The plugin operations are defined in [plugin operations in the application](installation.md#plugin-operations-in-the-application), and the state changes that they apply are defined in [applying a change](installation.md#applying-a-change).

### Installed

The page 설치됨 has the title `설치된 플러그인`, the description `켜고 끄기, 업데이트, 문제 고치기. 하나를 누르면 그 플러그인의 정보와 설정이 한 페이지에 있다. 새로 찾는 일은 ‘찾아보기’ 화면에서 한다.` and no scope control.

The page shows the rows of the plugins that `installed.json` lists or that the window loaded. Each row is the element `core.settings-tab.plugin-row` with the plugin id as its item. Before the plugin rows, the page shows these rows when they apply. Each is drawn as a plugin row with the same parts: the name, the meta line, the badges and the buttons.

- The core update row, when the registry index lists a newer core release: the name `core`, the meta line `core · v<running>`, the badge `업데이트 <available>` (acc), a link to the release page that runs `core.app.release`, and the button `업데이트`, which runs `core.app.update`. The row is the element `core.settings-tab.plugins.app`, its link `core.settings-tab.plugins.app-release` and its button `core.settings-tab.plugins.app-update`, and each installed plugin that the available release does not fit shows a notice, the element `core.settings-tab.plugins.incompatible`. The update rules are in [application update](installation.md#application-update). Each installed plugin that the available release does not fit shows the notice `<id> <installed> (<range>): <available>에 맞는 최신 버전 <version>`, or `<id> <installed> (<range>): <available>에 맞는 버전 없음` when no version fits, with the element `core.settings-tab.plugins.incompatible`. The link of the row is the element `core.settings-tab.plugins.app-release` with the label `릴리스 페이지`, and its button is the element `core.settings-tab.plugins.app-update`.
- The outdated sidecars, each as a row with the name of the sidecar, the meta line `사이드카 · <id> · v<running>`, where `<id>` is the sidecar id, since the outdated status names no package, the badge `업데이트 <installed>` (acc), and the button `세션 <sessions>개를 끝내고 적용`, or `세션 <sessions>개를 끝내고 종료` for a sidecar that is no longer declared. Each button runs `core.plugins.replace {sidecar}`. A running service of a sidecar that is no longer declared shows the installed side as `선언 없음`, and a running side that the service did not report, a service of an earlier version, shows as `이전 버전`.

The page stands in this order: the tool row, then the card of the rows (the core update row, the outdated sidecar rows and the plugin rows), then the card that opens Browse. The tool row and the browse card stand outside the card of the rows.

The tool row is one line that wraps, with the gap `u-4` and the margin `u-6` under it, and it has:

- The Search ([controls](#controls)), `set-tool-search-w` wide, placeholder `설치된 플러그인 찾기`, which runs `core.settings-tab.search {query}`. The search matches the name, the id, the description and the category name of a plugin.
- The filter, a Segmented ([controls](#controls)) with the accessible label `거르기` and no visible label, and the choices `전체 <n>`, `사용 중 <n>`, `꺼짐 <n>`, `업데이트 <n>` and `문제 <n>`. Each choice runs `core.settings-tab.filter {filter}` with `all`, `active`, `disabled`, `updates` or `problems`. The filter `updates` is the one that the command `core.plugins.show-updates` selects.
- The button `모두 업데이트 (<n>)` (sm), after the free room of the line, shown when a plugin row has an update. `<n>` counts the plugin rows with an update, and the button runs `core.plugins.update-all`, which updates exactly those rows. The core and sidecar rows are not counted and keep their own `업데이트` buttons.

A row shows, from left to right: the [Mark](projects.md#mark) of the plugin, the name with its badges, and the meta line `분류 · 패키지 또는 키 · v<버전> · 만든 이`: the label of the first plugin category that its loaded manifest declares, or that its registry entry lists while the window has not loaded it, when there is one, its key, its version, when one is known, and its maker, when the maker is not `soksak`; a part without a value is left out. The label of a category is its value in `categoryLabels` of `workbench.json`, from the category name to the label; a category without a value shows its name as the plugin declares it. The maker is the `maker` of the [plugin manifest](plugins.md#pluginjson), which the [registry index](installation.md#registry-index) copies. A plugin of `soksak` shows no maker here. The right side of the row holds the buttons, in this order:

A plugin row is a grid of two columns: the lead on the left (the letter icon, the name with its badges and the meta line), and the actions on the right, in a column 260 points wide. The actions stand in one line at the start of that column, `u-4` apart. The columns are 16 points apart. A row has 10 points above and below and 14 points at the start and the end, and every row except the first has a rule above it, whose width adds to the height of that row. In a list narrower than `bp-row-narrow` (480 points) the actions stand under the lead, `u-2` (4 points) below it, from the start of the row.

The lead holds the letter icon and the head, `set-plugin-lead-gap` (10 points) apart. The name with its badges is the first line of the head: the name at `set-text` in weight 550, the badges after it, `set-plugin-lab-gap` (6 points) apart, in a line at least `set-plugin-lab-min-h` (22 points) high, in whose middle they stand. The meta line is the line under it, `set-plugin-meta-gap` below: one line of 11 points in the mono font and the fg3 token, which ends with an ellipsis when the row is too narrow for it. Under the meta line stand the line of a running operation and, in the core update row, the notices, each a line of its own. The release link of the core update row is a small ghost button, and its button `업데이트` is small as the buttons of every row. The key of an action names its plugin and the action, and the key of the install of a required plugin also names that plugin, `<plugin>:install-dependency:<required>`, since a row can lack more than one.

1. `<필요 이름> 설치` (sm) for a required plugin that is missing. It runs `core.plugins.install {plugin}` for the required plugin.
2. `업데이트` (sm) when the plugin has an update. It runs `core.plugins.update {plugin}`.
3. A switch titled `<이름> 사용`, which runs `core.plugins.enable {plugin}` or `core.plugins.disable {plugin}` by its value.
4. The small ghost icon-only Button (`size` sm, 24 points) with the design icon `settings-right`, titled `<이름> 정보와 설정`, which runs `core.settings-tab.plugin {plugin}` and opens the plugin page.

The badges of a row appear in this order:

| Badge | Tone | Condition |
| --- | --- | --- |
| `꺼짐` | neutral | `installed.json` lists the plugin disabled |
| `업데이트 <latest>` | acc | the installed version is older than `latest` |
| `개발 빌드` | warn, title `설치 <v> > 배포 <v>` | the installed version is newer than the newest published version; versions compare as numbers |
| `<id> 필요` | warn | a plugin named in `dependencies` is not installed |
| `필요한 플러그인 없음` | warn | the state `requires`: no loaded and enabled plugin of the window is of a category that the plugin requires ([plugin categories](plugins.md#plugin-categories)) |
| `창을 다시 불러오면 적용` | warn | the state `reload`: `installed.json` differs from what the window loaded ([applying a change](installation.md#applying-a-change)) |
| `불러오지 못함` | warn | the state `refused`: the window refused the entry or the manifest of the plugin |

A row with a plugin that has a problem, which is a missing dependency, the state `requires` or the state `refused`, counts as a problem. The filter `problems` and the menu badge count the rows with a problem.

The plugin rows are sorted, after the core and sidecar rows: rows with a problem first, then rows with an update, then the rest, each group by name in the name order.

The name order compares two plugin names without letter case, character by character, and a name that is the start of another comes first: spaces, digits and the other ASCII characters that are no letters come first, then the Hangul syllables, then every other character, each group in code point order; names that differ only in letter case are ordered by code point. Every workbench uses this order. Decision: `localeCompare` without a locale follows the language of the system, so the same plugins had one order in a web view of a Korean system and another order in mygo and gpuikit.

An operation that runs disables every action of every row, and the row of its plugin shows `<plugin> <action> 진행 중`. A failed operation shows its error under its row. A plugin that the host holds ([persistent services](persistent-services.md#updates)) shows its error and the action `세션 <n>개를 끝내고 업데이트`, `세션 <n>개를 끝내고 설치` or `세션 <n>개를 끝내고 사용`, by the action of the held entry, which runs `core.plugins.update`, `core.plugins.install` or `core.plugins.enable` with `{plugin, end: true}`. `<n>` is the sum of the `sessions` of the plugin's sidecars; the action is absent while a `sessions` is `null`.

Below the rows, a dashed card titled `플러그인 찾아보기` says `카탈로그 <N>개 중 <M>개를 더 설치할 수 있다. 분류·만든 이로 거르고, 설치 전에 필요한 것을 확인한다.`, where `<N>` is the catalog count and `<M>` the number of catalog plugins that are not installed. The button `찾아보기` (primary, search icon) runs `core.settings-tab.nav {page: "browse"}`. When no row matches the filter, the card of the rows shows `맞는 플러그인이 없다.` with the padding of a setting row.

The card is one line of two parts: the title and its text on the left, and the button on the right. The title is bold, in the 12.5-point size of the declared metric set-text. The card has a dashed border of the line token and a radius of 10 points, 14 points of space above it, 12 points of padding above and below and 14 points at the start and the end, and 12 points between its two parts.

### Browse

The page 찾아보기 has the title `플러그인 찾아보기` and the description `카탈로그 <N>개. 분류를 고르고, 하나를 누르면 설치 전에 자세히 본다.` It has no scope control. The page is the declared page `browse` of `workbench.json`; its section `플러그인 찾아보기` has no description, as the design draws no group description on Browse; the page head shows the description with the catalog count `<N>`.

- The Search ([controls](#controls)), placeholder `이름, 기능, 만든 이로 찾기`, runs `core.settings-tab.browse {query}`. It matches the name, the id, the package, the description and the maker of a catalog plugin.
- The select `정렬` sits on the line of the Search. It chooses `installs` (설치 많은 순), `updated` (최근 업데이트 순) or `name` (이름 순) and runs `core.settings-tab.browse {sort}`.
- The chips (element `core.settings-tab.browse-category`) sit on the line under the Search, in the box `core.settings-tab.browse-categories`, which wraps them. They are `전체` and the ten plugin categories of `categoryLabels` in `workbench.json`, in the order in which that declaration lists them (`agent`, `terminal`, `edit`, `web`, `git`, `lang`, `data`, `side`, `theme` and `tool`, the order of the design). The declaration's order is the only source of the chip order. Each chip shows the count of the catalog plugins of its category that the search, the segment and the switch keep. A chip with no such plugin is disabled, except `전체`. The chip of the chosen category is on. A press runs `core.settings-tab.browse {category}` with `all` or the category name.
- The segment with the choices `모두`, `공식` and `커뮤니티` (element `core.settings-tab.browse-maker`) runs `core.settings-tab.browse {maker}` with `all`, `official` or `community`. `official` is a catalog plugin whose maker is `soksak`; `community` is every other one.
- The switch `설치한 것 숨기기` (off by default) runs `core.settings-tab.browse {hideInstalled}`. Its name stands as text after it, `u-4` apart, at `set-text-sm` in the fg2 token.
- The count line shows `<N>개` and, while a query, the segment, a chip or the switch filters the list, `<matched>개 / <N>`, where `<matched>` is the number of catalog rows that the filter keeps, not the rows of the first page (the design's count).

Each row is one catalog plugin. It shows the name (a button, bold), the badge `<id> 필요` (warn) when a dependency is not installed, the description on one line that ends with an ellipsis, and the meta line of categories, maker, installs and update date that the sort paragraph below gives. The rows stand in a card as the rows of [Installed](#installed), with the same columns, and the line of no match stands in it. The right side of the row shows:

- `설치` (primary, sm, plus icon) when the plugin is not installed. It runs `core.plugins.install {plugin}`. The dependencies of the plugin install with it, as [dependencies](plugins.md#pluginjson) states.
- The badge `설치됨` (ok) when the plugin is installed and enabled.
- The badge `설치됨 · 꺼짐` (neutral) when the plugin is installed and disabled.

Clicking the row runs `core.settings-tab.plugin {plugin}`, which opens the plugin page with the back link `찾아보기`.

The list shows 30 rows at once. When more rows match, the button `<n>개 더 보기` shows, where `<n>` is the number of rows that the press adds: 30, or fewer for the last rows. The button (secondary, md) stands under the card, at its start, and runs `core.settings-tab.browse {more: true}`. When no row matches, the page shows `맞는 플러그인이 없다.`

The rows are sorted by the select `정렬`: `installs` (설치 많은 순: the highest install count first), `updated` (최근 업데이트 순: the newest update date first, a row without a date last) or `name` (이름 순: the [name order](#installed) of the name). A tie in installs or in the update date is ordered by name. The default is `installs`. The install count is the plain count below 1000, else thousands with one decimal below 10000 and none from 10000 on, such as `1.2k` and `12k`. The registry index lists the maker, the categories, the update date and the installs of each plugin, and the page filters by the maker. Rows show only the fields that the manifest and the index provide. A row of Browse shows its name with the badge `공식` when the maker is `soksak`, the badges `<id> 필요` of its missing dependencies, its description, and the meta line `<category labels> · <maker> · 설치 <installs> · 업데이트 <date>`, where the category labels are those of the registry entry and show only while the chip `전체` is chosen, the maker is its maker, the installs are the count of the registry entry in the form `1234` below 1000, `1.2k` below 10000 and `12k` from 10000 on, and the date is the relative day of its update date counted from the current day, in the forms of the project list: `오늘`, `어제`, `<n>일 전` within the last week, and `<M>월 <D>일` for older days; a part without a value is left out. When the registry lists no version of the plugin that fits the running core, the meta line ends with `core <running>에 맞는 버전 없음`. A registry entry whose update date is not a day of the form YYYY-MM-DD refuses the plugin rows: the state read fails, and its error names the plugin, the date and the form. An installed or registry version that is not x.y.z fails the update check: the settings tab closes and the error of the comparison shows in the error display.

`core.settings-tab.browse` and `core.settings-tab.search` change the state of the tab in the order below. The parameter check of every registry ([command parameters](exposure.md#command-parameters)) runs first, so the tab never runs a request with a member that the params schema does not allow; each refusal has the code -32602 (invalid params) and changes no member of the state:

| Command | Request | Refusal |
| --- | --- | --- |
| `core.settings-tab.browse` | `query` that is no text, `hideInstalled` that is no boolean, `maker`, `category` or `sort` outside its choices, `more` that is no boolean, or a member that the schema does not name | the refusal of the parameter check, such as `invalid params for core.settings-tab.browse` |
| `core.settings-tab.browse` | `more: false` | `more must be true` |
| `core.settings-tab.search` | no `query` | `command core.settings-tab.search: parameter query is required` |
| `core.settings-tab.search` | `query` that is no text | `invalid params for core.settings-tab.search` |

A request that the table does not refuse sets each member that it names, and every member but `more` shows the first 30 rows again; the status `core.settings-tab` reports the five choices in `browse` with `query`, `hideInstalled`, `maker`, `category` and `sort`. The cases `browse` and `search` of `docs/spec/cases/settings-tab-commands.json` hold these rules, and the page, the mygo workbench and the gpuikit workbench run them.

### Plugin page

A plugin page has one head: the back link above, the title (the plugin name), the description, and the row `사용` with its switch and its version. The title is shown once, and the head holds no other title. The name, id, version, description, sections, settings, accounts and categories come from the loaded manifest. The latest version and the revocation come from the registry index ([registry index](installation.md#registry-index)). The description of the registry entry stands in only while no manifest is loaded. The plugin page of a plugin that only `installed.json` lists has the plugin id as its name and no description. The description line of the plugin is the element `core.settings-tab.plugins.about`, and it shows only when the plugin has a description.

Before installation the page shows:

- A card row with the [Mark](projects.md#mark) of the plugin, the name, the badge `공식` (neutral) after the name when the maker is `soksak`, the meta line `<package or key> · v<latest>` and the button `설치` (primary, plus icon). When a required plugin is not installed, the button reads `<필요 이름>와 함께 설치`, with the names of every such plugin joined by `, `. The required plugins are the `dependencies` of the plugin row ([plugin state](installation.md#plugin-state-and-commands)), in their order.
- The info rows, each a setting row with the label in its label area and the value at the end of its control column, at `set-text-sm` in the fg2 token:

| Label | Value |
| --- | --- |
| `분류` | The label of the plugin category of the registry entry, or `—` when the index lists none |
| `만든 이` | The maker of the registry entry, with ` (공식)` when it is `soksak`, or `—` when the index lists none |
| `설치 수` | The install count of the registry entry, in the form of [Browse](#browse) |
| `업데이트` | The relative day of the update date of the registry entry, in the forms of the project list, or `—` when the index lists none |
| `필요` | The names of the `dependencies`, in id order, with the badge `있음` (ok) when installed, `함께 설치됨` (warn) when installed with the plugin, else `없음` |
| `사이드카` | The name and the range of each sidecar, or `없음` |
| `더하는 것` | `사이드바 섹션 <n> · 설정 <n> · <기여>` from the loaded manifest, or `—` when no manifest is loaded |

- The line `설치하면 왼쪽 ‘설정이 있는 플러그인’에 들어오고, 이 페이지에 그 설정이 나타난다.` under the box, the note `settingsSectionNote` of the component set.

Every case of `docs/spec/cases/settings-plugin-preview.json` gives, for one plugin state, the rows of 찾아보기 with their texts and their action, and the page before installation of a catalog plugin with its card row, its info rows and its note; the page, the mygo workbench and the gpuikit workbench run the cases.

After installation the page shows an info card with these rows:

- `사용`: the switch `<이름> 사용`, which runs `core.plugins.enable` or `core.plugins.disable`. The meta line reads `<분류> · <패키지> · 설치 <버전>` and then ` · 최신` or ` · 배포 <버전>`, then the sidecar, and then the contributions of the plugin, each as `<point> <n> · <state>` with the label of its state (`연결됨`, `제공자 없음`, `version 불일치` or `오류`), joined by ` · `. The badge `개발 빌드` shows as in the list. The button `<배포 버전>로 업데이트` (sm) shows when an update exists and runs `core.plugins.update {plugin}`.
- `필요`: this row exists only while a plugin named in `dependencies` is not installed. It shows the warning line `필요한 <이름>(<키>) 플러그인이 설치되어 있지 않다.`, in the warn color with the warn icon before its text, in place of the caption that other rows show under their name, and the button `<이름> 설치` (primary, sm), which runs `core.plugins.install {plugin}` for that plugin.
- `제거`: the description `설정 값은 남겨 두고, 다시 설치하면 이어서 쓴다.` and the button `제거…` (danger, sm). Pressing it shows the buttons `취소` (ghost, sm) and `제거` (danger, sm). `제거` runs `core.plugins.remove {plugin}` and returns to 설치됨.

The held action and the error line of the plugin row also appear on the plugin page, in the `사용` row. The parts of the control column of a row stand in it as those of every setting row: in a line that wraps, at its end.

The info card shows one line for each contribution of the plugin: `<point> 기여 <n>: <state>`, where `<n>` is the number of the entry in the plugin's `contributes`. The lines are the first lines of the box of the card, each with the padding of a setting row. The line is the element `core.settings-tab.plugins.contribution`, and its state is `연결됨` (connected), `제공자 없음` (provider-missing) or `version 불일치` (version-mismatch). An invalid contribution shows `<point> 기여 <n>: <reason>` in place of the state, and the same text goes through the error display path, which marks it as an error; the error is withdrawn when the contribution becomes valid.

After the info card, the page shows these groups in this order: `계정`, the sections of the declared settings pages (or `설정`), `섹션`, `창 사이드바`, `카드 사이드바`. A group shows its title and its description: `계정` `에이전트 CLI 계정.`, `설정` `플러그인이 선언한 설정.`, `섹션` `이 플러그인이 사이드바에 제공하는 섹션.`. The group `설정` shows only when the plugin declares no settings page, with the line `이 플러그인에는 설정이 없다.`. The other groups do not show when they are empty.

The group `계정` is shown for a plugin that declares [accounts](plugins.md#accounts). The account list has one row per account, with the element `core.settings-tab.account` and its `id`. The row shows the account identifier in monospace, the kind value (`claude` or `codex`, in monospace, with the kind label as its tooltip, the element `core.settings-tab.account-kind-value`), the login state as a badge (`로그인 중` with tone acc while the login runs, `로그인됨` with tone ok and the caption `<until>까지` when `until` is set, or `로그인 안 됨` with tone neutral and the small button `로그인`), and the usage line. The buttons `취소` and `로그아웃` follow the login state, and the small ghost icon-only Button (`size` sm, 24 points) with the design icon `settings-close`, titled `<id> 계정 제거`, removes the account in place of the text `삭제`. Their elements are `core.settings-tab.account-login`, `account-login-cancel`, `account-logout` and `account-remove`. The source caption of a login is the element `core.settings-tab.account-source`, with the source text as its label. An account has no rename. The last row, 새 계정, holds a field with the placeholder `새 계정 식별자` (`core.settings-tab.account-id`), a select of the CLI kinds (`core.settings-tab.account-kind`) and the button `추가` (`core.settings-tab.account-add`), which is disabled while the field is empty or holds an identifier outside the form `^[a-z0-9_-]{1,40}$`. The field is in monospace, the select is 110 px wide through the token `set-account-kind-w`, and the button is the primary button with the plus icon. A rejected identifier shows the line `소문자, 숫자, _ - 만 쓸 수 있다.` or `이미 있는 식별자다.` under the field. The commands of the group are `core.accounts.add`, `core.accounts.remove`, `core.accounts.login`, `core.accounts.login-cancel` and `core.accounts.logout`, each with `{plugin, ...}`. The scrolling pane of the page is the element `core.settings-tab.pane`. The kind select of the new account row selects the first kind of the declaration until the person chooses another kind. An account whose kind the declaration no longer names shows its kind value as its kind text.

The settings pages that the manifest declares show their sections in declaration order, each a Section with its label and its description, and each item drawn with the component that it names, as a [declared page](#declarations) draws it. A keyed item stores its value under `<plugin>.<key>`, and its `dependsOn` names a key of the same plugin. The label and the description of a declared page do not show on the plugin page. A search result and the redraw of a changed key draw a plugin row from the same item.

The group `섹션` shows the names of the sections that the plugin declares as read-only chips.

The group `창 사이드바` has the description `이 플러그인의 탭이 포커스 카드의 활성 탭인 동안 쓰는 창 사이드바. 세트를 고른 변만 바뀌고, 위에 있는 줄부터 자리를 잡는다.` It shows the four-row list of the sidebar group of the 작업 공간 page without the switch: the number, the side name, the project badge, a set select and the buttons ↑ and ↓. The set select runs `core.settings.link {place: "window-<side>", plugin, set, scope}`. The order runs `core.settings.change {key: "<plugin>.win.order", value, scope}` with the whole new order. In the project scope a row whose link or whose order the project overrides shows the badge `<project> 값`. Under the box, when the project overrides the order, the badge `<project> 순서` (acc) and the button `지우기` (reset icon) show; the button runs `core.settings.reset {key: "<plugin>.win.order", scope: "project"}` and removes the project order alone. The design (sideGridC) draws this line under the card, and the line resets no link. The default order is `left`, `right`, `top`, `bottom`.

The group `카드 사이드바` has the description `카드 안쪽 네 변. 세트를 고른 변만 보이고, 위에 있는 줄부터 자리를 잡는다. 순서는 이 플러그인의 카드에만 적용된다.` It works the same way with `card-<side>` links and the key `<plugin>.card.order`. It is shown for a plugin with a surface.

Both groups draw their titles in the foreground colour at 12 points in weight 650 and their descriptions at 11.5 points. Their rows stand in one card with a border and a background, with the geometry of the Order list below, and a group draws no separator after it. A window row whose side the workspace hides shows the note `포커스 동안만 보임` beside its name while the plugin links a set to that side.

Every plugin has the window selectors and the card selectors that its declaration allows. The plugin declares its own settings, sections and accounts, and the core page names no plugin and no plugin setting.

### Plugin commands

`core.plugins.install`, `core.plugins.update`, `core.plugins.remove`, `core.plugins.enable` and `core.plugins.disable` take `{plugin}` and run the host call `pluginsRun` with their action. `core.plugins.install`, `core.plugins.update` and `core.plugins.enable` also take `end: true`, which they pass to `pluginsRun`. A command fails with -32602 (invalid params) when `plugin` is not a non-empty string or when `end` is present and not `true`. It fails with the host error when the operation fails or another operation runs, and with "plugin operations need a native host" without a host. A command records its operation in `core.plugins` before it calls the host, and its result after the call.

`core.plugins.apply` asks for each modified tab of the window and starts its workbench again as [applying a change](installation.md#applying-a-change) states. It answers `{reloaded: true}` before the new start, and `{reloaded: false}` when a tab is kept.

`core.plugins.replace {sidecar}` runs the host call `sidecarsReplace` ([persistent services](persistent-services.md#updates)). It fails with -32602 (invalid params) when `sidecar` is not a non-empty string and with the host error when the replacement fails.

`core.plugins.registry {index}` runs the host call `pluginsUseRegistry` and reads the plugin state again. It fails with -32602 (invalid params) when `index` is not a non-empty string, and with the host error when the index cannot be read or checked.

`core.plugins.update-all` takes no parameters. It runs the host call `pluginsRun` with the action `update` for each plugin with an update, in id order, one after the other. It reads the plugin state again after each, and it stops at the first failure with the host error. It fails with "plugin operations need a native host" without a host and when another operation runs, and it does nothing when no plugin has an update.

`core.plugins.browse` opens the settings tab on 설치됨. `core.plugins.show-updates` opens the settings tab on 설치됨 with the filter `updates`, and scrolls the list to its top. The window bar has no update control ([window tools](external-sidebars.md#window-tools)): the menu badge of 설치됨 shows the number of updates, and the filter choice `업데이트 <n>` lists them.

The host's plugin state reads and the outdated sidecar reads run when the page is shown, after each `plugins-changed` event and after each `sidecars-changed` event. A read that finds what the page holds draws nothing.

Without a host, as in the browser application, the page has only the loaded plugins, each as `loaded`, and no action.

## Declarations

A settings page is a JSON declaration. Core pages are the `settingsPages` array of `packages/workbench/workbench.json`, and no other member of the file declares their groups or rows: a declaration whose `rows` member holds `groups` is refused with `workbench.json: rows.groups is not read; the core pages are declared in settingsPages`. Plugin pages are in `plugin.json` under `settings`, an array of pages. The menu groups of the core are the `settingsMenu` array of the same file, in order: `[{ "id", "label", "pages" }]`, where `pages` lists the ids of the pages of `settingsPages` that the group shows. The core declaration check validates both arrays; the plugin reader does not read them. A page has this form:

- page: `{ "id", "label", "title"?, "description", "scope"?, "sections" }`. `title` is the head title of a core page, required in `settingsPages` with 1 to 40 characters and refused in a plugin page, which draws its plugin name. `scope` is `"global"` when the page belongs to the computer and not to a project; the page then shows the badge `전역 전용`.

The page head grows with its content, with the padding of the design head (16 points above, 24 at the sides, 14 below); it has no fixed height. It ends with a rule line of the border width in `rule` above the pane, the border-bottom of the design head (`.c-head`).
- section: `{ "id", "label", "description"?, "items" }`. The section label and its description are the boundary label between groups.
- item: `{ "component", "label", "description"?, "key" | "source", "default"?, "values"?, "min"?, "max"?, "step"?, "unit"?, "dependsOn"?, "validate"?, "command"?, "commands"?, "scope"? }`.
- The choices of a core setting are the values that its store accepts ([values](#values)). For `language` they are `auto` and the `menuLanguages` of `workbench.json`. Each accepted choice needs a value of the item with its label: an accepted choice without one fails the build of the page, and a declared value that the store does not accept is not offered.

An item names its component from the [component set](#controls). An item has `key` (a stored setting) or `source` (a host status or a host-computed value), never both. An item with `scope` `"global"` is global only: in the project scope its control is disabled and shows the badge `전역 전용`, as a page with that scope does. An item `scope` needs a `key`. An item `dependsOn` is a string that names the key of a Toggle of the same page, a key of the same plugin on a plugin page: the item is indented under that switch and is disabled while the switch is off ([dependency and validation rules](#dependency-and-validation-rules)). A data component (Status, Badge, Chip) needs its `source`. The reader refuses each of the following with an error that names the file, the page, the section and the item:

- `settings` is not an array of pages. A flat map of setting names to declarations is refused, and the error states that the flat form is removed;
- a page has no `description`, or a page or a section has a field outside its form, an `id` that is not a lowercase name, a `label` outside 1 to 40 characters, a `description` outside 1 to 200 characters, a `scope` other than `"global"`, no section, or `items` that is not an array;
- an item is not an object, or has a field outside the item form;
- a `component` outside the component set; SetEditor, which SetList draws under the row of the edited set, is not a page item and is refused the same way;
- a component whose `source` is a core status (LookPreview, SetList, SetupStatus, PluginHead, InstalledList, BrowseHead, BrowseRow and PluginRow), in a plugin item. A plugin item reads only the statuses that its plugin declares, so the reader refuses it with `component <name> reads a core status and is not allowed on a plugin page`;
- a `label` outside 1 to 40 characters, or a `description` outside 1 to 200 characters;
- a `key` that is not a setting name (lowercase words separated by dots), or an item with both `key` and `source`;
- a `source` that is not a non-empty name;
- a data component without `source`, or a keyed component (Toggle, Segmented, Select, Text, Number, Slider, Order, Theme, Folder) without `key` or `source`;
- a keyed item with a `key` and no `default`; the one exception is a category select, which takes no `default` (below);
- a plugin item whose `default` is a theme token, `{ "theme": "<token>" }`: only a core declaration names a theme token, and a plugin declares none;
- a `category` on a component other than Select, or a `category` that is not a plugin category of core;
- a category select with a field outside `key`, `label`, `description`, `category`, `scope`, `dependsOn` and `validate` (among them `default`, `values`, `icons`, `min`, `max`, `step`, `unit`, `placeholder` and `command`), each refused as an unknown field;
- a Toggle with a `source` and no `command`; a Button with no `command` unless `disabled` is true, or with a `variant` or `size` outside its values, with an `iconOnly` that is not a boolean, or with `iconOnly` true and no `icon`; a Badge whose `tone` is not one of `ok`, `warn`, `err`, `acc` or `neutral`; a Chip with neither `values` nor `source`, with no `command`, or with a `remove` that is not a boolean; a Search with no `command`, a `placeholder` that is not a text, or a `shortcut` that is not a name;
- a prop of a component that does not take it, refused as an unknown field: `values` and `icons` (Segmented, Select and Chip for `values`; `icons` only Segmented), `min`, `max`, `step` and `unit` (Number and Slider), `kind` and `maxLength` (Text), `placeholder` (Text and Search), `shortcut` (Search), `remove` (Chip), `tone` (Badge), `variant`, `size`, `icon` and `disabled` (Button), and `commands` (the components of the [controls](#controls) that name commands);
- an item `scope` other than `"global"`, or an item `scope` with no `key`;
- an item `dependsOn` that is not the `key` of a Toggle of the same page, refused with `dependsOn must name the key of a Toggle of the page`;
- a Folder with no `command`, a `command` that is not a name, or a `default` that is not an absolute path or a path that starts with `~/` of at most 2048 characters;
- a Search `shortcut` that no entry of `shortcuts.json` declares as its `command`;
- an AccountList without a `source`, without five `commands`, or with a position whose name the plugin does not expose in `exposes` (a core item: the core option does not declare it), refused with the position and the name;
- a core theme default whose token is not a shape or color key that every theme of the catalog declares;
- a Segmented `icons` whose key is not one of its values, or whose value is not a name of the icon map of `workbench.json`; a Button `icon` that is not a name of that map; a Text `placeholder` that is not text;
- a component of the data set with `commands` that is missing, empty, or lists a name that is not a command name;
- a Segmented or a Select without `values`, a Segmented with fewer than 2 or more than 3 values, a Select with fewer than 2 values, values that are not all distinct non-empty strings or all distinct finite numbers, or a `default` that is not one of the values;
- a Toggle `default` that is not a boolean; an Order `default` that does not hold the four sides, each once; an Order `rowControls` that is not a list of `"toggle"` and `{"select": "sidebar-sets", "prefix"}` entries, where the prefix is a text, or a `note` other than `focus`; a `shortcuts` that is not a boolean, or one that a plugin declares (refused as an unknown field); a Theme `default` that is not a theme name;
- a Number or Slider whose `min` or `max` is not an integer, whose `min` is not below `max`, or whose `default` is not an integer from `min` to `max`; a Slider also needs an integer `step` and a `unit` that is not empty;
- a Text whose `kind` is not `text` or `address`; a Text of kind `text` without an integer `maxLength` of at least 1, or whose `default` is not a non-empty string of at most `maxLength` characters; a Text of kind `address` with a `maxLength`, or whose `default` is not empty or an `http` or `https` address of at most 2048 characters.

The declared keys of a plugin are the `key` of every item of every section of every page; an item with `source` declares no key. A background entry of `plugin.json` names a declared key in its `settings` map: an undeclared name is refused with `plugin <id> background: setting <name> is not declared by the plugin`. A key that two items of one plugin declare is refused with `plugin <id>: setting <key> is declared twice`. A `settings` value of the environment declaration for a key that no item declares is refused with `plugin <id>: environment setting <name> is not declared by the plugin`, and the first such name in sorted order is reported. Each keyed item lowers to one setting, and the settings store, the unit keys and the defaults of the environment read that one lowering. A `Search` item of a plugin page draws the search field of the settings tab with its `placeholder`, and each change runs its `command` with the text as `query`. The text is the draft of the settings tab, kept in memory under the plugin id, the page id and the position of the item in the page; it is not written to a file. The mygo host refuses a plugin whose settings page names a component that mygo does not draw yet: the plugin is not loaded, the others start, and the error `settings: plugin <id> page <page> item <n>: component <name> is not drawn on mygo` is shown, where `<n>` is the position of the item among the items of the page.

A core keyed item of any keyed component may take `{ "theme": token }` as its default in place of a value: the theme supplies the value, so the value checks of that component do not apply to it. Icon names, shortcut names and theme tokens are checked against the core declarations. The core declaration check runs the reader of plugin-api with the core declarations as its option, so a core item and a plugin item follow one rule. Without that option a plugin's theme default is refused, and sok checks the names of a plugin item at install against the same declarations. The sok Go reader embeds copies of `workbench.json` and `shortcuts.json` that `packages/sok/go/src` holds; `check-exposure` fails when a copy differs from its source, and `node scripts/check-exposure.mjs --write` rewrites the copies. The Rust reader includes the two sources with `include_str!`.

A declaration has no code: a page that needs a special part names a component of the set and feeds it from a declared `source` and declared `commands`.

## Controls

Every button of the tab that the design draws as `UI.button` is the Button of the component set: the folder choice, the setup actions, the plugin and account actions, the rule fix and the actions of Installed and Browse. A menu item, the name of a catalog entry and a chip are other objects and no Button.

One object has one component: no two modules of the component set export a function of the same name, and `make check-components` fails when two do. `settings-controls.js` composes the components of `settings-components.js` (the row, the choice, the reset control and the scope marks) and draws no Button, Badge, Chip, Toggle or Slider of its own; the applied chip of a project override is `appliedChip` and the name of a catalog entry is `entryName`. Every one-line field of the tab is the field of the Text, `textInput`; the identifier field of a new account, whose error the page computes, composes it with its own command.

The settings tab draws each item with the component that its declaration names. The component set is fixed. Every component has one of the props and limits below, and every command runs through the shared binder ([exposure](exposure.md)). Every switch of the tab, on a core page, in a plugin head and in the catalog head, is the Toggle component: a button with the role `switch` whose `aria-checked` holds its state, drawn in the accent.

A disabled control takes no press and dims at its own disabled opacity, not at the opacity of its row: a Button and a Toggle at `set-disabled-opacity` (.45), a Select at `set-input-disabled-opacity` (.5). The row of a disabled control is not dimmed, so its label keeps the full opacity.
A disabled Stepper dims its whole box at `set-input-disabled-opacity` (.5).
A Stepper button at its bound is disabled and dims at the alpha step `alpha-7` (.35) of `controlsStepButton` ([components](components/controls.json)); inside a disabled Stepper it dims at that step over the `alpha-5` of the box, as the design draws `.c-step:disabled` inside `.c-stepper.is-disabled`. The number of a disabled Stepper and of the value box of a disabled Slider draws no opacity of its own and shows at the `alpha-5` of its box, so the box dims once, as `.c-stepper.is-disabled` and `.c-input:disabled` of the design do.

| Component | Props | Limits | Command |
| --- | --- | --- | --- |
| Section | a declared section: `id`, `label`, `description`?, `items`, `rules`? | the group of the design: the title, the description, which wraps within `w-reading` (600), the rows in one box, and no separator line; a component that draws its own card, such as an Order, sits inside the box, as the side list of the design's sideGridC sits in its `.c-card`; a part that the design draws under the box, such as the shortcut line or a fix button, follows the box. Every section of the tab, on a core page, a plugin page, a declared page, the sets page and the search result, is a Section; a section without a title is the plugin information box under the page head; `rules` is a list of rules over the Slider items of the section: `{ "rule": "minBelowMax", "min": <key>, "max": <key> }` shows the line that the minimum is below the maximum, and `{ "rule": "inRange", "key": <key>, "min": <key>, "max": <key>, "fix": true }` shows the line that the value is outside the range, with the fix button when `fix` is true; each key names a Slider item of the section, and the lines follow the box | none |
| Toggle | `key` or `source`, `command` | a boolean value | `core.settings.change {key, value, scope}`, or `command` when `source` is set |
| Segmented | `key`, `values`, `icons`? (a map from a value to a name of the icon map of `workbench.json`), `warnIf`? and `warn`? | two or three values, in the declared order; the values are all text or all finite numbers, the type of the setting (a number setting takes numbers, such as decimal sizes); `warnIf` is one of the values and `warn` is 1 to 200 characters, and the two go together | `core.settings.change {key, value, scope}` |
| Select | `key`, `values` or `category`, `warnIf`? and `warn`? | two or more values, one option per value in the declared order, all text or all finite numbers; `warnIf` and `warn` follow the rule of Segmented; a `category` select takes no `default`, `values` or range prop and lists the loaded and enabled plugins of the category by name ([plugin categories](plugins.md#plugin-categories)) | `core.settings.change {key, value, scope}` |
| Text | `key`, `kind` (`text` or `address`), `maxLength` (required for `text`, none for `address`), `placeholder`?, `validate`? (a function of the typed value that gives the message shown while typing) | one line; stores its value on Enter and on blur. A value that `validate` gives a message for is not stored: the field keeps the typed text, shows the message as the element `core.settings-tab.text-error` and runs no command. An `address` is empty or an `http` or `https` address with a host and of at most 2048 characters; another address is refused the same way: while the text of the field is not an accepted address, the field shows the line `http:// 또는 https:// 로 시작` under it. A field with `maxLength` holds at most that many characters, Unicode scalar values ([text limits](text-limits.md#unit)): a longer typed or pasted text keeps its first `maxLength` characters, and a text that an input method composes is cut only when the composition ends, so a composed syllable is never split | `core.settings.change {key, value, scope}` |
| Number | `key`, `min`, `max`, `step`?, `unit`? | a stepper `− value unit +` in one 28-point box; an integer from `min` to `max` | `core.settings.change {key, value, scope}` |
| Slider | `key`, `min`, `max`, `step`, `unit` | all four required; `min` is below `max`; the value is an editable number, a spin button, in a box of the design width with the unit after it, and a drag runs the command once at the release; typing in the box runs the same command | `core.settings.change {key, value, scope}` |
| Search | `command`, `placeholder`?, `shortcut`? (a command name: the `command` of an entry of [shortcuts.json](../../packages/workbench/shortcuts.json) that focuses the field, which the search field names as `core.settings-tab.find.focus` with the params `{item}`; the core declaration check and the sok install reader refuse a name that no entry declares; the hint shows the `key` of the entry in the key text of the platform ([keyboard shortcuts](exposure.md#keyboard-shortcuts)), such as `⌘F` on macOS and `Ctrl+F` on Linux and Windows, and no hint while the key is empty; entries of the name with different keys are an error) | one line; runs `command` with the typed text as `{query}`; `command` is required; an input of type text with the search icon at its start and the hint at its end, and no clear control, since the design draws none; each host draws it from the spec: the box `controlsSearchBox`, the element `core.settings-tab.search-box` keyed by the element name of its field or by the item `command` of `core.settings-tab.item-search`, draws the field height, the edge border, the hover and the focus of the field, and holds the icon `controlsSearchIcon` its border and `u-4` inside its start, the bare field `controlsSearchField` `u-3` after it and the hint `controlsSearchKey` with its text `controlsSearchKeyText` `u-3` before its end, which lays the hint after the field instead of over it; Escape empties a field with a text and runs `command` with the empty text; a Search of a plugin page is the element `core.settings-tab.item-search` with its `command` as the key, and the menu search field `core.settings-tab.find` belongs to the core | the item `command` |
| Badge | `source` | `tone` is one of `ok`, `warn`, `acc`, `neutral` or `err`, the tone of the design's `.t-err` | none |
| Chip | `values` or `source`, `command`, `remove`? | one chip per value; `remove` is a boolean, and a removable chip runs its `command` with the value of the chip for the × | the item `command` |
| Order | `key`, `rowControls`? (a list of `"toggle"` and of `{"select": "sidebar-sets", "prefix": "<place prefix>"}`), `note`? (`focus`), `shortcuts`? (a boolean, core declarations only) | the four sides, each once; a `toggle` is the switch of each side, key = the side name; a `select` is the link of `<prefix><side>` to a set, disabled while the toggle of the same side is off; `note` `focus` shows the focus note of [the plugin page](#plugin-page) on each window row; `shortcuts` `true` draws the shortcut line and reset line of [the workspace group](#order-rows) under the box | `core.settings.change {key, value, scope}` with the whole new list; a `select` runs `core.settings.link {place, plugin, set, scope}` |
| Theme | `key` | a theme of the catalog; a core default `{ "theme": token }` names a token that every theme of the catalog declares | `core.settings.theme {name, scope}` |
| Folder | `key`, `command` | an absolute path of a POSIX system or of Windows ([absolute paths](hosts.md#absolute-paths)) or a path that starts with `~/`, of at most 2048 characters; shows the path, in the UI mono font at `set-text-xs` in the muted color, and a button that runs `command` with `{key, scope}`; the command stores the picked folder under `key`, such as `core.settings.choose-folder`; the environment check of plugin-api checks the stored value, and sok reads no stored value | the item `command` |
| AccountList | `source`, `commands` (five; the position gives the role: 1 add, 2 remove, 3 login, 4 login-cancel, 5 logout) | the accounts that `source` names; each row shows an account with its actions | the five item `commands` |
| Button | `label`, `command`, `variant` (`primary`, `secondary`, `ghost` or `danger`; default `secondary`), `size` (`md`, 28 points, or `sm`, 24 points with the padding `set-btn-sm-pad` at each side of a label at `set-text-sm`), `icon`? (a name of the icon map of `workbench.json`), `iconOnly`? (a boolean), `disabled`? | The label of every button has the weight `set-btn-weight`. `command` is required unless `disabled` is true; a button with `iconOnly` true is the square icon button: it draws its `icon` and no visible label, and its `label` is its title and its accessible name | the item `command` |
| Status | `source`, `commands` (required) | rows from the status of `source`; each row names its action by a declared command, such as `고치기` | the commands named by the rows |
| SetupStatus | `source`, `commands` (three, by position: check, install, change) | the setup parts of `source`, one row each with its state, file and action (`설치`, `고치기`, `끄기`, `켜기`), with the summary badge and the buttons `다시 확인` and `모두 설치` | the three `commands` |
| PluginHead | `source`, `commands` | the head of Installed: the update lines of the core and of the outdated sidecars, and the toolbar with the search, the filter with its counts and `모두 업데이트`; it draws its own rows, without a row of the item | six commands by position: 1 search, 2 filter, 3 update-all, 4 release (the release page of the core), 5 app-update (the core update), 6 replace (an outdated sidecar) |
| PluginRow | `source`, `commands` | one plugin row fed by one plugin of the catalog | the commands named by the row |
| InstalledList | `source`, `commands` | the installed plugins that the filter and the search keep, one `PluginRow` each, and the card that opens Browse; it draws its own rows, without a row of the item | six commands by position: 1 install (a missing dependency), 2 update, 3 enable, 4 disable, 5 open (the plugin page), 6 browse (the card) |
| BrowseHead | `source`, `commands` | the catalog head: the search, the segment of the maker, the sort, the switch that hides the installed plugins and the count line; it draws its own rows, without a row of the item | one command by position: 1 browse |
| BrowseRow | `source`, `commands` | the catalog rows that the head keeps, one row each, the line when no row matches and the button of the next rows; it draws its own rows, without a row of the item | three commands by position: 1 install, 2 open (the plugin page), 3 more (the next rows) |
| LookPreview | `source` | the two sample cards of the 모양 page, drawn with the applied theme | none |
| SetList | `source`, `commands` | the sets with their layout and their links, the editor of the set in edit under its row, and the button New set | the commands named by the rows |
| Toast | `text` | the status line of the foot: the text and the button 되돌리기 (ghost, `sm`) | `core.settings-tab.undo` |
| ChipOpen | none | the chip beside the project tabs: the gear and the label 설정 | `core.settings.open` |
| ChipClose | none | the close control of the chip with the icon settings-close, labelled 설정 탭 닫기 | `core.settings.close` |
| Caption | `text`, `className`? | one line of muted help text | none |
| Value | `text`, `mono`? | the read-only value of a row in one line in the text color, or in the mono font, which ends in an ellipsis | none |
| Choice | `text`, `current`, `label`? (`선택`), `description`?, `command`, `params`?, `expose` | one choice of a list as a row of a box: the text in the weight of a row label, which takes the rest of the row and wraps between words and inside a long word and is never cut, the description under it as a help caption, and the small Button `label` at the end of the row, primary for the current choice and secondary for another, which keeps one line and does not shrink; it has the padding and the dividers of the rows of a box and lays out by the width of the box as a row: below the breakpoint `row-stack` the Button stands under the text | `command` with `params` |
| SearchHead | `query`, `countLine`, `scope` | the title “<query>” 찾기, the count line, and the scope segment or the badge | none |
| PluginList | `rows` | the installed plugin rows of a search result | the commands named by the rows |
| BrowseCard | `count`, `names`, `query` | the count of the catalog plugins that are not installed, their names, and the button 찾아보기에서 보기 (secondary, `sm`) | `core.settings-tab.browse {query}` |
| SetConfirm | `set`, `uses` | the line “쓰는 곳은 “사용 안 함”이 된다.” or 삭제할까?, the buttons 취소 (ghost, `sm`) and 삭제 (danger, `sm`) | `core.settings-tab.confirm {kind, id, answer}` with `answer` `no` or `yes` |
| SetEditor | `source`, `commands` | the editor of the set in edit, drawn under its row by SetList, not a page item | the commands named by the rows |

A choice with `warnIf` shows the warning line `warn` under its control while its value equals `warnIf`: the warn icon before the text, the text in the warn token, as the `.set-help--warn` line of the design. A choice without `warnIf` shows no such line, and a plugin declares `warnIf` and `warn` for its own settings ([plugins](plugins.md#settings-declarations)).

An entry in a Number or Slider box is sent to `core.settings.change` as typed. The store refuses a value that is not an integer inside the range, and the refusal shows its text as the error of the tab; the box does not move the value into the range.

A data component of a plugin item reads a status that the plugin declares, as its surfaces or its state module send it, while the plugin page is shown; while nothing sends the status the component draws no value, and each sent value draws it again. The forms are: Badge `[{label, tone}]`; Chip with `source` `[{value, label}]`, the value a text or a number; Status `[{id, label, path, state}]` of texts, `state` one of `ok`, `diff`, `missing` and `error`, drawn with the badge `설치됨` (ok), `다름`, `없음` or `오류` (warn). A Status row whose state is not `ok` has the button `고치기`, which runs the first of the item `commands` with `{id}`. Each Status row is the element `core.settings-tab.status-row` with the key `<source>:<id>`, and the rows stand in one list named by the item label, the box `settingsStatusList` of the components spec, which draws the rule line between two rows. An entry with a member that its form does not name is outside the form. A value outside the form shows the error `plugin <id> status <name>: the <component> reads <form>, it has <value>` through the error display path and draws as no value, until a value of the form withdraws the error. Both hosts write `<form>` as one text: `[{label, tone}] with a tone of ok, warn, err, acc or neutral` for Badge, `[{value, label}] with a text or number value and a text label` for Chip, and `[{id, label, path, state}] of texts with a state of ok, diff, missing or error` for Status. `<value>` is the text that JSON.stringify gives the sent value: the members keep the order in which the surface sent them, with no space, no escape other than JSON.stringify writes, and the shortest text of each number; both hosts run the cases of `docs/spec/cases/source-refusals.json`. A number that a control shows, keys an element by or names a choice with is written as String writes it in JavaScript, such as `1e+21`, `1e-7` and `0` for `-0`; both hosts run the cases of `docs/spec/cases/number-texts.json`.

The layout of every row follows the rule table of the design file: a control is 28 points high, a small button 24 points, a row is at least 36 points high, and a row is a grid of the label with its description, and the scope chip, and the control in a column of 260 points. A wide control takes the full row. A Status row shows its badge in a column of 78 points, its title over its path, and its action at the end. The box of the rows of a Status has the role list and the label of its item, in every host, so a reader announces the rows as one named list.

The components that take the full row are `Theme`, `LookPreview`, `Order`, `Status`, `Chip`, `PluginHead`, `InstalledList`, `BrowseHead`, `BrowseRow` and `SetList`, as the design draws its chip rows (`.c-row.wide .c-chips`); a full row shows its label over its control, `u-4` apart. Every other component sits in the 260-point control column, and no item has a `wide` field.

The set editor uses the same controls: 이름 is a text field, 배치 a segment, the sections chips with × each, and `섹션 추가…` a select box. The buttons (`편집`, `삭제`, `새 세트`, `완료`, `찾아보기`, `설치`, `업데이트` and the rest) run actions and are not setting controls. The ▲ ▼ of a side row are the control of its order. The chips of the scope control select the scope and are not settings. A setting that has no control in this table, such as `sets`, `diagnostics.performance` and `diagnostics.log`, changes through its own command or through the settings file.

The settings tab defines this control set instead of rendering the tab with the form library at `~/Projects/polyspec/crudui`. That library compiles a form template, binds a record that the application submits as a whole, and keeps row identity, an undo history, `name`-based controls and its own event binding (`connectForm`). The settings tab applies each change at once through a declared command, every control names its command through the shared binder and carries an element name ([exposure](exposure.md)), and the host draws a copy of the control in which no listener runs ([native modals](native-modals.md)). The library's markup and binding meet none of these rules without a layer that rewrites its output, while the plugin setting declarations need only the forms of the table above, so adding the dependency is not justified.

Sizes and keys of the controls:

- An input and a select are 28 points high, a small button (sm) is 24 points high, and a row is at least 36 points high.
- A select box moves its highlight with ↑ and ↓, chooses with Enter, closes with Escape and leaves with Tab. Each option shows its hint at its end. The list opens upward when no room is below the control.
- A text field stores its value on Enter and on blur.
- A key press that changes a value runs the command of its control. A key that only moves the focus or the highlight runs no command.
- Every color of a control is a token of the applied theme. The tone of a badge is one of `ok`, `warn`, `acc`, `neutral` and `err`, drawn from the theme tokens: `ok` from `ok`, `acc` from `rail`, `warn` from `warn`, `neutral` from `fg2` and `err` from `no`, the token that the design's `err` value equals, as the design's `.t-ok`, `.t-acc`, `.t-warn`, `.t-neutral` and `.t-err` draw them. The ok icon of the foot and the dot of an enabled plugin in the menu use `ok` too. The text on an accent (`acc-fg`) is `#111111` when the WCAG relative luminance of the accent, computed from the sRGB channels, is above 0.4, else `#ffffff`.

### Shapes of the form components

`packages/workbench/components-form.js` draws the shapes of the form components: the elements, classes, texts and accessible names of the Surface, the Section with its fold, the Row, the Choice, the Caption, the Value, the Button, the Toggle, the Segmented, the Select with its list, the Text with its error line, the Badge, the Chip, the Toast, the KeyLine, the Path and a standalone icon, and the markup of the core icons and of the design icons. It imports nothing and draws in the document that it is given. `settings-components.js` and `settings-controls.js` draw these components through it and add the command and the element name of each operable element, so one object has one shape; the [view component kit](plugins.md#view-component-kit) of plugin-api draws the same shapes through the tracked copy of the module, with the rules of this stylesheet that name only its classes.

- **Fold.** A Section with `fold` `{folded, command, params, expose, end, summary}` makes its whole head row one button of the field height in the title heading: the core icon `chevron-right`, which turns down while the box is open, the title, which ends in an ellipsis, and the end slot of `end`, such as a count Badge. The design draws no fold, so the head takes the hover fill of the borderless buttons of the design (`.c-nav-i:hover`), the `bg4` background under the pointer, the focus ring of the buttons, `aria-expanded` and `aria-controls` naming the box, and its press runs `command` with `params` and `folded`, the other state. A folded section hides its box only: its title, its description and the parts after the box stay, and the end slot shows `summary`. A declaration names no fold: a page or a view gives it.
- **Text of several lines.** The field of a Text takes `multiline` with `rows`, two or more: a textarea of that many rows at the line height, whose content wraps and which grows downward by its handle; it stores its value on blur. The field is at least as high as its content, after each input and each change of its width, and hides its overflow, so it never scrolls and draws one resize handle: a field that scrolls draws a second handle in the corner of its scroll bar. The handle makes the field taller, never shorter than its content. A secret Text is one line.
- **Path and Surface.** A Path is a path in one line in the UI mono font at `set-text-xs` in the muted color, which elides its front and keeps the whole path as its title. A Surface carries the text color, the font and the size of `.settings-tab` and the line height and word break of the page, for a document that does not load `app.css`. The buttons of the component set state the focus ring and the inherited font of every button of the page (`app.css`) themselves for the same reason.

### Text layout

The components lay out their text by one rule, in the tab and in a view:

- A label, a button, a badge, a chip, a segment and an option keep one line and do not shrink (`white-space: nowrap`, `flex: none`).
- A title of a Section, the title of a fold, a row label, the value of a Select and a Path end in an ellipsis when they are wider than their place; a Path elides its front (`direction: rtl` on the box, the path in an isolated left-to-right run), so the end of the path, its file, stays.
- A caption, the description of a Section, the text of a Toast and a Text of several lines wrap, also inside a long word (`overflow-wrap: anywhere`).
- The UI mono font is the font of code only: a Path, a key box of a KeyLine, the hint of an option and a Text marked `mono`.

### Frame components

The frame of the tab is drawn by components that are not items of a declaration: a declaration that names one of them as an item component is refused as a component outside the set. Each one draws a part of the frame of the tab, and no page draws that part by hand.

| Component | Draws |
| --- | --- |
| Menu | the menu: its search field and its groups ([menu](#menu)) |
| MenuItem | one item of the menu with its icon, its label, and its badge, count or dot at the end; the selected item is marked |
| PageHead | the page head: the back link of a plugin page, the title, the description, the scope control and the folder caption ([page head](#page-head)) |
| Foot | the line of saving and the undo toast ([saving and undo](#saving-and-undo)) |
| MainColumn | the page head, the pane and the foot |
| Pane | the page or the search result; it returns to the top when its scroll key changes |
| KeyLine | a line of keys that wraps; each key is in a key box and its label follows it; it is the shortcut line of the workspace sidebar group ([order rows](#order-rows)) |
| OrderRow | an Order card as one row of a search result, drawn again for a change of its key ([search](#search)) |

### Special components

A special component draws the status of its `source` and runs the commands of its rows. The page Installed is the declared page `installed` of `workbench.json`, drawn in both hosts from its section and its PluginHead and InstalledList items, each of which runs the commands of its item. A held operation runs the command of its action (install, update or enable) of the InstalledList item, and the plugin rows of the search and the controls of a plugin page run the commands of that item as well. The page Browse is the declared page `browse`, drawn in both hosts from its section and its BrowseHead and BrowseRow items, each of which runs the commands of its item. Each name below is a status or a command of `exposure.json`, and the core declaration check verifies it:

| Component | Source | Commands |
| --- | --- | --- |
| LookPreview | `core.settings` | none |
| SetList | `core.settings` | `core.settings.sets.create`, `core.settings.sets.delete`, `core.settings.link`, `core.settings.sets.update`, `core.settings.sets.row` |
| SetupStatus (agent setup) | `core.setup` | `core.setup.check`, `core.setup.install`, `core.setup.change` |
| PluginHead | `core.plugins` | `core.settings-tab.search`, `core.settings-tab.filter`, `core.plugins.update-all`, `core.app.release`, `core.app.update`, `core.plugins.replace` |
| InstalledList | `core.plugins` | `core.plugins.install`, `core.plugins.update`, `core.plugins.enable`, `core.plugins.disable`, `core.settings-tab.plugin`, `core.settings-tab.nav` |
| BrowseHead | `core.plugins` | `core.settings-tab.browse` |
| BrowseRow | `core.plugins` | `core.plugins.install`, `core.settings-tab.plugin`, `core.settings-tab.browse` |
| PluginRow | `core.plugins` | `core.plugins.update`, `core.plugins.enable`, `core.plugins.disable`, `core.settings-tab.plugin` |

AccountList takes a `source` that names the status of the accounts (a plugin declares its own accounts; the agent page names `core.accounts`), and `commands` with five commands. The position gives the role: 1 add, 2 remove, 3 login, 4 login-cancel, 5 logout. Each name is a command that the plugin exposes in `exposes` (a core item names a command of the core option), and another name is refused with its position and name. The description of the account list is the description of its section.

BrowseHead takes one command, BrowseRow three, and PluginHead and InstalledList six each, with the roles of the table of components; another count is refused with `component BrowseHead needs the one command browse`, `component BrowseRow needs the three commands install, open and more`, `component PluginHead needs the six commands search, filter, update-all, release, app-update and replace` or `component InstalledList needs the six commands install, update, enable, disable, open and browse`.

The value that a `source` gives is read as follows. A `source` that gives `null` draws the empty state of its component: no rows and no badges, and no error.

- Badge: a list of `{label, tone}`, one badge for each entry; `tone` is `ok`, `warn`, `err`, `acc` or `neutral`, the tones of every Badge.
- Chip with `source`: a list of `{value, label}`, the form of the `values` of Segmented and Select; one chip for each entry.
- Status: the `parts` list of the value of `core.setup`; each part is `{part, file, state, reason?, error?}`, where `state` is `ok`, `missing` or `error`, and `reason` is `absent`, `differs`, `codex absent` or `codex differs`. A `missing` part with reason `differs` shows `다름`, one with reason `absent` shows `없음`, and a part with `error` shows its `error` text through the error display path, with the badge `오류` (tone warn).
- AccountList: the `accounts` list of the value of `core.accounts`, which is `{plugin, accounts}` or `null`; each account is `{id, kind, login, until, usage}`.
- PluginHead, InstalledList, BrowseRow and PluginRow read the `plugins` list of the value of `core.plugins`; LookPreview and SetList read the value of `core.settings`.

### Style writes

A workbench module outside the component set writes an element style only as its allowance below states. A look (colour, background, border, outline, radius, shadow, font, opacity, animation, transition, filter) is drawn by a component of the set, never by another module. `make check-components` (`scripts/check-components.mjs`) reports each style write that the allowance of its module does not cover, with its file and line, and fails until the write is moved into a component. A read of a style is not a write and is not reported. The component set is the web modules `components*.js`, `settings-controls.js` and `settings-components.js`, and the mygo files `components*.go`; they write styles without an allowance. The body of the workbench page `index.html` holds scripts only: `shell` of `components-shell.js` creates the shell of the page, which `shell-mount.js` mounts as the first import of the page, and `make check-components` reports any other element of the body. A mygo function or callback that takes a Painter paints, so it stands in a component file.

- The engine placement `spec-place.js` writes the geometry of a spec node, the rect of the layout engine (docs/spec/spec-layout.md#placement): `position`, `left`, `top`, `width` and `height` of the box of each drawn node, and the width of a leaf that it frees to measure. The rect of the engine is the only geometry a spec node gets, so no other module writes the position or the size of a spec node.
- Layout modules `plane.js`, `compositor.js`, `dialog-seat.js`, `device-grid.js` and `sidebar-sections.js` write the geometry that the layout computes at run time from the stored tree: `left`, `top`, `width`, `height`, `zIndex` and `transform` of cards, planes, drop rectangles, pickers and seats, and the layout tokens `--plane*`, `--p*` and `--section-height`; `compositor.js` also writes `clip-path` of the application background element, the paint clip whose holes are the rectangles of the native surfaces. No design value is written: a position computed from the layout is no object of the design, so the rule that every visible object is a component does not apply to it, while a look (a colour, a border, a size of a drawn box) is an object of the design and belongs to a component.
- Theme modules `settings.js`, `chrome-metrics.js` and `frame-text.js` copy the values that `workbench.json` declares to the document root: the tokens of the theme and metrics and `colorScheme`.
- Interaction state: `card.js` writes `cursor` and `userSelect` of the body while a drag runs, and `debug-ui.js` writes `visibility` of a card that a native modal hides. These states describe an input, not a look.

### Dependency and validation rules

- Every error line of the tab is shown through the error display path, which writes `error: <where>: <text>` to the application log ([exposure](exposure.md)). An invalid field shows its error line under the field. The field keeps the value that the person typed, and the stored value does not change.
- A rule across several fields shows its error line under the group, with a fix button when a fix exists. The width rules of [layout values](#layout-values) are the example.
- A section's `rules` is a list of `{rule: "minBelowMax", min, max}` and `{rule: "inRange", key, min, max, fix?}`. Each name is a Slider item of the same section. The plugin manifest reader refuses another rule kind, another field, or a name that is not a Slider item of the section, and names the section and the rule.
- A row error, such as a failed set section, and a part error of the setup state show their error line at the place of their row, through the same path.
- A badge of a state (`불러오지 못함`, `<id> 필요`) uses the tone warn or neutral, never err. The badges of a setup part (`설치됨`, `다름`, `없음`, `오류`, `사용 안 함`) take the label and tone of the state table in [agents](#agents), where `없음` and `오류` use the tone err. A missing setup part is drawn in the inline form of the error display path ([error presentation](exposure.md#error-presentation)) at its row, with the text `<part name> 없음`, with no toast; the inline form writes its record once, when it appears.
- A setting that depends on another is indented under it, as the sub row of the design (`.c-row.sub` of `docs/design/settings-projects-plugins.html`): its row starts `set-row-sub-pad` (36) inside the box of its section, and a branch line of the line width in the `line2` color runs from the line above the row down to the middle of the row, `set-row-sub-branch-x` (20) inside the row, and turns toward the row in a corner of `set-row-sub-branch-r` (5), `set-row-sub-branch-w` (9) wide; `workbench.json` declares the four measures. It is disabled while its parent is off: `memorySaverDelay` depends on `memorySaver`, and `problemToastDismissSeconds` depends on `autoDismissProblemToasts`.
- A text field of a set name with an empty value shows `이름이 필요하다.`. A text field of an account identifier shows `소문자, 숫자, _ - 만 쓸 수 있다.` for an invalid identifier and `이미 있는 식별자다.` for a repeated one.
- Names of the sides are `왼쪽`, `오른쪽`, `위` and `아래`. The text `상단` and `하단` is not used.

### Agents

The page 에이전트 연동 has the title `에이전트 연동`, the description `에이전트가 이 애플리케이션을 배우고 다루게 하는 항목.` and the badge `전역 전용`.

The group `계정` with the description `에이전트 CLI 계정.` holds one AccountList for each loaded plugin that declares [accounts](plugins.md#accounts). Each list is headed by the plugin name, and its source is the entry of the status `core.accounts` for that plugin.

The page shows the setup parts that let an agent on the machine learn and connect to the application ([agents](cli.md#agents)). The parts belong to the machine and the person, so the page is global only. The page reads the parts through the host call `setupState()`, which reports the user PATH registration and the other setup parts in the environment of the person's login shell. The page reads the parts when it is shown, when the window becomes the key window (`window-active`), after each `setup-changed` event and when `core.setup.check` runs. No timer reads them again.

The group 에이전트 연동 has one wide row `연동 상태`:

- The summary shows the badge `<n>개 중 <m>개가 다름` (warn, with a warning icon), where `<m>` counts the parts that are `differs` or `missing`. When every part is `ok` the summary shows `모두 설치됨` (ok, with a check icon).
- The button `다시 확인` (refresh icon, sm), element `core.settings-tab.setup-check`, runs `core.setup.check`.
- The button `모두 설치` (primary, sm), element `core.settings-tab.setup-install-all`, runs `core.setup.install {parts}` with the kinds `skill` and `mcp` that have a part that is not `ok`. It is disabled when no such part exists.

The summary is one line that wraps, `u-4` (8 points) apart: the badge at its start and the two buttons, in this order, after the free room of the line. The list of the parts stands `set-actions-margin` (10 points) under it.

Each part is one row, in part order, a row of a Status ([controls](#controls)) in one list named `연동 상태` (element name `core.settings-tab.status-row`): the state in the badge column, the name over the file, which ends with an ellipsis when the row is too narrow for it, and the action at the end. `끄기` is a small ghost button, and every other action a small secondary one:

| Part | Name | File | Actions |
| --- | --- | --- | --- |
| `path` | 명령 경로 | the `sok` of the application bundle | `끄기`, element `core.settings-tab.setup-change`, runs `core.setup.change {part: "path", enabled: false}` while enabled. While disabled the state shows `사용 안 함` and `켜기` runs the same command with `enabled: true` |
| `skill` | 스킬 | the skill file | `고치기` (state `missing` with reason `differs`) or `설치` (state `missing` with another reason), sm, each the element `core.settings-tab.setup-install`, which runs `core.setup.install {parts: ["skill"]}` |
| `mcp` | MCP 등록 | the registration file | `고치기` or `설치`, sm, each the element `core.settings-tab.setup-install`, which runs `core.setup.install {parts: ["mcp"]}` |
| `hook` | 훅 | the hook file | none; the install command does not take hooks |

The state badge is `설치됨` (ok, state `ok`), `다름` (warn, state `missing` with reason `differs` or `<kind> differs`) or `없음` (err, state `missing` with reason `absent`). A part in state `error` shows its error text through the error display path ([controls](#controls)), and a part `없음` draws its state in the inline form of the error display path at its row, with no toast, so the application log receives `error: setup:<part>:<file>: <part name> 없음` once. A part that does not apply has no row. When no row exists, the page shows in place of the list `이 컴퓨터에서 설정할 에이전트 항목이 없습니다.`

The state of a part is drawn as a badge with the label and tone of this table, in the colors of the [controls](#controls). A missing part with another reason draws no badge.

| State | Label | Tone | Meaning |
| --- | --- | --- | --- |
| `ok` | `설치됨` | ok | the part is installed and matches its file |
| `missing` with reason `differs` or `<kind> differs` | `다름` | warn | the part differs from its file; the person repairs it with `고치기` |
| `missing` with reason `absent` | `없음` | err | the part is not installed; the record of the error display keeps it |
| `error` | `오류` | err | the part failed; its error text shows through the error display path |
| path part switched off (`enabled: false`) | `사용 안 함` | neutral | the person switched the part off; no action is needed |

`core.setup.check` takes no parameters, reads the parts again and answers `{parts}`. `core.setup.install` takes `{parts}`, a non-empty list of `skill` and `mcp` without repetition, runs the host call `setupInstall` and answers its `{parts}`. It fails with -32602 (invalid params) for another list, with the host error when the installation fails or another operation runs, and with "setup operations need a native host" without a host. The command `core.setup.change {part, enabled}` accepts `part: "path"` and a boolean `enabled`. It runs `setupChange` with the same parameters and answers `{parts}` after it saves and applies the preference. A failed read or operation shows through the error display, which writes it to the application log.

### Order rows

An Order without `rowControls` is the design's `.c-order` (UI.order): one box with a border of 1 point in `line2`, whose rows follow each other with no gap. Each row is `set-order-row-h` (32) high. The separator of each row after the first is 1 point high at the top of that row, inside its height, because every element uses border-box sizing. So the rows are 32 apart and the list is 4 × 32 + 2 high.

An Order with `rowControls` is the design's side list (`sideList`, `.sl`), which every sidebar group draws: the rows stand directly in the card of the section, with no box of their own and no padding of the card around them, because a row holds a set select and buttons that a 32-point row cannot hold. Each row is a grid of the columns `set-side-n` (18), `set-side-name-w` (56), the remaining width, `set-order-select-w` (200), then one automatic column per further row control and one for the buttons, with the gap `u-4` (8). A row is at least `set-side-row-min-h` (44) high, with the padding `set-side-pad-y` (6) above and below, `set-side-pad-end` (8) on the right and `set-side-pad-start` (14) on the left. The separator of each row after the first is 1 point at its top in `line`. The number is the mono font at `set-text-xs` (11) in weight 600 and `fg3`; the side name is `set-text` (12.5) in weight 600.

The Order component draws one ordered list of the four sides in one card. The order is the stored value of `key`, and each row is one side. Each row shows, from left to right:

1. The number of the row (1 to 4).
2. The side name `왼쪽`, `오른쪽`, `위` or `아래`.
3. In the project scope, when the project overrides the row's value (the switch of the side, the link of its place, or the order), the badge `<project> 값` (acc).
4. The note `포커스 동안만 보임` when the item has `note` `focus`, the switch of the side is off, the side's place is a window place (`window-` prefix), and the side has a linked set. A plugin page shows it while the plugin is focused.
5. The row controls, in the order of `rowControls`:
   - `toggle`: the on/off switch of the side, which runs `core.settings.change {key: <side>, value, scope}`.
   - `select`: the set select of the place `<prefix><side>`, `set-order-select-w` (200) wide, with the options `사용 안 함` and every set. A set option shows a hint `목록 · <n>` or `탭 · <n>`, where `<n>` is the number of sections of the set. It runs `core.settings.link {place, plugin, set, scope}`, where `plugin` is the plugin of the page, or `null` on the workspace page. It is disabled while the `toggle` of the same side is off; the stored link is kept while the side is off.
6. The small ghost icon buttons (`size` sm, 24 points) with the design icons `settings-up` and `settings-down`, titled `위로` and `아래로`. The arrows ↑ and ↓ name their direction. Their items are `<key>:<side>:up` and `<key>:<side>:down`, so each button of an order is an element of its own. ↑ moves the row one place up and is disabled on the first row; ↓ moves it one place down and is disabled on the last row. Each runs `core.settings.change {key, value, scope}` with the whole new order as `value`.

The workspace group `사이드바` declares `key` `sidebarOrder`, the row controls `select` with the prefix `` (empty) and `toggle`, no note, and `shortcuts` `true`. The plugin groups `창 사이드바` and `카드 사이드바` declare the keys `<plugin>.win.order` and `<plugin>.card.order` with the `select` row control of the prefixes `window-` and `card-` (the source `sidebar-sets`); the window group also declares the note `focus`.

The workspace group declares `shortcuts` `true` on its Order, so the Order shows the shortcut line under its box, as the design's `.lay-cap`. The `shortcuts` flag is a boolean accepted only in core declarations; a plugin declaration refuses it as an unknown field. The line names the sides in the fixed order `왼쪽`, `오른쪽`, `위`, `아래`, which does not follow the rows. Each item is the key of `core.sidebar.toggle` with that side in `shortcuts.json`, in a key box, then a space and the side name, in the key text of the platform ([keyboard shortcuts](exposure.md#keyboard-shortcuts)): on macOS `⌘B 왼쪽`, `⌥⌘B 오른쪽`, `⇧⌘J 위`, `⌘J 아래`, and on Linux and Windows `Ctrl+B 왼쪽`, `Ctrl+Alt+B 오른쪽`, `Ctrl+Shift+J 위`, `Ctrl+J 아래`. A side whose key is empty is left out. The line is `u-4` (8) under the box, in `set-text-help` (11.5) and `fg3`, and its items wrap with the row gap `set-keys-gap-y` (6) and the column gap `set-keys-gap-x` (14). The key box is the mono font at `set-text-kbd` (10.5) in `fg2`, with a border of 1 point in `line2`, the radius `set-r-in` (4) and the horizontal padding `u-2` (4).

In the project scope, when the project overrides a side switch, a side link of the general sides or `sidebarOrder`, the button `<project> 값 지우기` (reset icon) shows at the end of the shortcut line, after the shortcuts, as the design's `.lay-cap` holds both. The button runs `core.settings.reset {keys, scope: "project"}` once, with the overridden keys of the list as `keys`. The line under the box of a plugin list, with its badge `<project> 순서` and its button `지우기`, has the same gaps and space under the box. A change of a key of a list draws the whole section of the list again, so the line after the box follows the change.

### Set editor

The page lists the sets. Each set row shows:

- The name, or `(이름 없음)` when the name is empty.
- The layout badge `탭` or `목록` (neutral).
- The line `· 쓰는 곳: <list>` when a link or a card uses the set. The list names the sides (`왼쪽`) and the plugin windows (`<plugin name> 창 <side>`) in link order, then the cards that chose the set, per space of the projects that the shown scope covers (every project without its own sets for the common scope, the selected project for the project scope), as `<space> 카드 <n>개`, with `<project> · ` before it in the common scope; the entries are joined by `, `, as the design joins them. A card chose a set when one of its sides stores it. The line follows each stored change of a layout, and is absent when nothing uses the set.
- The section chips. A chip shows the section name. A section of a plugin that is not loaded shows its chip with a dashed border in the muted tone and its name struck through, with the tooltip `<name>(<id>) 플러그인 필요` ([missing plugins](plugins.md#missing-plugins)). A set without sections shows `섹션 없음`.
- The button `편집` (secondary, sm), which runs `core.settings-tab.edit {set}`, and the button `삭제` (ghost, sm).

While a set is edited its row shows the button `완료` (primary, sm) in place of `편집`. `완료` runs `core.settings-tab.edit {set: null}`.

Each set row is the element `core.settings-tab.set-card` with the set id as its item, drawn as a card of the design's `.set-row`: a border of 1 point, a padding of 10 points at the top and the bottom and 12 points at the start and the end. The name, the layout badge, the usage line and the section chips fill its first column, and its buttons stand in a second column at the end of the same row. The head holds the name, the badge and the usage line 6 points apart (`set-card-name-gap`), and the lines of the first column stand 6 points apart (`set-card-line-gap`). The card of the edited set has the rail color as its edge, which is the `acc` of the design.

Pressing `삭제` runs `core.settings-tab.confirm {kind: "set", id, answer: "ask"}`, which shows a confirmation under the row: `쓰는 곳은 “사용 안 함”이 된다.` when a link or a card uses the set, else `삭제할까?`. The buttons are `취소` (ghost, sm), which runs the same command with `answer: "no"`, and `삭제` (danger, sm), which runs it with `answer: "yes"`. A `yes` answer runs `core.settings.sets.delete {id, scope}`.

The button `새 세트` (plus icon) runs `core.settings.sets.create {scope}`, which adds a set titled `새 세트` with layout `list` and no sections, and opens the editor for it.

The editor of a set shows:

- `이름`: a text field that runs `core.settings.sets.update {id, title, scope}`. An empty name shows the line `이름이 필요하다.` under the field. A name of 1 to 40 characters is stored.
- `배치`: the Segmented ([controls](#controls)) `목록` (`list`) and `탭` (`tabs`) with the accessible label `배치`, which runs `core.settings.sets.update {id, layout, scope}`. The segments are the element `core.settings-tab.layout` of the set (its item is `layout:<set id>`).
- `섹션`: one chip per section of the set, in set order, each with the section name and the button × (`<section name> 빼기`);a section of a plugin that is not loaded shows its chip with a dashed border in the muted tone and its name struck through, with the tooltip `<name>(<id>) 플러그인 필요` ([missing plugins](plugins.md#missing-plugins)). When the set has no section, the line `아직 섹션이 없다.` shows. After the chips stands the select of the accessible name `섹션 추가`, whose first choice is the prompt `섹션 추가…` of the empty value, shown while nothing is chosen, and whose other options are the registered sections that the set does not contain, each with the plugin id as its hint, grouped by plugin in plugin and declaration order: each group opens with a label line of its plugin name in the popover, which is no option and takes no press, so a person sees which plugin an option comes from; the select is disabled while the set contains every registered section.
- The line `바꾼 값은 바로 저장된다. 같은 섹션은 한 세트에 한 번만 들어간다.` in the value column, as the design draws it, beside an empty label.
- The button `완료` under that line, `u-2` (4 points) below it. Its item is `editor:<set id>`, the key of the line of the editor; the buttons of the card have the set id as their item.

A line of the editor is a label column of `set-label-w` (72 points) and a value column `u-6` (12 points) apart; the field and the select fill the value column, and the Segmented and the button keep their own width at its start. A chip of the card has the item `chip:<set id>:<index>` and a chip of the editor `edit:<set id>:<index>`.

The section controls run `core.settings.sets.row {id, action, index?, section?, scope}`:

| Control | Action | Effect |
| --- | --- | --- |
| × of chip `index` | `remove` with `index` | Removes the section at `index` |
| An option of `섹션 추가…` | `add` with `section` | Appends `section` to the set |

The chips have no reorder control: the order of the sections is the order in which they were added, and a section is moved by removing it and adding it again. A change that would repeat a section in the set fails with -32602 (invalid params) and the error "section <id> is already in set <id>", and changes nothing; an `add` without a registered `section` fails with -32602 and "unknown section <id>". Every change is saved at once to the scope of `sets` that the [scope rule](#scope-of-a-control) gives.

### Diagnostic switch

Group `진단`, description `켜면 성능 트레이스와 모든 로그 종류의 상세 기록이 남는다. 끄면 오류만 기록된다.` It has one row `디버그 기록`, a switch that runs `core.settings.debug {on}`. The switch is declared with the source status `core.diagnostics` and shows the value of that status. The status is a boolean that is true when `diagnostics.performance` is true and every class of `diagnostics.log` is `trace`. Each host publishes it at each change of either setting, so the switch shows the state that the command acts on.


The command `core.settings.debug {on}` turns both settings on and off together: on sets `diagnostics.performance` to true and `diagnostics.log` to `trace` in every class; off sets `diagnostics.performance` to false and `diagnostics.log` to `{}`. While both are off, no layer builds or stores an event of the trace or an event below `error`.

## Values

Each core setting accepts one form. Reading the settings files and every change check each value against it. A value of another form fails with `Invalid setting <key>: <value>` and the reason. A load reports the error with the file of the value, as `settings.json: Invalid setting <key>: <value>` for the common settings and `<project root>/.soksak/settings.json: Invalid setting <key>: <value>` for a project, and replaces nothing, and a change fails with -32602 (invalid params) and changes nothing. `core.settings.change` takes a value of the form of its setting, or the string of a control, which becomes the boolean or the number that the setting declares. It converts no other input, so a value of another type is refused. A setting of a list form, such as `sidebarOrder`, takes the whole list as an array.

| Key | Form |
| --- | --- |
| `projectsFolder` | An absolute path of a POSIX system or of Windows ([absolute paths](hosts.md#absolute-paths)), or a path that starts with `~/`, common scope, default `~/Projects`: the base folder of new projects and of Git imports ([project folder](projects.md#project-folder)). Another value is refused with `Invalid setting projectsFolder: <value>` |
| `projectOpening` | `windows`, `tabs` or `replace`, common scope |
| `theme` | `midnight`, `nord`, `solar`, `forest`, `ember`, `slate`, `mist`, `grape`, `sand` or `paper` |
| `mode` | `dark`, `light` or `system` (the effective mode follows the system appearance) |
| `font` | `mono-system`, `mono-jet`, `mono-d2coding` or `sans-system` |
| `gap` | An integer from 0 to 32 (px): the gap between two adjacent cards: the full distance between them. The stage holds the gap around the plane on each side, its border included, as `.cards` of the design pads the cards by the gutter; the divider rules extend half the gap into that margin, and the corner of the stage is the radius and half the gap. At 0 the two cards share one line: the plane gap is the border width, a card draws no border and no radius of its own, the drop zone of a tab drag draws no radius and a border of the border width, and the stage has no margin and shares its top line with the bottom line of the space bar and, while the project tabs stand at the left, its left line with the right line of the project column, so the edge of the plane is one line on each side (the seam) |
| `radius` | An integer from 0 to 20 (px) |
| `size` | An integer from 10 to 20 (px) |
| `textSize` | A [text size step](text-size.md), common scope, default 1 |
| `projectTabs` | `top`, `bottom`, `left` or `right`, default `top`. `top` puts the project tabs in the title bar beside the logo. `bottom` puts them in a row under the work area. `left` and `right` put them in a column at that side of the work area. The project home draws no project tab in any position |
| `left`, `right`, `top`, `bottom`, `dim`, `diagnostics.performance` | A boolean; `left` and `right` default to `true`, `top` and `bottom` to `false`, `dim` and `diagnostics.performance` to `false` |
| `sidebarOrder` | An array that holds each of `left`, `right`, `top` and `bottom` once, default `["left", "right", "top", "bottom"]`: the order in which the window sidebars take the room of the plane ([external window sidebars](external-sidebars.md#fixed-placement-and-persistence)). A repeated, missing or other value is refused with `Invalid setting sidebarOrder: <value> is not an order of "left", "right", "top", "bottom"` |
| `<plugin>.win.order`, `<plugin>.card.order` | An array in the form of `sidebarOrder`, default `["left", "right", "top", "bottom"]`, in the scope of the plugin's own settings |
| `diagnostics.log` | An object of the classes and their levels |
| `focusInd` | `border` or `corner` |
| `fullRule` | `under`, `over` or `none` |
| `language` | `auto` or a language of the application menu (`ko`, `en`) |
| `sidebarMinWidth`, `sidebarMaxWidth`, `sidebarWidth` | [Layout values](#layout-values) |
| `viewProcess` | `plugin` or `view`, common scope, default `plugin`: the WebContent process of a view that the host creates afterwards, shared by the views of its plugin or its own ([view processes](plugin-processes.md#view-processes)) |
| `memorySaver` | A boolean, common scope, default `true`: the [memory saver](plugins.md#memory-saver) unloads hidden tabs |
| `memorySaverDelay` | An integer from 5 to 480 (minutes), common scope, default 120: the time a tab stays hidden before the memory saver unloads it. Another value is refused with `Invalid setting memorySaverDelay: <value>`, and a change re-arms the scheduler |
| `autoDismissProblemToasts` | A boolean, common scope, default `false` ([notifications](notifications.md#settings)) |
| `problemToastDismissSeconds` | An integer from 1 to 60 (seconds), common scope, default 5 ([notifications](notifications.md#settings)) |
| `sets`, `links` | [Stored sets and links](#stored-sets-and-links) |

The theme catalog with the modes, the fonts, the menu languages with the default language, and the defaults, ranges, choices and switches of these settings are declared once, in the settings of `packages/workbench/workbench.json`. `settings.js` and `text-size.js` import that file as a JSON module and define none of them. The global keys are not a list of that file: each one is the `key` of a setting item with `scope` `"global"` ([declarations](#declarations)), and a declaration whose `settings` member holds the list `global` is refused with `workbench.json: settings.global is not read; the global keys are the items with scope global in settingsPages`. The browser runtime, mygo and each language host library read them from the settings pages of that file, and `make check-exposure` fails when a copy differs from its source. The defaults of `gap`, `radius`, `font` and `size` are the shape values of the default theme in that file, and `core.settings.theme` sets the four values to the shape of the theme that it applies. The command `core.settings.theme {name, mode, scope}` writes, in one write of its scope, the theme, the mode (the given mode, or the stored mode of the scope when the request names none) and the four shape values of the theme; a theme that the catalog does not declare is refused with `unknown theme: <name>`, a mode that is not a choice of `mode` with `unknown mode: <mode>`, and a refused request writes nothing. The modes of the command are the choices of the setting `mode`, `dark`, `light` and `system`, and no other set: the command writes the stored setting `mode`, which holds `system` as well as a palette mode, and a request without a mode already keeps a stored `system`. The parameter `mode` of `core.settings.theme` in `exposure.json` is therefore a string, as the parameter `name` is, and the command checks it against the choices that `workbench.json` declares, so the choices have one declaration. Every case of `docs/spec/cases/settings-theme.json` gives the common settings that the command stores, and the page, the mygo workbench and the gpuikit workbench run the cases.

Each of `gap`, `radius`, `font` and `size` sets its measure of the effective look of the window, whatever theme is applied: `radius` is the radius of a card (`--r`), `gap` the half gap (`--half-gap`), which is half the gap and, at a gap of 0, half the border width of the applied theme, `font` the font of the text of the window (`--font`), and `size` the base text size (`--size`), which the text size factor `textSize` then scales ([text size](text-size.md#rendering)). Every case of `docs/spec/cases/look-settings.json` gives the effective look of its stored common settings, and each workbench runs the cases against the look that it applies: the page against the theme tokens of its root, the mygo workbench against the theme that it sends with `setTheme`, and the gpuikit workbench against the look of its model.

The inset of the stage is the distance from the outer edge of the stage to the plane on each side, the border of the stage included: the gap, and at a gap of 0 the border width of the applied theme. The page lays it out as the border of the stage and its padding `2 × --half-gap − --bw`, and the mygo and gpuikit workbenches as one inset; the part of a device pixel that puts the plane on the device pixel grid is added to it ([device pixel grid](native-surfaces.md)). Every case of `docs/spec/cases/stage-inset.json` gives the inset of its stored common settings, and each workbench runs the cases against the stage that it lays out: the page against the declarations of the stage in its stylesheet with the theme tokens of its root, the mygo workbench against the plane that it draws, and the gpuikit workbench against the inset of the look of its model.

The workbench bundles no font file. The UI font, the mono font and the stack of each font of the settings are family names in an order of preference: a host draws a text in the first family of its list that the system has installed, and in the system font of the generic family that ends the list when it has none of them. No host registers a font, and a release holds no font file and no font license. A bundled font would add its files to every release, 5.6 MB for D2Coding alone, and the license conditions of each file, and the system fonts draw every text of the lists.

Plugin settings take the form of their declaration ([plugins](plugins.md)).

### Reset of project values

`core.settings.reset {keys, scope}` removes the project override of each key in `keys` in one write. `keys` is a list of one or more setting keys, and `scope` is `project`, the only scope that holds an override. A reset of one value names a list of one key. The command has no other form.

The command refuses the whole list, and writes nothing, with an error that names the refused key or states the refusal:

- an empty list (`core.settings.reset needs at least one key`);
- a call without `scope` (`command core.settings.reset: parameter scope is required`, the refusal of a missing required parameter that docs/spec/exposure.md defines for command parameters); a `scope` other than `project` is refused by the declared enum;
- a key that no setting declares (the error names the key);
- a global key, the `key` of an item with `scope` `"global"` (the error names the key);
- a key that the list names twice (the error names the key).

A key that the project does not override is removed without a change. The command validates the effective values that remain after the removal and refuses the reset when one is invalid.

## Theme tokens

The theme tokens are the custom properties that core sets on the root of its page and sends to every other document of the window: a view, a surface page and a modal page, with `setTheme` and the start theme `window.sokTheme` of a view ([native surfaces](native-surfaces.md#view-surfaces)). `themeTokens` of `workbench.json` is the one list of their names: the colors of the theme in its mode (`--bg`, `--card`, `--fg`, `--muted`, `--edge`, `--rule`, `--rail`, `--focus`, `--no`, `--fail`, `--ok`, `--warn`, `--bg4`, `--line2`, `--bg0`, `--bg1`, `--bg2`, `--line`, `--fg2`, `--fg3`, `--acc-soft`, `--fg2-inv`), the text on the accent `--acc-fg`, the shape `--r`, `--half-gap` and `--bw`, the fonts `--font`, `--font-mono`, `--set-preview-font` and the font stacks of the chrome texts, and the text size `--size`. `tokensOf` of `theme-tokens.js` computes the value of each of them from the theme, the mode and the shape and text settings; the page workbench sends that value, the mygo and gpuikit workbenches send the same names with the same values, and a name without a value is refused by name. The testing host of `@soksak/plugin-api` starts a view with every theme token at its value in the default settings (`view-theme.js`, generated from these sources).

The fonts of the view component kit, `--ui-font` and `--ui-mono-font`, are no theme tokens: the stylesheet of the kit declares them on its own elements ([plugins](plugins.md#view-component-kit)), so a view root holds the theme tokens only.

## Earlier formats

The settings files carry their form in the member `format` (format 1 is the current form; a file of another form, or without the member, is refused, [stored data formats](installation.md#stored-data-formats)). The member is the carrier of the stored form, not a setting: the workspace hides it from the snapshot and preserves it when it writes, and a settings key named `format` is refused like any other unknown key. The rest of this section holds for the settings of the file after the carrier.

The settings files are read only in their current form, and the page does not convert them. A key that is not a declared setting, including the keys of earlier settings (`cardSidebar`, `rail`, `railWidth`, `sidebarFoldedWidth`, `latency`, `skew`, `cardSplit`, `autoDismissErrorToasts`, `errorToastDismissSeconds`), fails with `settings.json: unknown setting <key>` for the common settings and `<project root>/.soksak/settings.json: unknown setting <key>` for the settings of the project that the window opens. A `rail` link, a side link (`left`, `right`, `top` or `bottom`) that names a plugin, and a link to a set that the scope does not hold fail the check of sets and links below. A failure replaces nothing and writes nothing.

## Stored sets and links

`sets` and `links` are settings. Their default values come from normalized plugin sidebar declarations, beside which explicit `environment.json` `sidebars` stand when present: an environment set replaces only the default set of the same id, an environment link only the default link of the same `{place, plugin}`, and the other defaults stay ([default sidebar sets](plugins.md#default-sidebar-sets)). A change writes the whole list to the scope that the [scope rule](#scope-of-a-control) gives, like any other setting. A project override of `sets` or `links` replaces the common list.

A set is `{id, title, sections, layout}`:

- `id`: a non-empty string, unique in the list. A created set receives `set-<n>` with the smallest positive `n` that no set in the list uses and no card of a space of any project chose, so a deleted set that a card still names does not come back as a new set.
- `title`: a string of 1 to 40 characters, which `@soksak/plugin-api` exports as `SET_TITLE_LIMIT`.
- `sections`: section ids without repetition.
- `layout`: `list` or `tabs` ([plugins](plugins.md#sections)).

A link is `{place, plugin, set}` with the rules of `environment.json` `sidebars.links`. The effective `sets` and `links` are validated with the plugin-api functions `validateSidebars` and `checkSidebarReferences`, which also validate `environment.json` `sidebars`. The native workbench checks the same rules with the same messages, and a window takes the lists that the check accepted without a second check. The check runs when settings load and before a change is stored. A set that names a section its loaded plugin does not declare, a card-side link naming a loaded plugin without a surface, or a link of a loaded plugin naming a missing set, fails. References to plugins that are not loaded are kept, including a link to a set that only a removed plugin declared, which is used again when the plugin is installed again ([plugins](plugins.md#plugins-that-are-not-loaded)). A failure is reported as follows: a load reports the error and replaces nothing, and a change fails with -32602 (invalid params) and changes nothing.

Deleting a set writes the remaining sets and the links without the ones to it to the same scope in one change. A card that chose the set keeps its choice, and its side opens nothing, as every side whose set the effective sets do not hold ([card sidebars](example-model.md)), so every side that showed the set closes.

## Sidebar choices

An absent link explicitly selects `off`. Every selector rejects a current value outside its offered choices instead of allowing the browser to select the first option.

| Link | Meaning |
| --- | --- |
| `{place: "left", "right", "top" or "bottom", plugin: null, set}` | General content of the fixed window sidebar of that side |
| `{place: "window-left", "window-right", "window-top" or "window-bottom", plugin, set}` | Plugin content override of the fixed window sidebar of that side |
| `{place: "card-top", "card-bottom", "card-left", or "card-right", plugin, set}` | Default set for that internal side of the plugin's cards |

Every `set` is a known set ID. Each place/plugin pair appears at most once. Reject plugin side links, null sets and rail links. Set IDs `off` and `inherit` are reserved. Fixed sidebar selection and override rail borders follow [external window sidebars](external-sidebars.md). The switch of a side hides its fixed sidebar without changing choices. A plugin set on a side whose switch is off stores the link and draws nothing on that side: the plugin set replaces only the content of a shown side.

`core.settings.link {place, plugin, set, scope}` accepts a set ID to store a link, or `off` to remove it. `inherit` fails with -32602 for every default link. The separate `core.card.sidebar.set` command still accepts `inherit` to remove a particular card's explicit override ([example model](example-model.md)).

`core.settings.link` checks its request in the order of this table after the parameter check of the registry ([command parameters](exposure.md#command-parameters)); each refusal has the code -32602 (invalid params) and stores nothing:

| Request | Refusal |
| --- | --- |
| a `place` outside the places of the table above, or a member of another type | the refusal of the parameter check, such as `invalid params for core.settings.link` |
| a `set` that is neither `off`, `inherit` nor the id of a set of the scope | `unknown set <set>` |
| a `plugin` for a general side (`left`, `right`, `top`, `bottom`), or no `plugin` or `null` for another place | `invalid plugin for <place>` |
| `inherit` | `<place> has no inherit choice` |

A link that the table does not refuse replaces the link of the same place and plugin in the links of the scope, and `off` removes it. The cases `link` of `docs/spec/cases/settings-tab-commands.json` hold these rules, and the page, the mygo workbench and the gpuikit workbench run them.

## Layout values

The following values were constants in `plane.js` and `app.css`. They are core settings shown in 작업 공간 › 사이드바 크기, integers in points.

| Key | Label | Default | Range | Use |
| --- | --- | --- | --- | --- |
| `sidebarMinWidth` | 최소 폭 | 120 | 80–400 | Smallest width of an internal card sidebar |
| `sidebarMaxWidth` | 최대 폭 | 480 | 200–800 | Largest width of an internal card sidebar |
| `sidebarWidth` | 처음 폭 | 190 | 80–800 | Initial internal card-sidebar size, and size on its axis of a window sidebar without a saved size: the width of a left or right sidebar, the height of a top or bottom sidebar |

Each value is an integer in its own range, which is the range of its own slider in the table above (`layoutRanges` of `workbench.json`). A stored value outside its range is refused at load, naming the file and the value; a change that sets such a value fails with -32602 (invalid params) and changes nothing. A relation between valid values is stored and drawn: a change may leave `sidebarMinWidth` above `sidebarWidth`, or `sidebarWidth` outside the range from `sidebarMinWidth` to `sidebarMaxWidth`. The group then shows its line, and for the first width its fix button ([pages](#pages)). The three values are global settings: in the project scope their rows are disabled and show the badge `전역 전용` ([scope of a control](#scope-of-a-control)).

The layout values that both workbenches read have one source, the chrome metrics of `workbench.json`: the card head `head-h` and foot `foot-h`, the head of which is also the tab strip of the target search, the width `drop-band` and the margin `drop-band-margin` of the bands of the target search ([target search](groups.md#target-search)), and the tab strip thresholds `tab-peek-w`, `tab-min-w` and `tab-grab-w`. A value written in the code of each workbench would be a second copy that drifts from the first. The window sidebar sizes of a new space come from the `workspace.grid` cards of `environment.json`. The label column of the set editor is the chrome metric `set-label-w` (72 points, the label column of the set editor of the settings design); only the web settings page reads it, because the mygo workbench draws no set editor.

The lengths, ratios and durations of the workbench stylesheets (`app.css`, `home.css`, `settings.css` and `overlay.html`) are the chrome metrics of `packages/workbench/workbench.json`. The workbench sets each of them as a custom property of the document root before the page draws, and the stylesheets read the custom properties; a stylesheet holds no literal length, ratio or duration. The focus mark stands outside the body of the focused card on every side by `focus-mark-t`, the thickness of its stroke, so the stroke does not cover the surface.

Every text of the workbench has the line height `line-height` of the chrome metrics, which the body gives and the text inherits, except a text whose rule names `line-height-tight`. A `font` shorthand resets the line height to `normal`, which the font decides and no chrome metric holds, so a rule that sets the font with the shorthand names the line height in it: the name of a section head has the line height `sidebar-section-line` at its size `sidebar-section-at-base` and the name of a tab of a `tabs` set the same line height at the size `sidebar-tab-text` (`sidebarSectionName` and `sidebarTab` of [`components/sidebar.json`](components/sidebar.json)), and each stands in the middle of its head. The native workbench draws these texts with the same line height, so the element of a section name has the same height and place on every host. A line box of the page takes the whole points of its line height: the computed line height of 12 at 1.45 is 17.4, and WebKit 21624.5.1.11.3 of macOS 26.6.2 lays out each line of that text 17 high, three lines 51, and a fixed line height of 20.7 as 20. The text of the native workbench lays out each line at the same whole points (the mygo fork from `v0.7.4-244-g4abb83d-soksak.11`), and the workbench counts a line in a place that it computes, such as the middle of a tab, by the same rule (`lineBox` of `packages/workbench-mygo/src/shell.go`).

An input of the page without a rule of its own takes its look from the browser, in the color scheme of the page, so no stylesheet declares it; every select is the select of the component set. The native workbench draws such an input from `plainControls` of `workbench.json`, the values that a window of the page measures, and no stylesheet reads that table. It also does what the browser does with it: Tab selects the text of the field it moves to, and a focus command selects the text of a field that has not had the focus and leaves the selection of one that has. A search field of the settings tab is the Search of the component set ([controls](#controls)), not such an input.

The focus ring of such a control is the focus color of the system in the dark appearance, which the page always has, so it follows the accent color and no declaration holds it. Its other colors do not follow the system: the placeholder is the color of the stylesheet of the browser.

A scroll pane of the workbench follows the scroller style of the system. Under the overlay style its scroll bars take no room. Under the classic style a pane whose content overflows takes the width of its vertical bar, the value of `scrollerWidthForControlSize:scrollerStyle:` of AppKit for the legacy style, 17 points at the regular size and 13 at the small size of a `scrollbar-width:thin` pane, from the width that lays out its content, and the same height for a horizontal bar. The web view of a page host does this, and the mygo framework reads the style, its change notice and both widths from AppKit and does the same. The list of a menu is the one thin pane of both workbenches.

## Performance

The settings tab keeps these rules, which apply to every page:

- Each row has a label area and a control area. The control area is 260 points wide and starts at the same x in every row of the pane, and the label area takes the remaining width; a row without a label keeps an empty label area. The width of the pane is read once per layout pass, and no row is measured, so a value change moves no row. The browser host meets this with a CSS grid of the columns `minmax(0,1fr)` and 260 points and uses no `ResizeObserver`; the native host computes the same x from the pane width.
- A change updates the rows of the changed setting only, the rows of the settings that depend on it, because a dependent row is disabled while its parent is off, and the row that reads it, such as the debug switch of the diagnostics settings; a rule across several fields draws its whole group again, because its error line and its fix button stand under the group. The page is built when it is shown, not when the window is created.
- The host builds the settings model only when a setting, an account, the language, the shown page, the plugin state, the application update state or the setup state changes; the changes of the settings, the accounts, the plugin state and the application update advance the inputs of the model through their callbacks, and the key holds the page, the language, the setup generation and the running plugin operation, never an encoded status. A change of a setting builds the model once. The answer of a write, successful or failed, builds nothing: the model shows the value of the change, and a write that the host refuses puts the stored value back in the store and in the control, and the error is shown once through the one display path, so the control shows the value that the host stores. A frame without a change builds nothing, and the model is never built per frame.
- No timer or poll sets a status. A status that is not known yet shows no placeholder state and no delayed state. The setup state and the plugin state are read by the events of [Agents](#declarations) and [설치됨](#installed).
- The undo toast lasts 5 seconds. This duration is a deadline the person sees, and the toast uses the existing toast mechanism.
- No animation changes a layout property. A shadow appears only on a static surface.
- The catalog list shows 30 rows at once, and the page loads the rest when the person asks for it.
- A slider runs its command once, at the release of the drag.
- The search and the filters run over the loaded data at each input event, and they use no timer.

## Status

`core.settings-tab` is `null` while the window has no settings tab: before the first `core.settings.open` and after `core.settings.close`. While the tab is open, in front or behind the work screen or the project home, it reports the tab, and the members that list the elements of the page (`controls`, `actions` and `shown` of `browse`) list them as the page shows them when the tab comes to the front. It reports:

| Field | Value |
| --- | --- |
| `page` | The shown page: `look`, `workspace`, `sets`, `behavior`, `agents`, `diag`, `installed`, `browse` or `plugin` |
| `scope` | `common` or `project` |
| `find` | The text of the menu search; empty by default |
| `query` | The text of the installed-plugin search; empty by default |
| `filter` | The filter of 설치됨: `all`, `active`, `disabled`, `updates` or `problems` |
| `browse` | `{query, hideInstalled, maker, category, sort, shown}` of 찾아보기: the search text, the switch, the maker, the category and the sort that its controls chose, and the number of rows shown |
| `listed` | The plugin ids of the rows shown in order in 설치됨 or 찾아보기, or `[]` on other pages |
| `actions` | The action buttons of the plugin rows and pages in document order as `{plugin, action, disabled}`. The position of an entry is the index of the element name `core.settings-tab.plugins.action` |
| `plugin` | The plugin whose page is shown, or `null` |
| `back` | `installed` or `browse`: the page that the back link of the plugin page returns to |
| `editing` | The edited set id, or `null` |
| `rows` | Each declared plugin setting row on a plugin page as `{key, name, description}` |
| `controls` | Every control with its element name (`name`), its index among the elements of that name (`index`), key, label, command as `{name, params}` (the command that the control runs and its params, or `null`; a select reports the command of its options with the params that they share, without the value that each option adds), current value, `disabled` (true while a dependent setting's parent is off or a global setting is shown in the project scope), `primary` (true for the primary button of its group, such as 모두 설치), and the option values of a select box (`options`, otherwise `null`) |
| `scroll` | The scroll position of the shown content, in points from the top. It is negative while the content is pulled past its start, and a value that is not a number is refused |
| `undo` | The toast that is shown as `{key, label, old, new}`, or `null` |
| `confirm` | The open confirmation as `{kind, id}`, `kind` being `set` or `plugin`, or `null` |
| `errors` | The error lines that are shown as `{key, text}`, or `[]`. The key of an error is its settings place, the same on every host, and each error has one text: a failed core update is `settings core app` with `<version> 업데이트하지 못했습니다: <error>`, and the held operation of a plugin is `settings plugin <id>` with the error of the operation |
| `results` | On a search, `{settings, plugins, catalog}`: the keys of the matching settings, the ids of the matching installed plugins and the number of matching catalog plugins; otherwise `null` |
| `missing` | The keys of the plugin settings whose value names no loaded plugin, or `[]` |

The element names of the plugin pages keep the prefix `core.settings-tab.plugins.`: `core.settings-tab.plugins.about` for each description line, and `core.settings-tab.plugins.contribution` for each contribution line, in document order.

`core.plugins` reports:

| Field | Value |
| --- | --- |
| `core` | The version of the running core that `pluginsState` reports, or `null` before the state is read, when it cannot be read and without a host |
| `registry` | The registry index URL, or `null` |
| `error` | The registry index error or the plugin state error, or `null` |
| `plugins` | One entry per row, sorted by id: `{id, name, description, state, composition, installed, latest, incompatible, sidecars}`. `state` is one of `loaded`, `disabled`, `available`, `reload`, `refused` and `requires`. `composition` is the surface composition kind of the manifest loaded in this window, or `null` when no surface declaration is loaded; it does not depend on whether a tab is open. `installed` is `{version, enabled}` or `null`. `latest` is the newest version that the registry index lists, that is not revoked and whose `engines.soksak` contains the running core, or `null`. `incompatible` is `true` when the registry index lists a version of the plugin that is not revoked and none of them contains the running core. `sidecars` lists `{name, range, version}` sorted by name, or is `null` for an `incompatible` plugin that is neither installed nor loaded; `range` and `version` are `null` when unknown |
| `operation` | `null` before the first operation, then `{action, plugin, state, error}` of the latest one. `state` is `running`, `done` or `failed`, and `error` is the message of a failed operation or `null` |
| `reload` | `true` when a plugin has the state `reload`; a plugin of the state `refused` does not set it |
| `updates` | The installed plugins whose `latest` version is newer than the installed one, sorted by id: `{id, installed, latest}` |
| `held` | The `held` list of `pluginsState`, or `[]` before the state is read and without a host |
| `outdated` | The outdated sidecars: `{sidecar, running, installed, sessions, surfaces}` sorted by sidecar, or `[]` without a host ([persistent services](persistent-services.md#updates)) |

`core.settings` reports every effective value, including `sets`, `links`, and the layout values, in `values`, and the common value of every key in `common`: the stored common value, or the default when the common settings store none. A key that the selected project overrides has its project value in `values` and its common value in `common`. A plugin setting without a value ([plugin categories](plugins.md#plugin-categories)), because no value is stored and its category has not exactly one plugin or because its value names no loaded and enabled plugin of its category, has no member in `values`; `common` holds its stored common value, the value that the load keeps, while the common settings store one, and has no member for it otherwise, because such a setting has no default. `core.themes` reports the theme catalog in order: each theme's `name`, `shape` values, and the color tokens of its `dark` and `light` modes.

`core.setup` reports `{parts, running}`: the parts of the last read or operation as `setupState()` returns them, `[]` before the first read, and `running`, the list of kinds in the current operation, or `null`.

## Acceptance

- 동작 and 모양 hold the settings of their groups, and every setting of a page is drawn with the one control of its form in [controls](#controls). No choice is drawn as a row of buttons.
- 작업 공간 › 사이드바 holds the four side rows with the set select, the switch, ↑ and ↓. The row order is the placement order. The ↑ of the first row and the ↓ of the last row are disabled.
- 사이드바 세트 holds the set list, `새 세트`, and the editor. The editor shows the sections as chips with ×, and one select box `섹션 추가…` for the registered sections that the set does not contain.
- The section controls remove and add sections through `core.settings.sets.row`. A repeated section is rejected.
- 설치됨 shows the rows of the installed and loaded plugins with their problems and updates first, filtered by `core.settings-tab.filter`. A row opens its plugin page, and the back link returns to the page named by `back`.
- 찾아보기 shows the catalog plugins that are not installed, filtered by the search and the switch, and installs one with `core.plugins.install`.
- A plugin page shows its accounts, settings, sections and sidebar choices. A plugin without settings shows `이 플러그인에는 설정이 없다.`. The page names no plugin in core code and no plugin setting in core.
- 에이전트 연동 shows each setup part that applies with the state that `sok setup check` reports. `모두 설치` installs the missing skill files and registration and changes nothing that is in place. The path action applies and saves the desired user registration without elevation.
- A change of a setting shows the undo toast for 5 seconds, and `되돌리기` restores the old value through the same command.
- Each control's element name and command appear in the `controls` of `core.settings-tab`.
- Every press and key of the tab runs a declared command. A check presses an element through its declared command.
- The order rows move a side up and down through `core.settings.change` with the whole order, and the window sidebars arrange in the new order.
- The window sidebar and card sidebar choices of a plugin stay independent through focus and tab changes. A side that is off stays off while a plugin set is chosen for it.
- The layout values change internal sidebar limits and initial size and the initial size of a window sidebar on its axis.
- A chrome switch, the fold control of a window sidebar and every control of the common scope change the value that they show, in the scope that the value comes from.
