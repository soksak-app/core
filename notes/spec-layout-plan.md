# Spec surface layout from one spec (F2183)

[한국어](spec-layout-plan.ko.md)

Base: integrate/round4 92785c563b. Goal: the page, mygo and gpuikit place
every node of a spec surface (such as clubhouse ui/room.json) by one
generated rule, and shared cases check the placed rects, not only what is
drawn. Rules: docs/spec/spec-renderer.md (seats without a view, dispatcher,
generic kinds, windowed lists), docs/spec/plugin-ui.md (surface spec,
list stick and scroll), docs/spec/components/generic.json and card.json
(the look of each kind).

## 1. Inventory

Paths: page = packages/workbench, mygo = packages/workbench-mygo/src,
gpuikit = packages/workbench-gpuikit/src. "gen" marks a generated block
(generate-components.mjs from the component look); "hand" marks code that
a person wrote in the renderer or the host.

| # | Rule (spec) | page | mygo | gpuikit | same? | matches spec |
| --- | --- | --- | --- | --- | --- | --- |
| R1 | Root seat: the tree stands in cardSpecSurface, a column that fills its slot (card.json cardSpecSurface look {direction column, width fill, fillHeight}) | hand mount spec-host.js:217 into gen app.css:1265 `.spec-surface` flex column 100%/100% | hand: tree drawn straight into surfaceSlot components.go:38 (Box, FillWidth, FillHeight) via spec_host.go:359; gen cardSpecSurface components_cards.go:933 is never the root | hand: `fill(nodes)` components.rs:991, used at shell.rs:12140, `div().size_full()` with no flex | different | page; mygo by accident (a Box is a column); gpuikit no: a Column of fill has no flex parent, so it does not grow |
| R2 | Layer seat: the tree at the frame of the layer | spec-host mount into the layer slot (same root as R1) | hand placedSlot components.go:43 (Absolute, Size) at layers.go:907 | hand spec_layer_part with the R1 tree, shell.rs:12439 | different | as R1 |
| R3 | Kind to box: the dispatcher draws a node with the generated component of its kind | gen spec-kinds.js:121-131 | gen spec_kinds.go:306-334 | gen components_spec_kinds.rs:117-126 | same | all |
| R4 | Each and Switch are no box: their items join the children of the holder | hand spec-surface.js:414-429 | hand spec_surface.go:553-575 | hand spec_surface.rs:1049-1080 | same | all |
| R5 | Row direction row, cross align center, gap u-3 (genericRow look) | gen app.css:992 | gen components_generic.go:121 | gen components_generic.rs:342 | same | all |
| R6 | Row wrap breaks into lines (modifier wrap) | gen app.css:993 | gen components_generic.go:124 | gen components_generic.rs:347 | same | all |
| R7 | Column direction column, gap u-3, cross align stretch by default | gen app.css:1000 | gen components_generic.go:150 (ui.Column stretches) | gen components_generic.rs:470 (taffy stretches) | same | all |
| R8 | Column align start/center/end | gen app.css:1001-1003 | gen components_generic.go:154-162 | gen components_generic.rs:473-475 | same | all |
| R9 | Column scroll y: scrolls, may shrink below its content | gen app.css:1004 overflow-y auto and min-height 0 | gen components_generic.go:151 ui.Scroll().Column(), no min height | gen components_generic.rs:476 overflow_y_scroll, no min_h_0 | different | page (a scroller that keeps its content height never scrolls in a column) |
| R10 | Column fill: takes the room its siblings leave (modifier fill, look grow) | gen app.css:1005 flex 1 1 0, min 0 | gen components_generic.go:163 Grow 1 Shrink 1 Min 0, basis auto | gen components_generic.rs:477 flex_1 (basis 0) min 0 | different (mygo basis auto) | page and gpuikit; mygo shares by its content, not by the room |
| R11 | Band head/lines/foot: padding, rule, background (F2177, modifier band) | gen app.css:994-996, 1006-1008 | gen components_generic.go:127-135, 166-174 | gen components_generic.rs:350-377, 479-505 | same | all |
| R12 | TextArea fills the width of its row (look width fill) | gen app.css:1047 width 100% min-width 0 | gen components_generic.go:402 FillWidth | gen components_generic.rs:1430 w_full min_w_0 | same by text; the row share is unmeasured | case S2 decides |
| R13 | TextArea rows and maxRows bound its height | gen app.css:1049-1050 | gen components_generic.go:385 lines | gen components_generic.rs:1404 lines | same by text | case later |
| R14 | Button padding field-pad-y/u-6, border bw, line box of text-control | gen app.css:1012-1013 | gen components_generic.go:190 | gen components_generic.rs:666 | same by text | case S2 |
| R15 | Card column, gap u-2, padding u-3/u-4, border | gen app.css:1056 | gen components_generic.go:419 | gen components_generic.rs:1552 | same | all |
| R16 | List box column; grid layout wraps | gen app.css:1115-1116 | gen components_generic.go:699 | gen components_generic.rs:2150 | same | all |
| R17 | List scroll fills its room and scrolls (genericListScroll look grow, scroll) | hand specList spec-surface.js:1226-1270 into gen app.css:1123 flex 1 1 auto | hand specList spec_host.go:774-830 into gen components_generic.go:727 Grow Shrink Min 0 | hand spec_list components_spec.rs:1101 into gen components_generic.rs:2271 flex_auto min 0, inner size_full | same order (space, rows, space); basis same (auto) | all |
| R18 | List row padding 0 u-3 u-3 0 | gen app.css:1120 | gen components_generic.go:717 | gen components_generic.rs:2210 | same | all |
| R19 | List space before/after at the sum of row heights | hand spec-surface.js:1239-1245 | hand spec_host.go:812-820 | hand components_spec.rs (spec_list) | same model (specListRows in each) | all |
| R20 | Fixed leaves: Dot u-3, Avatar set-badge-h, Badge set-badge-h, Progress u-2 | gen | gen | gen | same | all |

