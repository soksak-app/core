# Spec surface renderer

[한국어](spec-renderer.ko.md)

This specification defines how a workbench draws a surface of a spec plugin: a surface whose composition is `{"kind": "spec"}` and whose content is a tree of vocabulary kinds that the plugin declares as data. The workbench draws that tree with its own renderer and the same generated components that draw the workbench ([components from one spec](host-parity.md#components-from-one-spec)); no web view, no plugin code and no plugin native code take part. The plugin's logic runs in its service ([services](plugins.md#services)) and gives the renderer only state. The messages that carry the state belong to the protocol of spec surfaces; this document defines what the renderer does with their values. The mygo and gpuikit workbenches implement it first; the page workbenches follow.

## Shadow tree

Each mounted spec surface has one shadow tree: the surface spec, the surface state of the plugin UI protocol (`plugin-ui.md`: `revision`, `state`, `lists`, `inert`), the local input state and the drawn tree. The drawn tree is a pure function of the spec, the surface state and the local input state: the same three values draw the same tree after a restart, a reload or a restore.

- The renderer holds the messages of the service for a surface until the next host frame and then applies them in their order of arrival with the reader of the protocol, which gives each message its reply. The renderer builds the tree once for that frame, whatever the number of messages.
- The renderer never diffs two trees. A row keeps its key across applies, so a host keeps the element of that key.

## Resolving a node

A node is resolved against the state before it is drawn:

- A prop value that is a string starting with `/` is a JSON Pointer into `state`, and one starting with `item:/` is a pointer into the `value` of the current row of a list. A pointer to nothing gives no value. An object `{"text": "..."}` is the literal text. Every other value is a literal.
- `when` keeps a node only while its test holds, a `Switch` draws the case of the text of its `on` value, and a value reads the state, the row, a literal text or a `format`, all as [surface spec](plugin-ui.md#surface-spec) defines them. The renderer refuses a spec whose node has another member, whose `when` is not one test or whose `format` names no value or has a lone brace, with the texts of that section, when the surface mounts.
- `Switch` draws the case named by the value of `on`, else its `default`, else nothing.
- A `format` whose value is an array or an object when drawn is reported once with its text of that section, and the format keeps its last text.
- The params of an event slot are resolved the same way when the node is drawn.

## Dispatcher

The dispatcher draws each resolved node by its kind with the generated component of that kind, the code the workbench draws with. A kind is registered in the dispatcher by one of two sources: the generated code of the app (core kinds and the kinds of bundled plugins) or, for a plugin installed at run time, the plan interpreter. Both sources give the dispatcher the same resolved node, so a kind draws the same from either source. A kind that no source registers draws nothing: the dispatcher records it as a gap of the surface with the error `ui <surface>: kind <kind> has no component in <host>`, reported once per kind, and the surface keeps drawing its other nodes. No workbench draws a kind by hand. A prop that a node leaves out reads the default of its component param in the spec, such as the theme length `bw` for the top line of a status bar or the token `fg2` for the color of a status button; A param without a default, other than a flag (false), an element, the item of a row or an optional param, is required: the mount refuses a node that misses it with its JSON pointer, `ui <surface>: node <kind> at <pointer> misses the prop <name>`, and no reader stands a value in. A color prop names a theme token: the mount refuses a literal that names none, `ui <surface>: color <token> at <pointer> is no theme token`, and a token read from the state or a row that names none refuses the apply with the same text and the reason `shape`, so the surface keeps its last tree; no color stands in for an unknown token. The generator writes the required and the color props of each kind with its drawers.

## Elements of a spec surface

The renderer registers the element names that a surface spec declares (`expose`) for that surface when the surface mounts and removes them when it unmounts; the service registers none ([plugins](plugins.md#services)). An element of a spec surface runs the declared command of its event slot through the command registry with the resolved params. The window snapshot lists the elements of a spec surface as one group per surface, and only the elements that are drawn: a row outside the window of its list has no item.

## Local input

A `Field` or a `TextArea` node is the host's own text widget, so composition, selection, the clipboard and undo stay in the host, as in the settings fields. The draft of the widget lives in the shadow tree under the surface, the element name and the row key, and an apply of state keeps it. The draft is sent to the plugin only by the node's `commit {command, valueName, on}`: Enter commits when `on` holds `enter`, a loss of focus commits when `on` holds `blur`, and an Enter during an input method composition commits nothing. Without `valueName` the draft goes under `value`, and without `on` the commit fires on `enter` and `blur`. A commit runs the command with the params of the slot and the draft under `valueName`, and the request carries the drawn revision as an event of the tree does (`plugin-ui.md`), and the draft stays until the plugin or an agent sets it again with `core.ui.field.set`.

## Generic kinds

The generic kinds are drawn by the generated components of the family `generic` (`docs/spec/components/generic.json`) on every host, and the plugin kit builds each with a function of its name (`@soksak/plugin-api/ui-kinds`); the shared cases are `docs/spec/cases/spec-kinds.json`. `Card` (props `tone`, `color`), `Avatar` (`text`), `Text` (`text`, `size`, `tone`, `weight`, `mono`, `wrap`), `Divider` (`label`), `ElapsedText` (`start`, `prefix`, `tone`), `ChoiceGroup` (`options`, member `select`), `Button` (`label`, `tone`, `disabled`, member `press`), `Select` (`options`, `now`, `disabled`, member `select`), `TextArea` (`hint`, `rows`, `maxRows`, `disabled`, members `commit`, `suggest`, `autoFocus`), `Column` (`align`, `scroll`, `fill`), `RichText` (`blocks`, `onAccent`), `Row` and `List` (`layout`, members `id`, `item`, `virtual`, `stick`) draw an element; `Each` (`items`, member `item`) resolves into its item once per element of its array, with the element as the row `item:`, and draws no element of its own. A value of a prop that its kind does not name draws the default of the prop.

An `ElapsedText` draws its prefix and the time since `start` (`5s`, `1m 5s`, `1h 2m`); a null start draws only the prefix. The host reads its frame clock when it draws the node and asks for its next frame at the next change of the label; no node holds a timer, and no patch of the service redraws it. A `select` and a `press` put the chosen value under `valueName` of the slot (default `value`). The suggestion list of a `TextArea` shows while the word before the caret starts with `@`: the rows of the list `list` whose `name` starts with the rest of the word, case-insensitive, drawn by `item`. It sits above the caret when it fits between the caret and the start edge of the window, else below when below has more room, else above; the margin to the window is 0. A `List` of `stick: "end"` keeps its view at its end while the view is at the end and the list grows.

A `RichText` draws its `blocks`, each `{block, runs}`: a paragraph (`block` absent or `paragraph`), an item of a list after a bullet (`item`) or a block of code in the mono font that keeps its spaces (`code`). A run is `{text, bold, italic, code, mention, href}`; it draws as text, never as markup, and a run whose `href` starts with `https://`, `http://` or `mailto:` is a link that opens its address, any other address a plain run. A block or a run that is no object is left out.

## Contexts

A kind may provide a context to the nodes under it while one of its props has a value, as a `Card` of the tone `end` provides `accent` to the runs on its accent fill. After the renderer resolves the tree, each node holds the contexts of its holders. A flag of a kind that names a context is set by its prop or by a holder that provides that context, so a `RichText` under a card of the tone `end` takes the colors of `onAccent` (the text on the accent for its text, mentions and links) without a prop. The contexts that a kind provides are the `provides` of its component spec, `{param, value, context}`, and every host reads them from the generated drawers.

## Windowed lists

Every `List` with an `id` is windowed; there is one mechanism for short and long lists. The surface state holds one window `{length, from, rows}` per list, and each row `{key, value}` is drawn by the `item` of the list with its key as the row key. The renderer draws the rows of the window around the visible rows: when the host reports the first visible row and the number of visible rows, the window is the visible rows and one screen of overscan on each side, inside the length and at most 512 rows; a first visible row beyond the last screen is taken as the first row of the last screen. Before the host reports a view, the renderer draws the held window. A row of the window that the surface state does not hold is drawn as an empty row of the estimated height, with no spinner and no timer. When the held rows do not cover the window, the renderer asks the service for the window with `ui.rows` once and asks again only after a reply for that list has applied. The renderer keeps only the latest request of each list and answers a reply whose `from` and number of rows differ from it, except a shorter tail at the end of the list, with `stale` before the reader sees it.

## Caps and load

The caps are those of the protocol (`plugin-ui.json`). The reader refuses a message beyond the caps of state bytes, patch ops and window rows; the renderer refuses a frame whose tree holds more nodes than the cap `nodes`: `ui <surface>: <n> nodes exceed the cap 5000`. The renderer then undoes the messages of the frame in reverse order with the undo that the reader returns for each, so the surface state and the tree of the frame before stay, and answers each message of the frame with that refusal. Each refusal is counted in `core.ui.load` under its cap name, with `shape`, `revision` or `op` for the other refusals of the reader, beside the messages received, the messages applied, the nodes drawn and the state bytes of each plugin. Each applied message of an accepted frame records `workbench.ui.applied` with the current revision, the first presented frame of a drawn revision records `workbench.ui.presented`, and a press or commit on an inert surface records `workbench.ui.inert` (`events.json`).

## Service end

When the service of a plugin ends, the trees of its surfaces stay drawn and become inert: no element runs a command, a commit runs nothing, and every drawn node is marked inert, so its element reports `inert: true` in the window snapshot. The error display shows `the service of <plugin> ended; its screens wait for it to start again` at the place `ui <plugin>`. The tree becomes live again with the next `ui.state` that applies.

## Page workbenches

The wailsv3 and tauriv2 workbenches draw a spec surface in the workbench document, inside the slot of its tab or section; the slot holds no native view. Where the page differs from mygo and gpuikit:

- The spec is read at mount from the address of the plugin release that the page serves, the same place as the modules of the plugin.
- The host frame is the next animation frame of the document: the messages of a surface wait for it, and `workbench.ui.presented` is recorded at the animation frame after the one that drew the revision, because the page has no callback of a presented frame.
- The page draws the tree as elements of the generated factories (`spec-kinds.js`) and draws the whole tree of a surface again after each applied frame, without diffing two trees. The element that holds the focus is focused again by its element name and row key, so a keyed row keeps its focus across applies.
- A press of an element runs its event through the command registry of the page on the service of the plugin, with `ui {surface, revision}` in the request; the end of the view process of the service makes the surfaces inert.
