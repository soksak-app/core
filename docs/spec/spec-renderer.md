# Spec surface renderer

[한국어](spec-renderer.ko.md)

This specification defines how a workbench draws a surface of a spec plugin: a surface whose composition is `{"kind": "spec"}` and whose content is a tree of vocabulary kinds that the plugin declares as data. The workbench draws that tree with its own renderer and the same generated components that draw the workbench ([components from one spec](host-parity.md#components-from-one-spec)); no web view, no plugin code and no plugin native code take part. The plugin's logic runs in its service ([services](plugins.md#services)) and gives the renderer only state. The messages that carry the state belong to the protocol of spec surfaces; this document defines what the renderer does with their values. The mygo and gpuikit workbenches implement it first; the page workbenches follow.

## Shadow tree

Each mounted spec surface has one shadow tree: the surface spec, the current state with its revision, the rows of its windowed lists, the local input state and whether the tree is inert. The drawn tree is a pure function of the spec, the state and the local input state: the same three values draw the same tree after a restart, a reload or a restore.

- A state with a revision that is not greater than the current revision changes nothing, so a resent state is harmless.
- A patch applies only when its base is the current revision; otherwise nothing of it applies and the renderer asks the service for the whole state. The ops of a patch are `add`, `remove`, `replace` and `move` of RFC 6902 on JSON Pointer paths; any other op refuses the patch.
- The renderer never diffs two trees. A keyed row keeps its key across applies, so a host keeps the element of that key.

## Resolving a node

A node is resolved against the state before it is drawn:

- A prop value that is a string starting with `/` is a JSON Pointer into the state, and one starting with `item:/` is a pointer into the current row of a list. A pointer to nothing gives no value. An object `{"text": "..."}` is the literal text. Every other value is a literal.
- `when` keeps a node only while its test holds: `eq`, `ne` and `in` compare the value of a pointer with literals, `empty` holds for no value, an empty text, an empty list or an empty object, and `not` negates a test.
- `Switch` draws the case named by the value of `on`, else its `default`, else nothing.
- A `format` template replaces each `{name}` with the resolved prop `name`.
- The params of an event slot are resolved the same way when the node is drawn.

## Dispatcher

The dispatcher draws each resolved node by its kind with the generated component of that kind, the code the workbench draws with. A kind is registered in the dispatcher by one of two sources: the generated code of the app (core kinds and the kinds of bundled plugins) or, for a plugin installed at run time, the plan interpreter. Both sources give the dispatcher the same resolved node, so a kind draws the same from either source. A kind that no source registers draws nothing: the dispatcher records it as a gap of the surface with the error `ui <surface>: kind <kind> has no component in <host>`, reported once per kind, and the surface keeps drawing its other nodes. No workbench draws a kind by hand.

## Elements of a spec surface

The renderer registers the element names that a surface spec declares (`expose`) for that surface when the surface mounts and removes them when it unmounts; the service registers none ([plugins](plugins.md#services)). An element of a spec surface runs the declared command of its event slot through the command registry with the resolved params. The window snapshot lists the elements of a spec surface as one group per surface, and only the elements that are drawn: a row outside the window of its list has no item.

## Local input

A `Field` or a `TextArea` node is the host's own text widget, so composition, selection, the clipboard and undo stay in the host, as in the settings fields. The draft of the widget lives in the shadow tree under the surface, the element name and the row key, and an apply of state keeps it. The draft is sent to the plugin only by the node's `commit {command, valueName, on}`: Enter commits when `on` holds `enter`, a loss of focus commits when `on` holds `blur`, and an Enter during an input method composition commits nothing. A commit runs the command with the params of the slot and the draft under `valueName`, and the draft stays until the plugin or an agent sets it again with `core.ui.field.set`.

## Windowed lists

Every `List` is windowed; there is one mechanism for short and long lists. The state at the list's `rows` pointer holds the first window of rows from the first row; the list's `length` pointer, when it is given, holds the number of rows, and otherwise the number of rows in the state is the length. The renderer draws the rows of the window around the visible rows: the visible rows and one screen of overscan on each side, at most 512 rows. A row of the window that the renderer does not hold is drawn as an empty row of the estimated height, with no spinner and no timer, and the renderer asks the service for the missing range once while that range is in flight. A reply whose revision is less than the current revision is dropped, and a reply of more than 512 rows is refused. A new state replaces the rows held from the state and drops the rows of older replies.

## Caps and load

The renderer refuses an update that exceeds a cap, keeps the last good tree and records the refusal:

| Cap | Value | Refusal |
| --- | --- | --- |
| nodes drawn per surface | 5000 | `ui <surface>: <n> nodes exceed the cap 5000` |
| state bytes per surface | 4194304 | `ui <surface>: state of <n> bytes exceeds 4194304` |
| ops per patch | 4096 | `ui <surface>: patch of <n> ops exceeds 4096` |
| rows per reply | 512 | `ui <surface>: rows reply of <n> exceeds 512` |

The renderer applies the updates of a surface at most once per host frame: the updates that arrive before the frame apply together in revision order. The core status `core.ui.load` lists per plugin its surfaces, its updates, its applies, its refusals by reason, the nodes drawn and the state bytes, so the load of a plugin is visible without reading code.

## Service end

When the service of a plugin ends, the trees of its surfaces stay drawn and become inert: no element runs a command, a commit runs nothing, and every element reports `inert: true` in the window snapshot. The error display shows the failure at the place `ui <plugin>`. The service restarts by its declared restart rule, and the tree becomes live again with the next state that applies.