Count: 20 rules. 16 are generated on all three hosts and agree by text.
4 differ: R1 and R2 (root and layer seat, hand in each host), R9 (scroll
min height) and R10 (fill basis on mygo). The composer of room.json sits
at the bottom where the root is a flex column whose Column of fill grows
(page, mygo) and under the content where it is not (gpuikit, R1).
Fact: gpuikit `fill` has no flex. Guess: the tauri and wails apps that
drew the composer at the top were built before F2177 gave the page root
its height; case S1 on the page decides.

What no case checks today: spec-kinds.json and ui-kinds/*.json compare
the drawn tree (kinds, props, names), never a rect.

## 2. Mechanism

Finding: the per-kind style is already generated from one place, the
`look` of each component. Drift comes from two sources:
1. hand seats (R1, R2, R17, R19) that each host writes around the tree;
2. the translation of one look key (grow, scroll, fill) into each
   framework, written three times inside generate-components.mjs, so one
   key can mean flex 1 1 0 on the page and grow with basis auto on mygo.

Decision:
- Generated: one layout table in scripts/generate-components.mjs,
  `LAYOUT`, that maps each layout key of a look (direction, gap,
  padding, grow, align, scroll, width fill, fillHeight, min sizes) to the
  emission of each framework. Every emitter reads that table, so one key
  is one rule. A change of a rule is a change of one row.
- Generated: the root seat. Each host draws the tree in the generated
  cardSpecSurface (gpuikit `fill` and mygo surfaceSlot-as-root go away for
  spec surfaces); the seat itself (card slot, layer frame, section) stays
  a thin hand adapter that only gives a size.
- Not generated, kept as a thin hand adapter: the windowed list
  (measure, scroll, report), because it reads host scroll state and
  events; its boxes are generated components (genericListScroll,
  genericListSpace, genericListRow) and its arithmetic is specListRows,
  which has shared cases already.
- No `specLayout(node)` function per host on top of the generated
  components: it would hold the same look a second time. The generated
  component of the kind is the specLayout of that node.

## 3. Cases

docs/spec/cases/spec-layout.json: each case is a spec tree, a surface
size and the expected rect {x, y, w, h} of each named node (a key left out
is not checked), computed from the spec rule and the default scale (text
13, radius 6: u-2 4, u-3 6, u-4 8, u-6 12; bw 1; set-badge-h 20). Hosts
compare within 0.5 pt. Named nodes are named by `expose`; the test
harness of each host reads the rect of a node by its drawn path.

## 4. Order of the switch

1. R1/R2 root seat (generated cardSpecSurface in every seat).
2. R10 fill basis, R9 scroll min height (one LAYOUT row each).
3. R12/R14 row share of a fill field beside a fixed button.
4. Bands and alignment (already same; cases keep them).

## 5. Revision: one numeric placement model and one solver

Status of sections 1 to 4 at 6a4baeb40c: the 7 cases of spec-layout.json
pass on the page, mygo and gpuikit; the rules R1, R2, R9, R10 and the
mygo cross default are fixed by LAYOUT and the generated root. That is
still three flex engines (CSS flex, mygo ui, taffy) whose defaults
(cross align, basis, scroll minimum) each host pins by a mapping. A new
default of one engine can drift again. The revision removes the engines
from spec surfaces.

Model (all values explicit, no engine default):
- A node is a stack: `axis` row or column, `padding` [t, r, b, l] px,
  `gap` px, `cross` start, center, end or stretch.
- Each child has a size per axis: a px token, `content` (its measured
  size) or `fill` with a weight; and optionally an `anchor` (an edge
  and an offset) that takes it out of the flow.
- A scroll stack lays its children out at an unbounded main size and
  shows its own size; the solver returns the content size beside it.

Solver (docs/spec/spec-layout.md, step by step, pure function):
`solve(tree, seat {w, h}, measure) -> rect per node`. Steps: resolve the
main size of each fixed and content child, share the rest among the fill
children by weight from 0, place along the main axis with the gaps,
place across by `cross`, recurse, then place the anchored children.
Text size is the only host input: `measure(node, maxWidth) -> {w, h}`.

Hosts: the same solver in JS, Go and Rust (generated from one table of
steps where it can be, else three short ports checked by the same
cases). A host draws each node absolutely at its solved rect, with no
flex of its engine for a spec surface.

Cases: spec-layout.json grows a `measure` table (text sizes per node);
the three solvers must give identical rects for it (exact), and the
real apps stay within 0.5 pt by the F2181 tool.

Order: write docs/spec/spec-layout.md and its cases, then the JS
solver, then Go and Rust, then switch the room (clubhouse ui/room.json:
the composer is anchor bottom of the root), then the components.

## 6. Revision: one engine, one implementation

Section 5 gives three ports checked by cases: still three
implementations. The engine is one crate, used native and as wasm.

Crate `packages/layout` (Rust, no GPUI): `solve(tree, seat, measures)
-> rects`, one call. It wraps taffy at the version gpuikit already
lays out with (Cargo.lock: taffy 0.15.1, used by gpui-pre 0.3.15 and
gpui-fast 0.1.20), so gpuikit's own engine and ours are one engine.
The input is the numeric layout of spec-layout.md (every field
explicit, mapped 1:1 to taffy styles with no taffy default left).

Hosts:
- gpuikit links the crate natively.
- page: the same crate built for wasm32-unknown-unknown, one exported
  call over a byte buffer (JSON in, rects out), no per-node JS calls;
  preferred to npm taffy-layout 4.1.1, whose API we do not control.
- mygo: the same .wasm run by wazero (pure Go, Apache-2.0, no deps),
  so no cgo.
Every host places each node absolutely at its rect; no host flex for
spec surfaces.

Text, phase 2: measures come from the crate too, one shaper with the
same bundled font files: cosmic-text 0.19 (MIT/Apache, pure Rust,
shaping and line layout, runs in wasm32). Phase 1 keeps the
`measures` input from the host, shaped so phase 2 drops it.

Cases: spec-layout-solver.json. Native and wasm must give bit-equal
rects (exact equality). Then the F2181 tool on the four apps.

Dependency checks done offline against the local caches (2026-12-13):
- taffy 0.15.1: in the cargo registry cache, MIT, rust-version 1.71,
  deps serde, slotmap, smallvec (all cached).
- cosmic-text 0.19.0 and swash 0.2.10: in the cargo registry cache.
- rustup target wasm32-unknown-unknown: installed.
- wazero: NOT in the Go module cache. It needs one fetch
  (`go mod download github.com/tetratelabs/wazero@v1.12.0`) before the
  mygo host can build offline; then it is vendored by the go.sum.

The ports of section 5 (spec-layout.js, spec_layout.go,
spec_layout.rs) were built before this revision was written; they are
replaced by the crate and deleted when the hosts switch.

### 6.1 Step 4 design: the crate takes the drawn tree

If each host turned its drawn nodes into layout nodes, that builder would
be three implementations again. So:
- The generator writes one table, `packages/layout/kinds.json`, from the
  look and the modifiers of every spec-drawn component: a holder kind
  (parts row) gives axis, gap, padding (plus the border width on its
  sides), cross, grow, width fill, fillHeight, min sizes and scroll, and
  each modifier the same fields under its prop and value; every other
  kind is a leaf.
- The crate embeds the table and solves the drawn tree directly:
  `solve_drawn({drawn, seat, lengths, measure})`. The drawn tree is the
  `SpecDrawn` of each host (kind, props, children); lengths are the
  token values (u-k, chrome metrics, bw) the host resolves already by
  generated code; measure is the box size of each leaf by its path.
- Phase 1 leaf measure is the box of the leaf as its generated component
  draws it (a text, a button with its padding, a field). Phase 2 moves
  text shaping into the crate and the leaf measures with it.
- Each host draws each node absolutely at its rect: one absolute box
  per drawn node with the generated component inside it at the rect
  size; check-spec-layout then refuses any flex call in the spec
  renderers, only the absolute box adapter is named.
