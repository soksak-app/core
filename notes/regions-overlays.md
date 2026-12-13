# Region specs of the overlays (F2190)

[한국어](regions-overlays.ko.md)

The regions toasts, notice-center, picker, dialogs, layers and debug. Each section names how the hosts differ today, the decision, and
what the engine or a look lacks. The rules stand in the spec text; this file holds only the comparison.

## toasts

Sources: `packages/workbench/notice-view.js:98` (page), `packages/workbench-mygo/src/errors_screen.go:671` (mygo),
`packages/workbench-gpuikit/src/screens.rs:53` (gpuikit), and the generated `toastStack` of each.

| Difference | page | mygo | gpuikit | Decision |
| --- | --- | --- | --- | --- |
| Actions of a toast | all, `notice-view.js:163` | all, `errors_screen.go:906` | only `카드로 가기`, `screens.rs:111` | all of them |
| What a press of an action runs | the command, then a close by a listener, `notice-view.js:173` | the command, `errors_screen.go:928` | the command, `screens.rs:119` | `core.notices.act {id, action}`, which closes the toast too |
| Item of an action element | none, `notice-view.js:171` | the notice id, the same for two actions, `errors_screen.go:928` | `<id>:<label>`, `screens.rs:116` | `<id>:<n>` |
| Width of the line form | its parts | the whole stack, `errors_screen.go:814` | its parts | its parts, at most the stack |
| Long title in the line form | wraps and is clipped | wraps in a narrowed column | wraps and is clipped | one line with an ellipsis |
| Gap of the collapsed deck | 8 - 10 = -2 | -2 | -2 | -10, the lift alone |
| Gap of the spread deck | 8 + 8 = 16 | 16 | 16 | 8, as the text says |
| Scale of a toast behind | a transform, no place changes | a transform | a smaller layout, `components_errors.rs` `ToastStack::behind` | a scale about the center that changes no place |
| Toasts when the center opens | those shown stay, `notices.js:105` | they stay, `errors_screen.go:275` | all are hidden, `toasts.rs:191` | they stay |
| Place beside the drawer | under the drawer | under the drawer | not drawn | left of the drawer |
| Color of the info mark | `rail` | `rail` | `rail` | `rail`; the parity text said `focus` |

The seat of the region is the whole window. The numbers of the anchors at the default theme:

| Form | Right edge of the seat | Bottom edge of the seat | Width | Height |
| --- | --- | --- | --- | --- |
| card, deck | offset 12 | offset 24 + 10 = 34 | 330, at most the seat less 24 | at most half of the seat |
| line | centered | offset 24 + 12 = 36 | the same, the line as wide as its parts | the same |
| beside the drawer | offset 380 + 12 = 392 | the same | at most the seat less 404 | the same |

### State

The host gives `form`, `spread`, `drawer`, `shown` (the number of drawn toasts), `rest` (the number of the others), `openNext` (the value
that a press on the count sets), `cards` (the toasts drawn as boxes, the newest last) and `line` (no toast or one). A toast is `id`,
`kind`, `title`, `count`, `text`, `turning`, `actions` (`id`, `action`, `label`; the first only in `line`), `left` (null without a timer),
`time` and `held`.

### Needed

| Needed | Where | Why |
| --- | --- | --- |
| `toastStack` and `toastBar` in the kinds table | generator, `engineKinds` | the part kinds `stack` and `countdown` are no kind of the engine |
| An anchor of two axes whose offset is a sum of lengths: `right`, `left` and `bottom` as lists of tokens, and the place between left and right (`end`, `center`) | look of `toastStack`, engine | right 12 and bottom 24 + 10; the engine has one edge of one offset |
| `maxWidth` by the room between the left and right offsets | look of `toastStack`, engine | the narrow window |
| `maxHeight` as a share of the seat (`toast-stack-share`) | look of `toastStack`, engine | half of the window, then it scrolls |
| A negative `gap` | look modifier `form` `deck`, engine | the collapsed deck; `spread` sets the gap back to `toast-gap` |
| Scroll that starts at the end and follows it (`stick` `end`) on a box | look of `toastStack`, hosts | the newest toast stays in view |
| An anchor inside the border and outside the padding, with the width `fill` | look of `toastBar`, engine | the bar lies on the bottom edge of its box |
| `shrink` `width` in the engine, and for a text of `wrap` `ellipsis` | look of `toastHead` and `toastLineTitle` | the title gives way, the action, the count and the close control do not |
| A fixed width is at most the room across its holder | engine | step 3 of the solver says so; a `toastBox` of 330 in a room of 296 stands at 330 today |
| `toastLineTitle`, the title of the line form: `wrap` `ellipsis` | component of `toast.json`, made with the host part | the title of the card form wraps |
| `role` `alert` or `status` with the title as its label | `toastBox`, `toastLine` | the tree has no prop for it |

### Replay on the page

With the current engine each toasts case with a toast stops at `the engine has no kind
toastStack`. The row of each node passes in every case. The boxes of the toasts solved alone in a seat of the stack width give the rects of
the cases (the width of the line apart, which that seat stretches), except where `shrink` and the bound of a fixed width are missing.
