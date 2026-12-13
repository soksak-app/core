# Spec surface layout

[한국어](spec-layout.ko.md)

This specification defines where each node of a spec surface stands (`spec-renderer.md`). The place of a node is a number computed by
one solver from the layout of the tree, the size of its seat and the measured sizes of its texts. The page, mygo and gpuikit run the
same solver and draw each node absolutely at its solved rectangle; no host lays out a spec surface with its own layout engine, so equal
inputs give equal rectangles on every host. The only input that a host gives is the measure of a text; that equal fonts give equal
measures is a check of its own (F2181).

## Layout of a node

Each node of the drawn tree has a layout, written by the generator from the look of its component (`components/*.json`) and the props
of the node. Every field has a value; none is left to a host.

| Field | Values | Meaning |
| --- | --- | --- |
| `axis` | `row`, `column` | the axis along which the node stacks its children, its main axis; the other is its cross axis |
| `padding` | `[top, right, bottom, left]` points | the room between the box of the node and its children |
| `gap` | points | the room between two children that stand in the flow |
| `cross` | `start`, `center`, `end`, `stretch` | the place of a child across the main axis that gives no cross size of its own |
| `width`, `height` | `{px: n}`, `"content"`, `{fill: w}` | the size of the node on each axis in its holder: a fixed length, its content, or a share of weight w > 0 of the room that its holder leaves on its main axis |
| `min` | `[width, height]` points | the least size of the node on each axis |
| `scroll` | `none`, `y` | a node of scroll y lays its children out at an unbounded height and shows them at its own height |
| `border` | `[top, right, bottom, left]` points | the border width of each side, outside the padding |
| `margin`, push | `[top, right, bottom, left]` points | the room outside the box; a pushed node takes the free room of the main axis before it |
| `justify` | `start`, `center`, `between` | the place of the flow children along the main axis |
| `align` | none, or a value of `cross` | the place of this node across the main axis of its holder, over the `cross` of the holder |
| `basis` | none, points or `content` | the main size that a fill starts from, 0 for none; a fill of a basis gives way below it |
| `shrink` | yes or no | whether the node gives way on the main axis when the children need more than the room, down to its `min` |
| `max` | `[width, height]` points | the most size of the node on each axis |
| `wrap`, `line_gap` | yes or no, points | the children wrap into lines at the width of the holder; the gap between two lines, the `gap` when none is named |
| `reverse` | yes or no | the flow children stand from the end of the main axis |
| `columns` | none, or tracks | the children stand in a grid row by row: a length, the width of the content, a share of the room, or equal columns of at least a length |
| `place` | none, or `[top, right, bottom, left]` offsets | the node stands out of the flow at its offsets from the inside of the border of its holder, and in the middle of an axis that names none |
| `anchor` | none, or `{edge, offset}` with edge `top`, `bottom`, `left` or `right` | a node of an anchor stands out of the flow of its holder, at the offset from that edge inside the padding of the holder |

A `fill` on the cross axis of the holder means the whole cross room of the holder, as `cross` `stretch` does for that child.

### Layout of a component

A component states how it is laid out in the field `layout` of its spec, and so does each part, each modifier and, for every child of the
component, `items`. The field is the input data of the layout engine and no stylesheet: its names and their meaning are the CSS properties
without shorthands. `packages/layout/css/style.mjs` holds the one list of them with their keywords, and `component-layout.schema.json` states
the form. Colors, the color of a border, corners, shadows and fonts stay in `look`. `scripts/component-layout.mjs` reads the field and refuses
an unknown property, a shorthand, an unknown length and a wrong keyword with the file and the path.

| Value | Meaning |
| --- | --- |
| a keyword, `"50%"`, `0` | as CSS reads it; `flex-grow`, `flex-shrink` and `aspect-ratio` take any number from 0 |
| a name, such as `"u-3"` | the length of a chrome metric, of a step of the scale or of `bw`, the border width |
| `{"prop": name}` | the number of a prop of the node |
| `{"share": name}` | a declared share as a percentage |
| `{"sum": [...], "less": [...]}` | the sum of the first lengths less the others |
| `{"times": [...], "negative": true}` | the product, below zero with `negative` |

