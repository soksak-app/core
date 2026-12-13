# Workbench regions on the one layout engine (F2190)

[한국어](workbench-regions-plan.ko.md)

Goal: every region of the workbench is drawn from one tree and placed by `packages/layout` on the page, mygo and gpuikit. The count is
kept by `scripts/check-workbench-regions.mjs` (25 regions, `docs/spec/workbench-regions.json`).

## 1. What differs today

Measured at 5d42ddc042: layout by hand has 35 calls on the page, 214 on mygo and 225 on gpuikit; generated components have 2416, 1853 and
2470. So two things remain in each host:

- The layout calls outside the generated components, which the record counts.
- The composition: which component holds which, in which order and with which text. The record does not count it. An account row is
  composed by `accountRow` of `settings-account-list.js`, `drawAccountRow` of `components_settings.go` and `account_row` of
  `components_settings.rs`. In the r15 captures this gives a row padding of 14 points on gpuikit and none on the page, and a second `+` in
  the add model button of both natives.

A region is done when both are gone.

## 2. The definition of a region

`docs/spec/regions/<region>.json` is a surface spec (`docs/spec/plugin-ui.md#surface-spec`): one node of kinds of `docs/spec/components`.
The renderer of each host already resolves such a tree and draws it with the generated components, and its dispatcher already holds the
workbench kinds (`settingsAccount`, `controlsButton`), so no second renderer is written.

- Numbers: gap, padding, size, grow and anchor stand in the look of each component as tokens; the generator writes them to `kinds.json`.
  The region tree holds no length of its own.
- State: the host gives the region one JSON value from its model. Texts that depend on a state stand in the tree (`Switch`), so no host
  writes a label.
- Commands: a press, a select and a commit name a command of core with its params, which the host runs in its own registry. No plugin
  and no service take part.
- Seats: a terminal card, a native view and a plugin surface are one leaf whose rect the engine gives; the host puts the view there.

Additions to the surface spec, for regions and plugins alike:

| Addition | Reason |
| --- | --- |
| `Each` takes the prop `key`, the row key of the nodes under it | an element of a row is addressed by its item (an account id, a model row) |
| the value `{"draft": "<expose>"}` reads the typed text of a field of the same row | the Set button sends what the key field holds |
| `commit.on` takes `input` | the identifier field reports its error while the person types |
| a field kind of the controls family takes a draft that starts at `now` | `controlsTextInput` shows a stored value |
| `settingsAccountKind` takes `tip` | the kind value shows its label as a tooltip, which each host now wraps by hand |

## 3. Cases

`docs/spec/cases/regions/<region>.json` holds the state, the seat, the token lengths, the leaf boxes, and the rect and the item of the
drawn nodes. Every host resolves the tree with its own renderer and must get the same rects exactly. The leaf boxes are given, so a case
compares tree and placement and no font; equal fonts are F2181. The apps are then measured by `scripts/measure-host-screens.mjs`.

## 4. What the engine needs (asked of F2183)

For settings-accounts: the tokens of `width` and `height` sent by the hosts, `wrap: true` of a row look, and a seat of content height.
For the later regions, look keys that the table drops today: margin, justify, push, fixed, shrink, maximum sizes, padding by axis or side,
grid columns, breakpoints, `place` anchors and heights of a text and a space.

## 5. Order

| Step | Regions | Why there |
| --- | --- | --- |
| 1 | settings-accounts | its screen has the most position findings (61 on mygo, 53 on gpuikit); no native view; three engine keys |
| 2 | settings-rows, settings-frame, settings-look, settings-plugins, setup | the rest of the same page, so the page then has one seat; breakpoints |
| 3 | sidebar, status-bar, space-row, project-column, title-bar | the bars around the plane; padding by axis, push |
| 4 | work-empty, home, toasts, notice-center, picker, dialogs, layers, debug | overlays and screens; grids and anchors |
| 5 | card, group, plane, work-area, document | the seats of native views |

Each region: the case first and red on the three renderers, then the tree drawn by each host, then its hand composition and layout deleted
and the record lowered (`--write`), then `engine` set true. `engine` is set only when all hosts place the region.

## 6. Decisions

- The account rows and the new account stand in the padding of a settings row (`settingsRowPad`), as `docs/spec/settings.md` says of wide
  controls. The page, the reference of r15, draws the account rows without it; the page changes.
- The add model button has the icon `settings-plus` and the label `모델`, as the button `추가` has its icon and label.

## 7. A2UI as the format of the trees

The trial ran A2UI at 0ceb6de783, `@a2ui/web_core` 0.18.0 (Apache-2.0), on node 26. Its own conformance cases pass: 900 of 900, with 1,149
skipped by its runner as work of the agent side, and the 230 unit tests of its resolver. Scripts then turned a tree of ours into components
of protocol 1.0 with our kinds as the catalog. They need a built clone of A2UI, so no test of this repository can claim them and they stay
out of it, with their result, beside the clone.

