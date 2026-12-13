# Plugin UI protocol

[한국어](plugin-ui.ko.md)

A *spec surface* is a surface of a plugin that the host draws with its own renderer from a tree that the plugin declares: the workbench document in wailsv3 and tauriv2, `ui.*` in mygo, GPUI elements in gpuikit. The plugin holds the tree as data (its surface spec) and computes the state of the tree in its [service](plugins.md#services); core holds the current state of each spec surface, lays it out and draws it, and handles text input, scrolling, hover and focus locally. No plugin code runs in core and no web view draws a spec surface. This document defines the declaration, the messages between the service and core, their revision rules and caps, and the observable load. The renderer that draws the tree is defined in the spec renderer (`spec-renderer.md`).

The one set of values of the protocol, the vocabulary version and the caps, is `docs/spec/plugin-ui.json`. The readers of `@soksak/plugin-api` (`ui-protocol.js`), the Go `sok` (`ui_protocol.go`) and the Rust `sok` (`ui_protocol.rs`) hold the same values, and their tests compare them with that file. The shared cases of the messages are `docs/spec/cases/plugin-ui-protocol.json`; each reader replays every case and produces the same reply, the same surface state and the same refusal text.

Reasons of the model: a plugin cannot ship drawing code into a host (no code injection, no native code of another signer), so it ships data that the host's own components draw; the plugin knows what changed, so it sends the change instead of core comparing trees; and a web view per surface costs a process per surface, which the spec surface does not.

## Declaration

`plugin.json` declares its spec surfaces in `ui` and names one of them in a composition of the kind `spec`.

```json
{
  "ui": {
    "vocabulary": "1.0",
    "components": "ui/components.json",
    "surfaces": {
      "room": { "spec": "ui/room.json", "state": { "maxBytes": 1048576 } },
      "list": { "spec": "ui/list.json" }
    }
  },
  "service": { "page": "service.html" },
  "surface": { "composition": { "kind": "spec", "ui": "room" } },
  "sections": [ { "id": "probe.list", "name": "List", "height": "fill", "composition": { "kind": "spec", "ui": "list" } } ]
}
```

- `ui` is an object with the members `vocabulary`, `surfaces` and optionally `components`, and no other member: `plugin <id>: ui must be {vocabulary, surfaces, components?}`.
- `vocabulary` is the version of the vocabulary that the specs were written against, a text `<major>.<minor>` of two decimal integers without leading zeros: `plugin <id>: ui vocabulary must be <major>.<minor>`. A version whose major differs from core's or whose minor is higher than core's is refused: `plugin <id>: ui vocabulary <v> is not supported by core <w>`; a lower minor of the same major is accepted, because a minor version only adds kinds and props, and a major version changes them. Core's version is `vocabulary` of `plugin-ui.json`.
- `components` is a path inside the plugin release that ends in `.json`, the file of the plugin's own composite kinds in the format of `docs/spec/components/<family>.json`: `plugin <id>: ui components must be a path inside the plugin release that ends in .json`.
- `surfaces` is a non-empty object whose names match `^[a-z][a-z0-9-]{0,63}$`: `plugin <id>: ui surfaces must be a non-empty object` and `plugin <id>: ui surface name <name> must match ^[a-z][a-z0-9-]{0,63}$`. Each entry is `{spec, state?}`: `plugin <id>: ui surface <name> must be {spec, state?}`; `spec` is a path inside the plugin release that ends in `.json`: `plugin <id>: ui surface <name> spec must be a path inside the plugin release that ends in .json`; `state` is `{maxBytes?}`: `plugin <id>: ui surface <name> state must be {maxBytes?}`, where `maxBytes` is a positive integer not above the cap `stateBytes`: `plugin <id>: ui surface <name> state maxBytes must be a positive integer up to <cap>`.
- A composition of the kind `spec` is `{kind: "spec", ui}` and nothing else: `plugin <id> <where> composition: spec composition must be {kind, ui}`, where `<where>` is the place of the composition as for a `view` composition (`surface`, `section <id>`, `tab overlay <id>`). `ui` names an entry of `ui.surfaces`: `plugin <id> <where> composition: ui <name> is not a surface of ui.surfaces`. Another kind is refused with `plugin <id> <where> composition: composition kind must be view or spec`. A spec composition has no `page`, `regions` or `overlays` in phase 1; a region inside a spec tree is the `region` node of the spec renderer (`spec-renderer.md`). A dialog stays a view until the top layer of the window draws spec dialogs.
- A plugin with a spec composition declares a `service`, because the logic of the surface runs there: `plugin <id>: a spec composition requires a service`. A plugin with `ui` names each of its surfaces in at least one composition: `plugin <id>: ui surface <name> is named by no composition`, and a plugin with a spec composition declares `ui`: `plugin <id>: a spec composition requires ui`.
- The installer refuses a release without a declared file with `plugin.json: ui spec <path> is not in the release` and `plugin.json: ui components <path> is not in the release`, as it refuses a missing page.

The readers of `@soksak/plugin-api`, the Go `sok` and the Rust `sok` refuse each case above with the same text; the rows are in `docs/spec/cases/manifest-validation.json`. The readers check the order: `ui` members, `vocabulary`, `components`, the surfaces in sorted order, then the compositions in the order of the existing composition checks, which check the `ui` of a spec composition against `ui.surfaces` only when `ui` is declared, then the cross checks in this order: `requires ui`, `requires a service`, `named by no composition` (the surfaces in sorted order).

## Surface spec

A surface spec (`ui/<surface>.json`) is one node. A node is an object with `kind` and these optional members, and no other: `props` (an object of the props of its kind), `children` (an array of nodes), `id` (the list name of a `List`), `item` (the node drawn for each row of a `List`), `on`, `cases` and `default` (of a `Switch`), `when`, `expose`, `press`, `commit`, `select`, `region`, `virtual`, `stick`, `suggest`, `keys`, `autoFocus` and `slot`. The renderer refuses another member with `ui <surface>: node at <path> has no member <name>`, where `<path>` is the JSON pointer of the node in the spec.

A *value* (a prop, a param of an event slot, an operand of a test, a value of a format) is one of:

| Value | Reads |
| --- | --- |
| a text that starts with `/` | the surface state at that JSON pointer; a missing value reads `null` |
| a text that starts with `item:/` | the value of the current row of the nearest `List` or `Each` at that pointer (`item:/` alone is not allowed; `item:` followed by an empty pointer reads the whole value) |
| `{"text": "<text>"}` | the literal text, for a text that would read as a slot |
| `{"format": "<template>", "values": {"<name>": <value>}}` | a text: the template with each `{name}` replaced by the text of its value |
| any other JSON value | itself |

`format`: `{{` and `}}` write one brace; a `{name}` whose name is not a member of `values` is refused with `ui <surface>: format at <path> names no value <name>`, and a lone brace with `ui <surface>: format at <path> has an unclosed brace`. The text of a value is the text itself, a number in the shortest form that reads back as the same number (as JSON writes it), `true` or `false`, and the empty text for `null`. Numbers are IEEE doubles, as JSON.parse reads them, so `-0` writes `0`, `0.000001` writes `0.000001` and an integer beyond 2^53 writes the double next to it. An array or an object is refused when drawn with `ui <surface>: format at <path> value <name> is not a text, number, boolean or null`, and the node of the same spec path and row key keeps its last text, a new row the empty text. `format` is the only text operation.

`when` is a test; a node whose test is false is not drawn (it has no host node and no element item). A test is an object with exactly one member:

| Test | True when |
| --- | --- |
| `{"eq": [a, b]}` | the values `a` and `b` are equal JSON values (numbers by value, objects by members) |
| `{"ne": [a, b]}` | they are not equal |
| `{"in": [a, [b, c, ...]]}` | `a` equals one element of the array; the array is a literal array or a value that reads an array |
| `{"empty": a}` | `a` is `null`, `""`, `[]` or `{}` |
| `{"not": test}` | the test is false |

Another form is refused with `ui <surface>: when at <path> must be one of eq, ne, in, empty, not`. `Switch {on, cases, default?}` draws the node of `cases` whose name equals the text of the value `on` (a text, a number in its JSON form, `true` or `false`), else `default`, else nothing. `when`, `Switch` and the repeat `Each` are the only control flow; everything else is computed by the plugin into the state.

The JSON Schema of a node is `docs/spec/plugin-ui-node.schema.json`.

### Trees, slots and seats

The one resolver `packages/resolve` (F2190) reads the grammar of this section. The renderers of the hosts do not read `slot`, `Region` and `Seat` until they draw with it.

**Repeat.** `Each` draws its `item` once for each element of the array `items`. Its prop `key` is required: a value, read with the element as the row, whose text names the element. The name and the typed text of a node follow the key and never the place of the element, so a row that is inserted, removed or moved takes no text, no press and no draft of another row. An `Each` without `key` is refused at the mount with `ui <surface>: Each at <path> needs a key`. A refusal when drawn refuses the messages of the frame with the reason `shape`, and the surface keeps its last tree, as a color that is no theme token does. A key that is empty, an array or an object is refused when drawn with `ui <surface>: Each at <path> element <i> has no key`, and a key that two elements have with `ui <surface>: Each at <path> holds the key <key> twice`.

**One name, one field.** The typed text of a field belongs to its element name `expose` and its row key, so a second drawn node of the name and key of a field is refused with `ui <surface>: element <name> of row <key> is drawn twice` (without a row: `element <name> is drawn twice`). An `Each` inside a row therefore makes its key from both, as `{"format": "{account} {model}", "values": {...}}`; the state gives an element the members that its key needs. Nodes that are no field may share a name, as the eight edges of a layer do: an event runs on the drawn node that the person pressed, not on its name. A `List` of one `id` is drawn once: `ui <surface>: list <list> is drawn twice`.

**Slot.** A component can have more than one place for children: each param of the kind `children` of its spec is a *slot* with the name of the param. The member `slot` of a child names the slot of its holder that takes it, and a child without `slot` goes into `children`, or into the only slot of a component that has one. `Each`, `Switch` and `Region` draw no element, so they give their own `slot` to the nodes that they draw; a node with a `slot` of its own keeps it. A name that the kind of the holder lacks, and a `slot` on the root of a tree or on a row of a `List`, is refused at the mount with `ui <surface>: node at <path> names no slot <slot> of <kind>`.

**Region.** `{"kind": "Region", "props": {"name": "<tree>", "state": <state>}}` draws the tree `<tree>` in its place. `name` is a literal text. `state` is a value or an object of values, and a pointer `/...` inside the tree reads it and nothing else; without `state` it reads `null`. `item:` inside the tree reads `null` until a repeat of the tree gives a row, so a tree names everything that it needs in its `state`. The row key of the place stays the row key of the nodes of the tree. A part that several trees share is a tree like any other; there is no second rule for it. A name without a tree is refused at the mount with `ui <surface>: Region at <path> names no tree <name>`. A tree may hold itself; the cap `depth` ends a tree that never does. A path inside a tree is written `<tree>#<pointer>`. The trees are those that the host gives the resolver: the regions of the workbench (`docs/spec/regions`) for the workbench, and none for the surface of a plugin.

**Seat.** `{"kind": "Seat", "props": {"name": "<seat>"}}` is the place of a body that the host draws itself, such as the body of a dialog or a native view. It is one node with its own box, without children. A seat of one name and one row key is drawn once: `ui <surface>: seat <name> is drawn twice`.

**Command.** The `command` of `press`, `select`, `commit` and `suggest` is a value. One whose text is empty gives the node no event, and one that is an array or an object is refused when drawn with `ui <surface>: command at <path> is no text`.

**Form.** A member of another form than the schema gives it is refused at the mount with `ui <surface>: node at <path> member <member> must be <form>`. A field, a node of a field kind or of a `commit`, needs an `expose`, because its typed text belongs to that name.

### The resolver

`packages/resolve` is one Rust crate without a name of a host: gpuikit links it, and the page and mygo run it as a wasm32 module, which gives the same bytes. It takes JSON and gives JSON.

- **Mount** `{surface, spec, trees?, kinds, tokens, caps, maxBytes?}` gives a surface or a refusal. `kinds` and `tokens` are the table `packages/resolve/kinds.json`, which `scripts/generate-components.mjs` writes from the component specs, and `caps` are the `caps` and the `treeCaps` of `plugin-ui.json` in one object.
- **Update** takes an array of requests, runs them in their order and draws once after them. The requests are `message {call, params}`, `view {list, first, visible}`, `hide {list}`, `scroll {list, to}`, `type {name, row, text}`, `press {path, event, value?}` (or `name` and `row` for `path`), `commit {name, row, on, composing?}`, `clear {names, row}` after the command of an event that read drafts succeeded, `suggest {name, row, caret, key?, mark?}`, `suggested {name, row, answer}`, `end` when the service ended, `elements` and `tree`.
- **Answer** `{replies, revision, inert, nodes, root?, set?, gone?, rows?, scrolled?, scrolls?, refused?, problems?}`; a member that has nothing to tell is left out. `set` holds each node that changed and `gone` the paths that ended, so a host keeps a table from paths to nodes and draws from `root`. `rows` and `scrolled` are the bodies of `ui.rows` and `ui.scrolled`, and `scrolls` the lists that the host scrolls.
- **Node** `{path, kind, row?, name?, slot?, props, events?, draft?, commit?, suggest?, context?, list?, children?}`; `children` are paths. The path of a row ends with its key and not with its index, so an insertion, a removal or a move changes no other row. A row that core does not hold is the kind `ListEmptyRow` at `#<index>`. An event names its `command` and `params`, and under `reads` the fields whose typed texts go into its params when it runs; the tree never holds a typed text outside its field.

The JSON text of a mount or of an update nests fewer than 128 arrays and objects, which is a tree of 63 levels of `children`; deeper drawn trees are trees in trees (`Region`). A mount beyond it is refused with `mount: <reason>`. An update that cannot be read, for this or another reason, gives `{"error": "requests: <reason>"}`, and none of its requests runs.

The shared cases are `docs/spec/cases/resolve.json`.

## Surface state

Core holds for each mounted spec surface one *surface state*:

| Member | Meaning |
| --- | --- |
| `revision` | The revision of the applied state, an integer from 0 to 2^53 − 1. A surface mounts with revision 0 and draws its empty placeholder until the first applied `ui.state` |
| `state` | A JSON object, the data that the slots of the spec read (`/...` pointers) |
| `lists` | An object from each list name to its *window* `{length, from, rows}` |
| `inert` | `true` while the service of the plugin is not running (see [service end](#service-end)) |

A *list* is a `List` node of the spec with an `id`; its rows are not part of `state`. Core holds of each list only one window: `length` is the number of rows of the whole list, `from` is the index of the first held row and `rows` the held rows in order, so `from + rows.length <= length`. A row is `{key, value}`: `key` is a text unique among the held rows of the list, and `value` is the JSON value that the `item:/...` slots of the row read. Core keeps the host nodes of a row by its key across applies.

Reasons: core windows every list (one list mechanism), so the rows that core does not hold cannot be addressed inside `state`; the key travels with the row, so core never evaluates a pointer to find a key, and a reader checks the uniqueness of keys without the spec.

## Messages

The messages travel over the view channel of the service ([view call](native-surfaces.md#view-surfaces)). The service sends `ui.on`, `ui.state`, `ui.patch` and `ui.rows.reply` as view calls; core sends `ui.mounted`, `ui.unmounted`, `ui.rows` and `ui.scrolled` as view events `{sok: 1, event, data}` of the `ui.on` subscription. The SDK of a service hands each of these events to the listeners of `runtime.native.on` of its name, so a service listens with `runtime.native.on("ui.mounted", listener)` and the other three names before it sends `ui.on`; these four names are `SPEC_EVENTS` of `packages/plugin-api/view-answer.js`. Every host answers the view call `runtime.native.on` of one of them with `null` for a service and registers no subscription of its own, because `ui.on` is the subscription; a view that is not a service is refused with `native event <name> is served only to a service`. Only a service is served these calls: a call from another view is refused with `view call <command> is served only to a service`. A call that names a surface that is not a mounted spec surface of the service's plugin in the window is refused with `ui <surface>: not a mounted spec surface of <plugin>`.

| Message | Direction | Body | Reply |
| --- | --- | --- | --- |
| `ui.on` | service → core | `{}` | `null`; core then sends `ui.mounted` for every spec surface of the plugin that the window holds mounted |
| `ui.mounted` | core → service | `{surface, ui, start, revision}` | none; the service answers with `ui.state` |
| `ui.unmounted` | core → service | `{surface}` | none |
| `ui.state` | service → core | `{surface, revision, state, lists?}` | `{outcome, current}` |
| `ui.patch` | service → core | `{surface, base, revision, ops}` | `{outcome, current}` |
| `ui.rows` | core → service | `{surface, list, from, count, revision}` | none; the service answers with `ui.rows.reply` |
| `ui.rows.reply` | service → core | `{surface, list, revision, from, rows}` | `{outcome, current}` |
| `ui.scrolled` | core → service | `{surface, list, first, visible, length, atEnd}` | none |
| `ui.scroll` | service → core | `{surface, list, to}` | `null` |

- `ui.mounted` names the spec surface `surface`, the key `ui` of `ui.surfaces` that its composition names, the start values `start` of the surface (the values of a view of that surface: `params`, `origin`, `project`, `section`, `dialog`) and `revision`, the current revision of the surface. The service sends its first `ui.state` with a revision above it. Core sends `ui.mounted` when a spec surface mounts while the service is subscribed, when the service subscribes with `ui.on`, and when a surface restored by the [memory saver](plugins.md#memory-saver) mounts again.
- `ui.unmounted` names a surface that closed, unloaded or moved out of the window; the service stops serving it. A message about it after `ui.unmounted` is refused as for a surface that is not mounted.
- `ui.scrolled` reports the rows of the list `list` that the host shows: `first` is the index of the first visible row, `visible` the number of visible rows, `length` the length of the list and `atEnd` whether the last row of the list is visible (`first + visible >= length`, also true for an empty list). Core sends it after the host drew the list for the first time and after each change of one of these values, once per frame and list, so the service knows the scroll of a list that core scrolls locally. A list that the host does not draw (in a `when` that is false, or unmounted) sends nothing until it is drawn again, and then sends its view again.
- `ui.scroll` asks the host to show the start (`to: "start"`) or the end (`to: "end"`) of the drawn list `list` at its next frame; its `ui.scrolled` follows. Params of another form are refused with `view call ui.scroll params must be {surface, list, to} with to start or end`, and a list that the surface does not draw with `ui <surface>: list <list> is not drawn`.
- A `List` with `stick: "end"` stays at its end while it is at its end: when rows are added or their heights change and the list showed its last row, the host shows the last row again. When the person scrolls away from the end the host keeps the position, and `ui.scrolled` reports `atEnd: false`. The service derives a follow mode and the number of unseen rows (`length - first - visible`) from `ui.scrolled` alone; core keeps no follow state of its own.
- `outcome` is one of `applied` (the message changed the surface state), `unchanged` (a resent `ui.state` whose revision is not above the current one; nothing changed), `need-state` (the patch or rows reply does not follow the current revision; nothing changed and core asks for a full `ui.state`) and `stale` (a rows reply of an older revision; dropped). `current` is the revision of the surface after the message.

### Shapes

Each refusal below is the error of the view call, with nothing applied. A revision, a base, a length, an index or a count is an integer from 0 to 2^53 − 1; a list name matches `^[a-z0-9][a-z0-9-]{0,63}$`.

- `ui.state` params are an object with the members `surface` (a non-empty text), `revision`, `state` (an object) and optionally `lists` (an object of windows), and no other member: `view call ui.state params must be {surface, revision, state, lists?}`.
- `ui.patch` params are `{surface, base, revision, ops}` with `ops` an array: `view call ui.patch params must be {surface, base, revision, ops}`.
- `ui.rows.reply` params are `{surface, list, revision, from, rows}` with `rows` an array of rows: `view call ui.rows.reply params must be {surface, list, revision, from, rows}`.
- A window is `{length, from, rows}` with `from <= length`: `ui <surface>: list <list> window must be {length, from, rows}`; a row is `{key, value}` with a text `key`: `ui <surface>: list <list> row <i> must be {key, value}`; a key held twice in a window: `ui <surface>: list <list> holds the key <key> twice`; a window whose rows end after its length: `ui <surface>: list <list> rows <from>..<end> exceed the length <length>`. A list name of another form: `ui <surface>: list name <list> must match ^[a-z0-9][a-z0-9-]{0,63}$`.
- A patch op is one of these objects with exactly these members, `<i>` being its index in `ops`: `view call ui.patch op <i> must be one of add, remove, replace, move, rows.insert, rows.remove, rows.set with their members`.

| `op` | Members | Effect |
| --- | --- | --- |
| `add` | `path`, `value` | RFC 6902 add into `state` |
| `remove` | `path` | RFC 6902 remove from `state` |
| `replace` | `path`, `value` | RFC 6902 replace in `state` |
| `move` | `from`, `path` | RFC 6902 move inside `state` |
| `rows.insert` | `list`, `at`, `rows` | inserts `rows` before the index `at` of the whole list |
| `rows.remove` | `list`, `at`, `count` | removes `count` rows from the index `at` of the whole list, `count >= 1` |
| `rows.set` | `list`, `key`, `value` | replaces the value of the held row `key`; changes nothing when core does not hold it |

A list op names its row by its index in the whole list, which the plugin knows, and not by a keyed path, because core holds one window only and cannot place a row that it does not hold; `rows.set` names the row by key, because it changes only a held row.

### Revision rules

Every message is idempotent: resending it changes nothing.

1. `ui.state` with `revision <= current` answers `{outcome: "unchanged", current}`. Otherwise its state and lists replace the surface state (a list that it does not name has the window `{length: 0, from: 0, rows: []}`), `current` becomes `revision`, `inert` becomes false, and it answers `applied`.
2. `ui.patch` with `revision <= base` is refused with `ui <surface>: patch revision <revision> must be above its base <base>`. A patch whose `base` differs from `current`, or any patch while the surface is inert, answers `{outcome: "need-state", current}` and applies nothing. Otherwise the ops apply in order to a copy; when every op applies, the copy becomes the surface state, `current` becomes `revision`, and it answers `applied`. When an op fails, the call is refused with its text and nothing is applied; the service's next patch then names a base that is not current and is answered `need-state`.
3. `ui.rows.reply` with `revision < current` answers `{outcome: "stale", current}`; with `revision > current` it answers `need-state`. Otherwise the list must exist (`ui <surface>: no list <list>`) and the reply's window must lie inside the length; the window of the list becomes `{length, from, rows}` of the reply with the length unchanged, `current` stays, and it answers `applied`.
4. Core asks for rows with `ui.rows {surface, list, from, count, revision}`, where `revision` is the current revision and `[from, from + count)` lies inside the length; the service replies with the rows of that range at that revision. Core keeps one request per list, the latest: a reply whose `from` and number of rows are not those of the latest `ui.rows` of the list (the rows of a shorter tail excepted) is answered `stale` and dropped before rule 3, because the window has moved since. While a range is in flight, core draws the held rows and draws missing rows as empty rows of the estimated height, without a timer.

Ops on `state` follow RFC 6902 and RFC 6901 with these refusals, `<i>` being the index of the op:

- a `path` or `from` that is empty or not a JSON pointer (it starts with `/`, and `~` is followed by `0` or `1`): `ui <surface>: op <i>: <path> is not a JSON pointer`;
- `remove`, `replace` or the `from` of `move` at a place without a value: `ui <surface>: op <i>: no value at <path>`;
- `add` or the target of `move` whose parent is not an object or an array: `ui <surface>: op <i>: no container for <path>`;
- an array index that is not `0` or a decimal without a leading zero, or that is out of range (for `add`, `-` and the length are in range): `ui <surface>: op <i>: index out of range at <path>`;
- `move` whose `path` lies inside `from`: `ui <surface>: op <i>: cannot move <from> into itself`.

List ops have these effects and refusals, `[from, end)` being the held range before the op:

- An op on a list that the surface does not hold: `ui <surface>: op <i>: no list <list>`.
- `rows.insert` with `at > length`, or `rows.remove` with `at + count > length`: `ui <surface>: op <i>: index <at> out of range of list <list>`. A key that the window would then hold twice: `ui <surface>: op <i>: list <list> holds the key <key> twice`.
- `rows.insert` of `n` rows adds `n` to `length`. When `at < from`, `from` grows by `n`. When `from <= at <= end`, the rows are held at their place; when the window then holds more rows than the cap `windowRows`, the rows beyond the cap are dropped from the start of the window (and `from` grows by their number) when `at - from >= end - at`, else from its end. When `at > end`, the held rows do not change.
- `rows.remove` subtracts `count` from `length`, drops the held rows whose index lies in `[at, at + count)`, and lowers `from` by the number of removed indices below `from`.
- `rows.set` replaces the `value` of the held row whose key is `key`.

### Caps

A message beyond a cap is refused with its text; the surface keeps its last applied state and tree, and the refusal is counted in `core.ui.load`. The values are `caps` of `plugin-ui.json`, and those of `depth` and `steps` its `treeCaps`, which only the resolver reads.

| Cap | Name | Refusal |
| --- | --- | --- |
| nodes drawn per surface, after windowing | `nodes` | `ui <surface>: <n> nodes exceed the cap <cap>` (checked by the renderer when it builds the tree) |
| levels of nodes inside nodes, with the trees of `Region` | `depth` | `ui <surface>: the tree is deeper than the cap <cap>` |
| spec nodes read for one tree, with those that draw nothing | `steps` | `ui <surface>: the tree takes more than <cap> steps` |
| bytes of the surface state | `stateBytes` | `ui <surface>: state of <n> bytes exceeds <cap>` |
| ops per patch | `patchOps` | `ui <surface>: patch of <n> ops exceeds <cap>` |
| rows of one window, of `ui.state` and of a rows reply | `windowRows` | `ui <surface>: list <list> window of <n> rows exceeds <cap>` and `ui <surface>: rows reply of <n> exceeds <cap>` |
| applies per surface | — | none: the messages that arrive before the next frame of the host apply together in their order, once per frame |

The cap of bytes of a surface is the `maxBytes` of its declaration when it has one, else `stateBytes`. The checks run in this order: shape, revision, op count, ops, window rows, bytes.

The bytes of a surface state are counted without encoding it, so that every reader counts the same from the decoded value: the size of `null` and `true` is 4, of `false` 5, of a number 8, of a text 2 plus the number of UTF-8 bytes of its characters, of an array 2 plus the sizes of its elements plus one for each separator, of an object 2 plus, for each member, the size of its key as a text plus 1 plus the size of its value, plus one for each separator. The bytes of the surface state are the size of `state` plus, for each held row of every list, the size of its key as a text plus the size of its value.

### Service end

When a service process ends, or its service reloads, exactly the spec surfaces that it served stay drawn with its last tree and becomes inert: a press, a key or a commit runs no command and is recorded as `workbench.ui.inert {surface, plugin}`; the element items of the surface report `inert: true` in the [window snapshot](exposure.md#window-snapshot); `element.act` on them is refused with `element <name> of <surface> is inert: the service of <plugin> is not running`; and the error display shows `the service of <plugin> ended; its screens wait for it to start again` with the place `ui <plugin>`. The service restarts by the rule of [services](plugins.md#services); the restarted service subscribes with `ui.on`, receives `ui.mounted` with the current revision of each surface, and the next applied `ui.state` makes the surface live. At the restart limit the error display shows the failure text of services, and the surfaces stay inert until `core.service.reload` runs.

Reason: the person keeps reading what the screen showed, and nothing that the screen shows can act on a state that no process holds. Which surfaces a service process serves follows the setting `viewProcess` ([view processes](plugin-processes.md#view-processes)): with `plugin` every spec surface of the plugin in the window, with `view` one surface. This is new behavior: a view surface today is created again and draws nothing of its old content until it restores.

### Events of the tree

A node with an event slot (`press`, `commit`, `select`) runs the command that the slot names, a command of the plugin declared in `exposes.commands` and registered by the service, through the command registry on the service of the plugin, with the params of the slot after its slots are read. Its `caller` is `{kind: "surface", surface}` with the spec surface, and the request carries `ui: {surface, revision}`, the drawn revision, which the handler receives in its context as `ui`. The record is `workbench.command`. A command that the service has not registered is refused as for any command, and the press is recorded with the refusal.

A `commit` slot is `{command, params?, valueName?, on?}` and has no other member: the draft of the field goes into the params under `valueName` (default `"value"`), and `on` names what commits it, an array of `"enter"`, `"blur"` and `"input"`, each change of the text (default `["enter", "blur"]`), so the slot declares the whole shape of a commit and the renderer adds nothing of its own.

A `select` slot is `{command, params?, valueName?}`: the chosen value goes into the params under `valueName` (default `"value"`).

A param of a `press` or a `select` can be `{"draft": "<expose>"}`: the text typed into the field of that element name in the same row; a field that holds no text leaves the param out. The renderer reads it when the event runs and never writes it into the drawn tree, since the text can be a secret. A name that no node of the spec exposes is refused at the mount with `ui <surface>: draft at <path> names no element <name>`. The shared cases are `docs/spec/cases/spec-events.json`.

### Elements and statuses of a spec surface

Core registers the elements of a spec surface itself, under the surface id and the owner of its plugin, from the `expose` names of the drawn tree; an agent sees one group of elements per spec surface. A service still registers no element ([no presentation](plugins.md#services)).

A status that a plugin keeps per spec surface is registered by the service with the registration `{kind: "status", name, surface}`, where `surface` is a mounted spec surface of its plugin; a request that names that surface reads the status from that registration. Another surface is refused with `view call registered status <name> surface <surface> is not a spec surface of <plugin>`.

The main page relays that registration as `exposureRegister {surface: <service>, kind: "status", name, served: <spec surface>}`: the host records it with the service, so it ends with the service, and announces it with `served`, so a reloaded main page registers it again on the spec surface and not on the service. The workbench forwards a request that names the spec surface to the service as `{id, surface: <service>, served: <spec surface>, method, params}`, and the service sends each value of a watch of it as `changed {name, surface: <spec surface>, value, version}`. `served` is accepted only from a service and only for a status; another registration with it is refused with `only a service registers a status on a served surface`.

The service reads and writes the tab state and the tab parameters of a spec surface with `tab.state.read {surface}`, `tab.state.write {surface, state}` and `tab.params {surface, params}`, sets its title with `tab.title {surface, title}`, keeps its tab with `tab.keep {surface, reason, on}`, shows the error of a failed operation of the spec surface with `tab.error {surface, text}` and removes it with `tab.error {surface, text: null}`, and gives its card a notice with `tab.notify {surface, kind, title, text, action, system}`; these are the presenting calls that a service is otherwise refused, served for a spec surface of its plugin, because the spec surface has no view of its own to call them. Each takes the members of the call of a view beside `surface` (`tab.title` its value as `title`, `tab.keep` `reason` and `on`, `tab.error` its value as `text`), and a call with other members is refused with `view call <command> takes only surface and <members>`; `tab.notify` takes the notice fields beside `surface`, of which `text`, `action` and `system` are optional, and refuses them as the call of a view refuses them. Each does for the tab of that surface what the same call of a view does for its own tab ([tab reports](plugins.md#tab-reports)): `tab.error` shows the text as the error of the tab, which `core.grid` reports as `error`, the card status line and by its place a toast show, and whose error line the application log records when it appears, and null removes it; `tab.notify` shows the notice on the card status line and by its place as a toast, keeps it in the notice center and replies its `id`. So a failure of the logic of a spec surface, which runs in its service, shows to the person on its tab and is not only written to the log. A `surface` that is not a mounted spec surface of its plugin is refused with `ui <surface>: not a mounted spec surface of <plugin>`. `docs/spec/cases/service-tab-reports.json` states the replies and refusals of these two calls of a service and the error and the notices of the spec tab after each, and `packages/workbench/test/view-calls.test.mjs`, `packages/workbench-mygo/tests/service_tab_reports_cases_test.go` and `packages/workbench-gpuikit/tests/shell_test.rs` run its cases.

The [tab files](native-surfaces.md#data-files) of a spec surface are served to its service: `runtime.dataFile.append {name, text, tab: true, surface}`, `runtime.dataFile.read {name, from, to, tab: true, surface}` and `runtime.dataFile.remove {name, tab: true, surface}`, where `surface` is a mounted spec surface of its plugin, name the tab file `name` of that surface, as the same call of a view names a tab file of its own surface, and the workbench sends the host command with that surface; the tab files of a spec surface live as long as its tab state, as those of a view. A call that names `surface` without `tab: true` is refused with `view call <command> takes surface only with tab true`, because the files of the plugin belong to no surface; a `surface` that is not a mounted spec surface of the plugin is refused with `ui <surface>: not a mounted spec surface of <plugin>`, and a spec surface of a plugin that declares no `surface.unload` with `view call <command>: plugin <plugin> declares no surface.unload, so its view keeps no tab files`. The page, the mygo workbench and the gpuikit workbench serve these calls alike.

The [project data](plugins.md#project-data) calls of a service, `runtime.data.get`, `runtime.data.set`, `runtime.data.replace` and `runtime.data.on`, read and write the project of the start values of the service, which is the project that the window shows when the service starts. A call that names `surface`, a mounted spec surface of its plugin, reads and writes the project of the start values of that surface instead (the `project` of its `ui.mounted`), because a spec tab of a project that the window no longer shows keeps its own project as a view does; `runtime.data.on {surface}` sends the event `data` `{key, surface}` for each change of that project data. A `surface` that is not a mounted spec surface of the plugin is refused with `ui <surface>: not a mounted spec surface of <plugin>`. The SDK of a service (`createExpose` of `@soksak/plugin-api`) registers a status on a spec surface with `status.register(name, {surface})` and answers its requests through the same handlers as its other statuses.

## Load

`core.ui.load` is a status of core, `{plugins: [{plugin, processes: [{surfaces: [<surface>], updatesPerSecond, appliedPerSecond}], surfaces, updatesPerSecond, appliedPerSecond, refused: {<reason>: <count>}, nodes, stateBytes, applyMs: {p50, p95, max}, layoutMs: {p50, p95}}]}`, ordered by plugin, so overload is visible with `sok status core.ui.load --watch`. `processes` reports the logic load per service process of the plugin, with the surfaces that it serves; the caps apply per surface. `surfaces` is the number of mounted spec surfaces of the plugin, `updatesPerSecond` the messages received and `appliedPerSecond` the messages applied in the last second, `refused` the refusals since start counted by cap name or `shape`, `revision` and `op`, `nodes` and `stateBytes` the sums over the plugin's surfaces, and the times are measured over the last 256 applies and layouts. The status changes at most once per host frame.

Core records `workbench.ui.applied {surface, revision}` when it applied a message and `workbench.ui.presented {surface, revision}` when the frame that draws it was presented.

## Memory saver

A spec tab has no process to unload. A spec tab of a plugin that declares `surface.unload` is unloaded by the [memory saver](plugins.md#memory-saver) as a view tab is: core frees its tree and its surface state and sends `ui.unmounted`; a restore mounts it again and sends `ui.mounted` with revision 0, and the service sends `ui.state` built from the tab state that it wrote with `tab.state.write {surface, state}`.

## Authoring

A plugin writes its surface spec as JSON by hand or with the builder of `@soksak/plugin-api/ui-builder`: plain functions that return nodes, such as `Column(...children)`, `List({id, item})` and `Text({text: "/title"})`, with no state, no lifecycle and no DOM. The plugin's build writes their result to `ui/<surface>.json`; the release holds only the JSON. A JSX or TSX factory that maps `<List ...>` to the same calls may be used at build time only. No runtime and no reconciler run in core or in the service for the tree: the service computes its own patches.