`layoutParams` names the props that only the layout reads. A modifier replaces the properties that it states while its prop holds. The
generator writes the layout of a component to its kind in `packages/layout/kinds.json` as `{holder, layout, items, parts, modifiers}`, in
place of the placing keys of its look, so each kind has one description and the engine reads only that. `layoutTokens` names the lengths
and shares that the layouts read. A component that states no layout yet has the kind of its look.

The layout states the place of a component, so the field `place` beside `layout` is refused. `PLACE_KEPT` of `scripts/component-layout.mjs` is
the closed list of the components that a host or the kit of the view documents still places by `place`, each with its reason; a component
leaves it with the commit that ends this.

The commit that moves a region of the workbench to its tree also deletes the CSS of that region that was written by hand.

## The solver

`solve(tree, seat, measure)` returns the rectangle `{x, y, w, h}` of each node, relative to the seat, for the tree, the seat size
`{w, h}` and `measure(node, width)`, which gives the size `{w, h}` of the content of a leaf node (a text, a field) laid out at most
`width` wide. The root takes the seat: its rectangle is `{0, 0, seat.w, seat.h}`. A seat whose `h` is null, the
seat of a region in a scrolling page, has the height of its content: the rectangle of the root gives that height. Each holder of a known rectangle then places its
children by these steps, and each child places its own children the same way.

0. Each measured size of a leaf is taken up to the next 1/64 of a point, on each axis, before the solver reads it: the grid of the
   LayoutUnit of Chrome, which lays a measured text width out at the next 1/64 up (`packages/workbench/test/layout-unit.test.mjs`
   measures it). The engine rounds every measure so, for every host, so a text whose shaper gives 25.840332 on one host and 25.84375 on
   another stands at 25.84375 on both.
1. The room of the holder is its rectangle less its padding: `inner = w - left - right` across a row's cross axis and so on.
   Let `main` be the length of the room on the main axis and `crossRoom` its length on the cross axis.
2. The children of an anchor leave the flow; the others are the flow children, in their order.
3. The cross size of each flow child: its `{px}` on the cross axis; `crossRoom` for a `fill` or for `cross` `stretch` of the holder; else
   its content cross size (step 4). It is at least its `min` on that axis and at most `crossRoom`.
4. The content size of a node on an axis: for a leaf, `measure(node, width)` with `width` its known width, or the room of its holder; for
   a holder, the sum along its axis (or the largest across it) of the content sizes of its flow children, plus the gaps and the padding.
5. The main size of each flow child of a `{px}` or `"content"` main size is that length, at least its `min`. Let `used` be their sum plus
   the gaps between all flow children (`gap × (n - 1)`).
6. The free room is `free = max(0, main - used)`, for a holder of scroll `y` too, whose main length is its own height. Each `fill` child
   of weight `w` takes `free × w / W`, W the sum of the weights, from 0, at least its `min`, so a fill child inside a scroll takes the
   height of the scroll and a taller content overflows it into the content of the scroll, as a page flex column of `overflow-y: auto`
   gives it (measured in Chrome: a fill of 400 in a scroll of 400 for a content of 120 and of 520, whose scroll height is 520). A fill
   child never takes room from a fixed or a content child.
7. The flow children stand along the main axis from the start of the room, each after the previous one and the gap.
8. Across, a child stands at the start of the room, at its center (`(crossRoom - size) / 2`), or at its end, by `cross` of the holder;
   `stretch` and `fill` stand at the start at the whole room.
9. A child of an anchor takes its content size on each axis (or its `{px}`, or the room for a `fill`) and stands at `offset` from its edge
   inside the padding of the holder; on the other axis it stands as step 8 places it.
10. The lines of a wrapped holder and of columns share the free height of the holder equally, and each child stands in its line by
    `cross`; the lines of a reversed holder stay packed at the start.
11. A holder of scroll `y` keeps its own rectangle; its children stand in its content at the places of steps 7 and 8 less the scroll
    offset, and the solver returns its content height beside its rectangle.

All numbers are points of the window at the frame factor 1; the solver rounds nothing, and a host rounds to its device pixels only when
it paints.

