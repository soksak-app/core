# Notifications

[한국어](notifications.ko.md)

Every notice that the person sees goes through one notification path. A notice is shown in up to three places: the status line of the card it belongs to, a toast above the status bar, and the notice center, which keeps every notice. An error that the application shows is a notice of the kind `error`; this path is the one display path of errors ([exposure](exposure.md#error-presentation)). A notification of the operating system is a system notification ([tab reports](plugins.md#tab-reports)), not a notice.

## Notices

A notice is a record:

| Field | Value |
| --- | --- |
| `id` | A string that the workbench assigns |
| `kind` | `success`, `info`, `warning`, `error` or `progress` |
| `title` | 1 to 120 characters without control characters |
| `text` | 0 to 1024 characters without control characters |
| `source` | `{kind: "card", card, tab, plugin}`, `{kind: "sidebar", sidebar, card, plugin}`, `{kind: "plugin", plugin}`, `{kind: "settings"}` or `{kind: "core"}` |
| `actions` | Up to two `{label, command, params}` of declared commands; a label has 1 to 24 characters |
| `progress` | For `progress`, a number from 0 to 1, or `null` while the amount is unknown; absent for the other kinds |
| `at` | The time of the latest occurrence, ISO 8601 with the offset |
| `count` | The number of occurrences that the notice merged |
| `read` | Whether the person has seen it: in the center, or in its card while the card has the focus |

A length in characters of these fields, and of the cut of an error line below, counts Unicode scalar values, as [text limits](text-limits.md#unit) states for every text. Every workbench and the plugin SDK count the same way, as [text lengths](cases/text-lengths.json) states for each limit.

An error notice takes its title and its text from the error line, as both workbenches do: the control characters of the line, its line breaks included, become ` · `; the title is the text before the first `: ` when that text has 1 to 120 characters, the limit of the title of a notice ([fields](#notices)), and otherwise the words of the line that fit in 120 characters, or the first 120 characters when the first word is longer; the text is the rest of the line after the title and its `: ` or space, up to 1024 characters, the limit of the text of a notice ([fields](#notices)). A title therefore ends at a word, and an error `<where>: <reason>` shows its place as the title and its reason as the text. The application log keeps the line as it was reported.

Each kind has its own icon shape and color token: success a check in the success token, info an `i` in the accent, warning a triangle in the warning token, error a cross in the error token, and progress a turning ring, which becomes the success or error icon when its work ends. The color is never the only mark. A request for a confirmation, such as an agent that waits for the person, is a `warning` notice whose action answers it.

An occurrence merges into the center entry of the same key, whether that entry is still shown as a toast or on a status line or not, so one error that repeats is one entry with its count. The key is the kind, the title with each run of the digits 0 to 9 taken as one run whatever its value, and the card: a number that changes between occurrences, such as a length, a count or a port, does not make another entry. A card notice (source `card`) keys on its card and a sidebar notice on its sidebar, so the same kind and title on two cards are two entries; an app notice (no card) merges only with an app notice. A progress notice never merges. The merge grows `count`; the title, `at`, `text`, `source` and `actions` take the new values, the entry becomes unread and moves to the newest, and its title reads `<title> ×<count>`. An occurrence of the origin that owns the shown entry is the same occurrence with new content and adds no count. A show of an origin with the kind, title and text that the origin showed last is a redraw of its own occurrence, also when its entry took a later occurrence of another origin with other text: it writes no log line, adds no count, changes no notice and notifies no watcher. So the errors of several origins that merged into one entry, such as the operation errors of two tabs with the same title, keep their merged entry when a watcher shows each of them again, and a redraw that the change of a notice starts ends after one pass. A redraw of an occurrence that the person closed leaves it closed; the next occurrence, after its origin changed or recovered, shows the entry again as a toast or on its status line as a new notice would, and counts; the entry then takes a new id, so a control drawn for its earlier showing does not act on it. The entries that `notices.json` restores merge by the same key: the counts add up, the newest entry gives the title, `at`, `text`, `source` and `actions`, and the merged entry is read only when each of them was read.

The workbench writes one application log line when a notice appears or merges, in the class of its source: `error: <where>: <text>` at the level `error` for an error, which the default policy stores ([logging](logging.md#policy)), and `notice <kind>: <where>: <title>` at the level `info` for the other kinds, which the policy stores when it names that class at `info`. `<where>` names the source.

## Places

| Place | Notices | Where | How long |
| --- | --- | --- | --- |
| Card status line | The notices of that card | The content footer of the card | `success` and `info` 6 seconds; `warning` and `error` until the person closes them; `progress` until it ends |
| Toast | The notices whose source is not a card or a sidebar, the `warning` and `error` notices of a card that does not have the focus, and the `warning` notices of a card sidebar as described in [sidebar notices](#sidebar-notice) | At the bottom of the window, above the status bar | `success` and `info` 4 seconds; `warning` and `error` until the person closes them, or after the delay of 오류·경고 자동 닫힘; `progress` until it ends |
| Notice center | Every notice | Opened by the bell | `error` until the person clears it; every other kind 7 days after `at` |

A notice of the focused card shows on its status line only. A `warning` or `error` notice of a card that does not have the focus shows on its status line and as a toast with the action `카드로 가기`, which runs `core.card.focus {card}`. Focusing a card marks its notices read.

The durations are timers, because no event ends a notice that is only to be read: the timer of a shown notice pauses while the pointer is over it or while it holds the keyboard focus, and a redraw, a move to another place or a transfer to a modal does not restart it. The status `core.toasts` reports each remaining time, so each expiry is a change of that status. When the page ends, every running timer stops, and no expiry after the end redraws a toast.

Closing a toast or a status line notice removes it from that place and keeps its center entry. The origins and the withdrawal of errors are the rules of [error presentation](exposure.md#error-presentation): a pending or recovered state withdraws the notices that it owns from the toasts and the status lines, closing a tab withdraws the notices of that tab, and each withdrawal marks the center entry read and changes `core.toasts` and `core.grid`. The entry stays in the center until the person clears it or it expires.

## Card status line

The content footer of a card ([tab reports](plugins.md#tab-reports)) shows the newest unclosed notice of any tab of the card, and the footer text of the active tab while the card has no unclosed notice. The footer text is the part `cardStatusText` of [the card family](components/card.json): one line at the caption size `text-caption-at-base` in the color that the line gives it, which ends in an ellipsis where the line cuts it. A notice line reads `● <title> · <text> · [<action>] · ×`: the dot is the icon of the kind, the line shows the first action only, the tab name precedes the title when the notice comes from a tab that is not the active tab, and a `warning` or `error` line tints its background with the light tone of its kind. The line is the element `core.card.notice` with the parameter `card`; its close control runs `core.notices.close {id}`. `core.grid` reports for each card its `notice` (the `id`, `kind` and `title` of the shown notice, or `null`) beside its `status` (the shown footer text, or `null` while a notice is shown).

## Sidebar notice

A sidebar notice (source `sidebar`) shows on no status line, because no sidebar has one: a card sidebar ends in its set, as the members column of the room board (`Main.dc.html` `.members`) does. It merges only with an entry of the same sidebar ([notices](#notices)). Its `card` is the card of a card sidebar and null for a window sidebar. The notice of a window sidebar is never a toast: it shows in the notice center only. A card sidebar's notice is a toast only while its card does not have the focus, and that toast carries `카드로 가기` when `card` is not null. A missing-plugin warning is a sidebar notice of this form ([missing plugins](plugins.md#missing-plugins)). When the notice is withdrawn, the toast drops it and the center keeps its entry.

## Toasts

The toasts lie at the bottom of the window above the status bar, above every card and surface ([native modals](native-modals.md#toast-overlay)): a card column and a deck keep `toast-bottom` from the top of the status bar and `toast-right` from the right edge, and the line keeps `toast-line-bottom` from the top of the status bar at the center of the window. The setting 토스트 모양 (`toastStyle`) chooses their form:

| Value | Label | Form |
| --- | --- | --- |
| `card` | 카드 | A column at the bottom right whose newest toast is the lowest, so a new toast joins at the bottom. Three toasts show and a line `+<n>개 더` above them counts the rest. A toast that closes by itself shows its remaining time as a thin bar at its bottom |
| `line` | 한 줄 | One line of inverted colors at the bottom center, right above the status bar. One notice shows; a red count in the line, before its close control, shows the number of the others, and a press on the count runs `core.toasts.list {open}`, which shows them as the card column above the line. The line is as wide as its parts, at most as wide as the stack; it shows one action, and its title is one line that ends in an ellipsis where the action, the count and the close control, which keep their widths, leave it no more room |
| `deck` | 덱 | A stack at the bottom right. The front toast is the newest and the lowest and shows whole, and it alone takes room: the stack is as high as the front toast. The n-th toast behind it has the box of the front toast raised by n times `toast-deck-lift` (10 points), so its top edge lies n times 10 points above the top edge of the front one; it has the height of the front one, which clips what exceeds it, and the toast in front covers it but for a strip of 10 points. Each toast behind is drawn at the one scale `toast-deck-scale` about the center of its top edge, so its strip stays 10 points high. Every shown toast has its strip, without a count; the front toast and the strips are together at most `toast-stack-share` of the window high, and what would stand above that is clipped. The pointer over the front toast or a strip, or the keyboard focus in a toast of the stack, spreads it upward, each toast whole and exactly `toast-gap` apart |

Every form is one stack, the component `toastStack` ([components](host-parity.md#components-from-one-spec)): `toast-width` wide, at most the width of the window less `toast-right` on each side, and at most `toast-stack-share` of the height of the window high. A stack that is taller scrolls inside that height, so no toast lies beyond the top of the window; without a toast no stack is drawn. It starts at its newest toast, the lowest, and keeps the newest toast in view as toasts come while the person has not scrolled away from it. The count `+<n>개 더` of the card form is the part of the stack above its toasts, and the open list of the line form is the toasts of the card form in the same stack above the line. The stack takes the pointer only on its toasts and its count.

A toast shows the icon, the title, the text, its actions and a close control, which runs `core.notices.close {id}`. An action is the element `core.notices.action` of the item `<id>:<n>`, the id of its notice and [its number](exposure.md#commands-of-a-notice-press), and its press runs `core.notices.act {id, action}`. Running an action closes the toast. A source that can run its failed operation again passes that operation as the first action of the error notice, `{label: "다시 시도", command, params}`; core adds no retry, and an error that core makes carries none. An error also offers `자세히`, which runs `core.notices.show {id}` and opens the center at the notice; a warning offers the action that resolves it, such as an install; a success may offer `되돌리기` or `설정 열기`.

While the notice center is open, no toast appears, and a new notice shows in the center only. A toast that shows when the center opens keeps its place and its time. While the center is a drawer, the toasts lie left of it: the right edge of the stack is `notice-center-w` and `toast-right` from the right edge of the window, and the line stands at the center of the room left of the drawer. The setting 조용히 (`quietToasts`) shows only `error` notices as toasts; every other notice goes to the center and to the status line of its card.

An error toast has `role="alert"`, every other toast `role="status"`. With reduced motion, toasts appear and close without animation, the mark of a progress toast stands still, and no toast shows its remaining-time bar.

## Bell

The bell is the last element of the title bar on every screen, the work screen, the settings tab and the project home, after the tools of the screen ([window tools](external-sidebars.md#window-tools)), so that a split of the cards or a hidden sidebar does not move it. It is the element `core.chrome.notices` and runs `core.notices.toggle`. It shows the number of unread notices: in the error token while an unread notice is a `warning` or an `error`, otherwise in the accent, and no number while every notice is read. Its tooltip reads `알림 센터`, and `알림 센터, 읽지 않음 <n>개` while notices are unread. It is pressed while the notice center is open, and it is `chromeBell` of `docs/spec/components/menu.json`, the ghost icon button of the other title bar tools, whose badge over its top end corner holds the number (`chromeBellCount`).

## Notice center

The setting 알림 센터 (`noticeCenterStyle`) chooses `popover` (팝오버), which drops under the bell, or `drawer` (서랍), which fills the right side of the window from the bottom of the title bar to the bottom of the window. Escape and the close control close it. The popover is placed at the bell by the function that places a menu ([place of a menu](example-model.md#place-of-a-menu)): the box of the bell comes in as state, the right edges meet, the popover stands 6 points (`u-3`) below the bell, and it stays `toast-right` (12 points) inside each edge of the window. It is `notice-center-w` wide and as high as its content, at most `notice-center-max-h`; where the window gives less room, it takes that room. The top edge of the drawer is the bottom edge of the title bar row; the drawer stands at the right edge, is `notice-center-w` wide, at most the window, and its bottom edge is the bottom edge of the window. The head, the filter and the foot keep their place and the list between them scrolls; in the drawer the list takes the whole room between them, so the foot lies at the bottom. The title bar row grows with the frame text factor ([text size](text-size.md)), and the drawer starts below the drawn row, the popover below the drawn bell, so neither covers the bell.

- The head shows `알림`, the icon button of read all (`core.notices.read-all`, labelled `모두 읽음으로`, disabled when no entry is unread), the button ⚙, the settings icon of the title bar ⚙ at the same size and stroke, which runs `core.settings-tab.nav {page: "behavior", group: "notices"}` and so opens the settings tab at the group 알림 of the page 동작, and the close control, the element `core.notices.toggle`, which runs `core.notices.toggle`.
- The filter segment is a radio group that shows `전체 <n>`, `오류·경고 <n>` and `진행 중 <n>` (`core.notices.filter {filter}` with `all`, `problems` or `progress`), with the switch 조용히 at its right end (element `core.notices.quiet`, which runs `core.settings.set {patch: {quietToasts}}`). The switch is the shared Toggle of the component set (`.set-toggle` of `Components.dc.html` and `packages/workbench/settings.css`), whose track and knob show its state, after the label 조용히, the text piece `noticeQuietLabel` of `docs/spec/components/notice.json` at the caption size in fg2; the label names the switch, which shows no text of its own.
- The list groups the entries: `진행 중` first, with a progress bar for each, then `오늘`, `어제` and each earlier day. Each group but `진행 중` has the button `지우기` (`core.notices.clear {group}`): a progress entry ends with its work.
- The list groups the entries: `진행 중` first, with a progress bar for each, then `오늘`, `어제` and each earlier day. Each group except `진행 중` has the button `지우기` (`core.notices.clear {group}`), because a progress entry ends with its work.
- An entry shows the icon, the title with its count, the text, the source chip (the tab label that the entry keeps, the plugin name, `설정` or `soksak`) and its actions. Its side column shows the time and, while the notice shows as a toast or on a status line, the close control (`core.notices.close {id}`), because that command closes only a shown notice; a progress entry has no close control. An unread entry has a dot at its left, in the error token for an error. A press on the entry of a card notice runs `core.card.focus {card}`.
- With no entry in the filter, the list shows the bell and the text `알림이 없다` (`해당하는 알림이 없다` for a filter other than all).
- The foot reads `오류는 지울 때까지, 나머지는 7일 동안 남는다` with the button `모두 지우기` (`core.notices.clear-all`).
- An entry that arrives while the center is open is highlighted at the top of its group for one second, on the ground `bg` of the shown entry.

The center keeps its entries in `notices.json` of the application configuration directory ([projects](projects.md#project-identity)), because the design keeps a notice for days and a restart must not drop it. The file holds `{format: 2, notices}` and is read only in its current form; a reader refuses any other form with an error that names the file and what it found. A card entry keeps the title of its tab in `source.label` when the entry is added, and the chip shows that label; a card entry without a label is refused. An entry whose card or tab no longer exists after a restart keeps its text and source chip and has no action and no focus press. The workbench removes the expired entries when it reads the file, when it writes it and when the center opens, so no timer runs for the expiry. While the center is closed, a change of a notice copies no list of the entries for a view: the bell reads its unread count and its problem flag from the entries in place, and the center is drawn only while it is open.

## Settings

The group 알림 of the page 동작 ([settings](settings.md#declarations)) has the description `알림은 세 곳에 나온다: 카드 상태줄(그 카드의 알림), 토스트(앱 알림), 알림 센터(전부).` Every row is global.

| Key | Label | Control | Choices or range | Default |
| --- | --- | --- | --- | --- |
| `toastStyle` | `토스트 모양` (description `앱 알림과, 보고 있지 않은 카드의 오류·경고가 뜨는 모양. 창 아래, 상태줄 위에 나타난다.`) | Segment | `카드` (`card`), `한 줄` (`line`), `덱` (`deck`) | `card` |
| `noticeCenterStyle` | `알림 센터` (description `제목줄 종을 누르면 여는 모양.`) | Segment | `팝오버` (`popover`), `서랍` (`drawer`) | `popover` |
| `quietToasts` | `조용히` (description `켜면 오류만 토스트로 띄우고 나머지는 알림 센터에만 쌓는다.`) | Switch | on, off | off |
| `autoDismissProblemToasts` | `오류·경고 자동 닫힘` (description `끄면 오류·경고 토스트는 ×로만 닫힌다. 성공·정보는 4초 뒤 늘 닫힌다.`) | Switch | on, off | off |
| `problemToastDismissSeconds` | `닫힐 때까지` | Stepper with unit `초` | 1–60 | 5 |

`problemToastDismissSeconds` is indented and disabled while `autoDismissProblemToasts` is off. Turning the switch off cancels the deadlines of the open `warning` and `error` toasts and keeps them open; turning it on, or changing the delay, starts the delay for each of them. The keys are camelCase because a key with a dot names a plugin setting ([settings](settings.md#values)).

## Plugin notices

A page gives its card a notice with `tab.notify({kind, title, text, action, system})`: `kind` is one of the kinds, `title` and `text` follow the notice fields and `text` may be absent, which shows no text, a `progress` notice starts with the progress `null`, `action` is an optional `{label, command, params}` of a command that the plugin declares, and `system` is an optional boolean. The call returns the notice `id`; `tab.progress(id, progress)` sets the progress of a `progress` notice, and `tab.done(id, kind, title)` ends it as `success` or `error`. Another value throws. The plugin decides which of its events are notices, such as a command that ended with a status other than zero, a finished build or an agent that asks for a confirmation, and which of its own settings set `system`.

A page also gives its plugin a notice that belongs to no card, such as the end of a background job, a sidecar event or an update of the plugin, with `page.notify(fields)`, and sets it with `page.progress(id, progress)` and `page.done(id, kind, title)`, which take the fields of the `tab` calls. Such a notice has the source `plugin`: it shows as a toast and in the center with the plugin name as its source chip, has no card status line and no `카드로 가기`, and stays after every surface of the plugin closes. A card notice shows in the center too; `page.notify` is for a notice that no card owns. The `system` field of `page.notify` and of `core.notices.add {plugin}` is allowed: the host posts the notice as a system notification under the rule of [tab reports](plugins.md#tab-reports), keyed by the plugin id instead of a tab, so the notice stays a system notification of the plugin while none of its surfaces is visible. Its title is the plugin name, and activating it selects no tab, because no tab holds it.

With `system: true` the host also posts the notice as a system notification, under the rules of [tab reports](plugins.md#tab-reports). `tab.error(text)` reports the error state of an operation of the surface: it shows as an `error` notice of the card, and `tab.error(null)` withdraws it.

## Commands and statuses

The commands create, read and remove notices as `tab.notify` does, so that an agent, `sok` and a test give and read notices through the [exposure](exposure.md) without a page. `tab.notify`, `page.notify`, their progress and done calls and the commands run one path. A notice always belongs to a card, a plugin, the settings or the core, so a command names its card or its plugin.


| Name | Kind | Contract |
| --- | --- | --- |
| `core.notices` | status | `{open, style, filter, unread, problems, shown, entries}`: whether the center is open, its style, its filter, the number of unread entries, whether an unread entry is a warning or an error, the `id` of the shown entry (the entry that `core.notices.show` marked, or `null` while none is marked or the marked entry is removed), and the entries in center order, each with the fields of the [notice](#notices), `read` and `source` |
| `core.notices.add {card?, plugin?, kind, title, text?, action?, system?}` | command | Gives the card `card`, or the plugin `plugin`, a notice with the fields of `tab.notify` and returns its `id`; exactly one of `card` and `plugin` is given; a card or a plugin that does not exist and a field that `tab.notify` refuses fail with -32602 and the same text |
| `core.notices.progress {id, progress}` | command | Sets the progress of a `progress` notice, as `tab.progress` |
| `core.notices.done {id, kind, title}` | command | Ends a `progress` notice as `success` or `error`, as `tab.done` |
| `core.notices.read {id}` | command | Marks one entry read; an id that no entry has fails with -32602 |
| `core.notices.toggle` | command | Opens or closes the center |
| `core.notices.filter {filter}` | command | Sets the filter of the center |
| `core.notices.read-all` | command | Marks every entry read |
| `core.notices.open {id}` | command | Marks the entry read and, for an entry of a card that exists, focuses the card as `core.card.focus {card}` does; an id that no entry has fails with -32602 ([commands of a notice press](exposure.md#commands-of-a-notice-press)) |
| `core.notices.clear {group}` | command | Removes the entries of the group `today`, `yesterday` or a day `YYYY-MM-DD` of the center; another group is refused with `group <group> is not today, yesterday or a day` |
| `core.notices.clear-all` | command | Removes every entry except the progress entries, which stay with their toast until their work ends ([shared cases](cases/notice-merges.json)) |
| `core.notices.close {id}` | command | Closes the toast and the status line notice of the notice and keeps its entry; an id that no shown notice has fails with -32602 and the message `notice <id> is not shown`; closing a notice that is no longer shown, such as a toast that its timer ended, fails the same way |
| `core.notices.act {id, action}` | command | Closes the toast and the status line notice of the notice and runs the command of its action number `action`; an id that no entry has and a number that names no action fail with -32602. The numbers, the order of the steps and the errors are in [commands of a notice press](exposure.md#commands-of-a-notice-press) |
| `core.notices.show {id}` | command | Opens the center, scrolled to the entry of `id` and marking that entry as the shown entry; an id that no entry has fails with -32602, which names the id |
| `core.toasts.list {open}` | command | Shows (`open` true) or hides (`open` false) the other toasts as the card column under the line form; Escape and a second press on the count also hide it |
| `core.toasts` | status | `{toasts, listOpen}`: the shown toasts in order, each with `id`, `kind`, `title`, `count` and its remaining time in milliseconds, or `null` while it waits for the person, and `listOpen`, whether the line form shows the list of its other toasts |

`core.notices.close` and `core.toasts` replace `core.error.dismiss` and `core.workbench.error`.

## Decisions

- The center is stored, because the design keeps errors until they are cleared and the other kinds for 7 days, which a restart must not cut short. It is data of the person, not a diagnostic record: the application log stays the one diagnostic record, and each notice writes its log line there.
- The bell and the status line use the error token, and a status line shows the text of an error, because they are places of the one display path of errors; no element outside this path uses the error token. The design asks for the bell in the error token for an unread warning as well, so the bell marks unread problems, not the kind of one notice.
- Notices merge by kind and title, as the design states; the merged notice takes the source of its newest occurrence. The key takes each run of digits of the title as one run, and an occurrence also merges into an entry that no longer shows: a title that carries a changing number, such as the length of a refused document title, made one new entry for each occurrence, so 679 entries of one error filled a center of 712 and each change copied all of them.
- `tab.notify` takes a record, because the policy `tab` or `system` cannot express the five kinds. The posting condition of system notifications is unchanged, and a plugin maps its own setting to `system`.
- The setting keys keep camelCase and not the dotted names of the design, because dotted keys are plugin keys. `autoDismissErrorToasts` and `errorToastDismissSeconds` are renamed, because they now govern warnings as well; the stored files are edited into the new keys in the same change.