The converted trees draw the same nodes with the same texts in the same order as our page renderer: the three states of
settings-accounts (7, 52 and 54 nodes) and the room of clubhouse with 4 and 40 lines (46 and 274 nodes).

| Rule | A2UI | Seen by | For us |
| --- | --- | --- | --- |
| a value from the state, a value from the row | `{"@path"}`, absolute or relative to the row | run | same meaning as `/` and `item:/` |
| an event with resolved params | `event.context`, resolved at the press | run | same |
| a text of values | a function of the catalog | run | same as `format` |
| the key of a row | none: a template refuses `key`, and a row inserted above gives its node to another row | run | hard miss of its resolver. A member `key` of our own kind is valid in the format, and its resolver ignores it |
| a typed text | written into the data model | run | differs: rows sent again without the text lose it. A function of the catalog can read a draft of the host, so the format can hold it |
| `when`, `Switch` | none | run | a property `visible` of each kind and a node that draws nothing. Hidden nodes are still resolved: 135 nodes for 52 shown |
| `Each` beside other children | refused: a list of children is all static or one template | run | a node that draws nothing |
| a path computed from a row | refused | run | not needed while drafts are held by the host |
| a body drawn by the host (`slot`, `Region`) | a child by its id; a child chosen by data is refused | run | a named child of a kind covers `slot`; a tree inside a tree has no form |
| a window of a long list | none; a template draws at most 10,000 rows | run | a member of our kind and our own resolver |
| insert, remove or move one row | none: `null` empties a row and `-` is refused, so the whole list is sent | run | hard miss of its messages; our `ui.patch` stays |
| revision, stale, inert | none found | read only | our protocol stays |
| caps of nodes and bytes | none found beside the list cap | read only | our caps stay |
| the same reference inside itself at the same data is cyclic | a placeholder of the state `cyclic` | its cases, run | adopt for `Region` |
| a node whose values did not change emits nothing | | its cases, run | adopt only if the timing of our resolver needs it |

CPU time of one update and one walk of the tree on a loaded machine, a row of four nodes, median:

| Update | A2UI, 100 rows | A2UI, 1,000 rows | Our page renderer, 100 rows | Ours, 1,000 rows |
| --- | --- | --- | --- | --- |
| first build | 40 ms | 319 ms | not timed | not timed |
| one text of one row | 0.4 ms | 4.8 ms | the whole tree each time | the whole tree each time |
| every row new | 8.6 ms | 30 ms | 0.7 ms | 5.7 ms |
| a row inserted above | 4.2 ms | 34 ms | the whole tree each time | the whole tree each time |

The bar is 16 ms. The time inside mygo and gpuikit is not measured: A2UI has no Rust implementation, and our crate is not written.

| Option | Holds our trees | Cost | Risk |
| --- | --- | --- | --- |
| A. the A2UI format, our Rust resolver that passes its cases | yes, with our own members for keys, conditions, windows, drafts and trees in trees | every tree converted (the room grows from 5.8 to 9.5 KB, flat and by id), and its message, function and validation rules written in Rust | the version: the format changed twice since 0.9, and 0.14 to 0.18 hold 40 breaking entries in two months |
| B. our grammar, our Rust resolver, its rules where they fit | yes | `slot` and `Region` | none from outside |
| C. its TypeScript resolver as it is | no: keys and typed texts are lost | a JavaScript engine in mygo and gpuikit | above the bar at 1,000 rows |

Recommendation: B. C fails by two results of the runs. A holds our trees only through members that no other A2UI renderer reads, so a tree of ours
would not draw elsewhere and the format would gain us no exchange. The conversion is mechanical in the direction that the trial took, so a
surface that receives A2UI from an agent can be added as a converter at the border without changing the resolver.

Not run: A2UI 0.9.1 with our trees (only its own cases), its renderers, and its streaming of partial trees.

## 8. The grammar of slots and trees in trees

- `slot` is a member of a child and names the slot of its holder. `Each` and `Switch` hand their own `slot` to the nodes that they draw, and a
  node with a `slot` of its own keeps it. A name that the kind of the holder does not have is refused at the mount. A child without `slot` is a
  child of the body.
- `{"kind": "Region", "name", "state"}` draws the tree `name` in its place. `state` is a value, or an object of values, and `/` inside the tree
  reads it. The row key of the place stays. The node itself draws no element and takes `when` and `slot`.
- A shared part is the same kind: a tree of `docs/spec/regions/parts/<name>.json` with an object of values as its `state`. There is no second rule.
- A name without a tree is refused at the mount. A tree may hold itself, as a sub row of the settings does. The same name with an equal
  state inside itself is refused when it is drawn.
- `command` of an event slot is a value.

The renderers do not read these members yet. They are read first by the one resolver, with its cases red before.