## The drawn tree

A host sends the engine its drawn tree, not layout nodes: each drawn node as its kind, its path, its props and its children, the seat,
the length in points of each token that the kinds table names (`packages/layout/kinds.json`, which the generator writes from the look of
each component and its modifiers, with the list `tokens` of those names: a step of the scale, a chrome metric or a theme length) and the
box of each leaf. The engine reads the look of each kind and of each modifier whose prop holds, places a height or a width that names a
length parameter of the component at the prop of the node of that name, makes a `square` node as wide as its fixed height, adds the border
width `bw` to the padding of each bordered side, and places the roots in the generated root `cardSpecSurface`. A List puts each child in
its row part at `<path>/row/<index>`; a windowed list stands in its scroll at `<path>/scroll` between the spaces of the rows before and
after its drawn rows, at `<path>/before` and `<path>/after`.

A look by the width of the holder (`ranges`, the breakpoints of a component) holds while the room of the holder is narrower than its
width, the narrowest one that holds; the look of a modifier lies over it, as the page cascades them. A padding names each side that it
writes, so a modifier of one side keeps the others. The generator stops on a look key that is neither written to the table, nor listed as
placing nothing, nor listed as a gap of its component with the reason (`ENGINE_GAPS` of `scripts/generate-components.mjs`).

### Leaves

The box of a leaf is the box that its generated component draws. Every host measures by this one procedure, which the engine leads:

1. The host frees the element of each leaf from its holder, reads its size at its own content width and gives it as `measure`, by path. A
   space of a windowed list has the width 0 and the height of the rows that it stands for. The engine refuses a leaf without a measure.
2. The engine solves. When the width of a leaf in the answer is not its own width, its height can follow that width (a wrapped text, a
   field of lines), so the answer holds `ask`: the width of each such leaf, by path.
3. The host measures each asked leaf at that width, gives `[width, height]` as `heights`, by path, and solves again. The answer of an
   input with the heights holds no `ask`, and its rectangles are the placement.

### Placement

Each host draws every node in an absolute box at its rectangle, relative to the box of its holder inside the border of the holder, and
lays out no node with a flex of its own; `scripts/check-spec-layout.mjs` refuses a layout call in a renderer outside the adapters that it
names. A holder of scroll `y` holds a space of its content height, so its content scrolls.

### Workbench regions

`workbench-regions.json` names every region of the workbench (the title bar, the sidebar, the accounts of the settings) with the
generated components that it draws and each function of a host that lays it out by hand, with its count of layout calls.
`scripts/check-workbench-regions.mjs` refuses a function with hand layout and a component that no region names, and a count above the
recorded one; a recorded count only goes down. `engine` is true for a region whose rectangles come from the solver on every host.

### The recorded placement

Each host declares the status `core.ui.layout`: `surfaces`, the last placement of each drawn spec surface, ordered by surface. An entry
holds `surface`, the id of the surface, `input`, the exact last input of the engine (`drawn`, `seat`, `lengths`, `measure`, `heights`),
`answer`, its `rects` or the `error` of a refusal, and `drawn`, the box `[x, y, w, h]` of each path as the host laid it out in its last
frame, relative to the seat at no scroll. A refusal is an error of the host as well.

`scripts/compare-spec-layout.mjs` reads the status of the hosts through `sok` and compares it level by level: the keys of the input, the
answer, then the drawn boxes of each host against its own answer. Numbers are equal as 32-bit floats, with no tolerance;
a web view keeps a length in units of 1/64, so a box of a page host is the rectangle taken down to that grid. The first level
that differs is the cause: an input that differs is a fault of the host that gave it, an answer that differs at equal inputs one of the
engine module, and a box that differs from the answer one of the placement of that host.

## Cases

`cases/spec-layout-solver.json` holds layout nodes and `cases/spec-layout-drawn.json` drawn trees, each with the seat, the measures and
the expected rectangles; the native crate, the module of the page and the module of mygo give them exactly. `cases/spec-layout.json`
holds each case as a spec tree, a seat size and the expected rectangle of each named node, which each host gives within 0.5 points while
it draws the tree at the rectangles of the engine with its own measures.
