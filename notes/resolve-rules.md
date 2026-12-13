# The rules of the one resolver (F2190)

[한국어](resolve-rules.ko.md)

The page (`packages/workbench/spec-surface.js`), mygo (`spec_surface.go`) and gpuikit (`spec_surface.rs`) each resolve a surface spec. This
table holds every pure rule of the three at 737276f596, where they differ and what `packages/resolve` does. *Run* marks an answer that was
run on that host, *read* one that was read in its source. The grammar is [plugin UI](../docs/spec/plugin-ui.md#trees-slots-and-seats).

## 1. Rules that differ between the hosts

| Rule | Page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| array index of a pointer, `/01` and `/+1` | `null` (run) | element 1 (run) | `null` (read) | `null`, by RFC 6901 |
| text of `-0` | `0` (run) | `-0` (run) | `-0` (read) | `0`, by `number-texts.json` |
| text of `0.000001`, `1e21` | `0.000001`, `1e+21` (run) | the same (run) | `1e-6`, `1e21` (read) | the text of the page |
| text and equality of an integer beyond 2^53 | the double next to it (run) | the same (run) | the integer itself (read) | the double |
| `-0` equals `0` | yes (run) | no (run) | yes (read) | yes |
| a required prop that is missing | drawn (run: `cardButton` without `label`) | refused (read) | refused (read) | refused at the mount |
| a color that is no theme token | drawn (run) | refused (read) | refused (read) | refused |
| a member of a wrong type, such as `props` as an array | read as absent (read) | refused with the text of its decoder (read) | refused with another text (read) | refused at the mount with one text |
| an empty `valueName` | empty name (read) | `value` (read) | empty name (read) | refused at the mount, as the schema does |
| a `suggest` with an empty `list` or `command` | kept (read) | left out (read) | left out (read) | refused at the mount |
| order of the fields that an event reads | by param (read) | by field name (read) | by param name (read) | by param name |
| space before `@` in a suggestion | `\s` of JavaScript | `unicode.IsSpace` | `char::is_whitespace` (all read) | `White_Space` of Unicode |
| rows of an open suggestion list | beside the tree | beside the tree | children of the field (all read) | beside the tree; a host places them |

## 2. Rules that are the same in the three and wrong

| Rule | Today | Decision |
| --- | --- | --- |
| last text of a `format` whose value has no text | kept by the place: a row inserted above showed the text of another row, `A` (run on the page, read in two) | kept by spec path and row key |
| typed text of a field in a repeat of a repeat with equal inner keys | one draft for both: a secret typed in the row of `a` showed in the row of `b` (run on the page, read in two) | the second field of one name and key refuses the frame |
| `Each` without `key` | takes the key of its holder, so its fields share one draft (read in three) | refused at the mount |
| two elements of one key, an empty key | drawn (read in three) | refuses the frame |
| typed text of a removed row | kept and shown again when its key returns (run on the page, read in two) | ends when its row is known to be gone, section 4 |
| nodes over the cap | the whole tree is built first, then counted (read in three) | the build stops at the cap `steps`; under it the count stays exact |

## 3. Rules that are the same in the three and stay

- Values: `/` state, `item:` row, `item:/` in the row, `{text}`, `{format, values}`, else the literal. A missing value is `null`.
- Tests `eq`, `ne`, `in`, `empty`, `not`; a node whose `when` is false is not drawn.
- `Switch` by the text of `on`, then `default`, then nothing; `null` takes no case.
- Checks at the mount: unknown member, test of another form, lone brace, unknown name of a format, draft of an unknown field; in the order
  member, `when`, values by pointer, nodes by pointer.
- `List`: before a view the held rows; then the visible rows and one screen on each side, at most `windowRows`; a row that is not held is
  an empty row. One request per list; a reply to an older one is `stale`. `ui.scrolled` once per change.
- Field: a new prop replaces the text unless the person typed since; a commit on `blur` of an unchanged text runs nothing; an Enter during a
  composition runs nothing; a field without a prop is empty after its commit by Enter.
- Event: params resolved when drawn, a `{draft}` read at the event and never in the tree, left out when empty; `select` adds the chosen value.
- Suggestions: prefix of `name` without case, arrows wrap, Escape closes until the rows change, Enter or Tab runs the command.
- An inert surface keeps its tree and runs nothing. Messages of one frame apply together, and a refused frame undoes them all.
- Elements: `expose` with the part suffixes of its kind. Contexts: given by a kind while a prop has a value.

## 4. What the crate takes and gives

- **Data, no names of this product**: the kinds (slots, field prop, part suffixes, required and color props, contexts), the tokens, the caps
  and the trees come in with the mount. The prefix `ui <surface>` is a text that the host gives.
- **End of a typed text**: the draft of an `Each` row ends when the `Each` is drawn without that key. The draft of a `List` row ends when
  `rows.remove` takes the held row, or a new `ui.state` holds the whole list without the key; a row that only scrolled out keeps it. An
  `Each` or `List` that a `when` or a `Switch` hides keeps its drafts.
- **Outside**: clock, load times, promises, focus, caret measures and drawing stay in the host.

## 5. What the decisions ask of others

- `Each` without `key` today: `settings-accounts` (usage lines), `settings-rows` (keys), `settings-row` (badges), one case of
  `spec-kinds.json`, and four in `ui/room.json` of the plugin clubhouse, which needs its release before a host refuses it.
- Counted by running the page over 131 states of the region branches: no field shares a name and key. Only the eight edges of a layer share
  one, and they are no fields. The trees that use `slot` were not run; today's page refuses them.
