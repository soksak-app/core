# Cases of the layout engine read in Chrome

[한국어](README.ko.md)

The layout engine (`packages/layout`, [spec surface layout](../../../docs/spec/spec-layout.md), F2183) takes trees of CSS styles, and Chrome
is the reference of its answers. This folder holds the tools that lay a tree out in headless Chrome and the cases that they write. No
tool here knows an engine: a case is a tree, a seat, the sizes of its leaves and the rects of Chrome.

## A case

`cases/<set>.json` is `{summary, source, chrome, cases}`; `chrome` is the version that measured. A case is
`{name, seat, tree, measure, rects}`:

- `tree`: a node `{id, style, children}`. `style` holds CSS longhand properties by their CSS names (`style.mjs` lists them and their
  values). A number is a length in px, or a plain number for `flex-grow`, `flex-shrink` and `aspect-ratio`; a text is a keyword or a
  percentage (`"50%"`). Each node states `display`, `box-sizing` and `position`; every other property that a node leaves out has its CSS
  initial value.
- `seat`: `{w, h}`, the definite size of the block that holds the tree, or null on an axis for the size of the content. The tree stands at
  the start of the seat as an item of a flex row that aligns at the start.
- `measure`: `{id: [width, height, least]}` for each leaf with a content: the width and the height of its content, and the width of its
  longest word, under which it does not give way. Without `least` the content is a box that never gives way.
- `rects`: `{id: {x, y, w, h, content}}`, the unrounded border box relative to the seat, or null for a node without a box (`display:
  none`). `content` is there for a node of `overflow-y: scroll`: its scroll height
  (`scrollHeight` of CSSOM View), the height of what it scrolls inside its border, at least its own. Scrollbars take no room.

Chrome cuts each length to 1/64 px and a border to a whole px. The rects of a case are free of that: `measureFine` lays the case out 64
times as large and divides its rects by 64. An engine that rounds nothing gives each number within 1/64 px of the case.

## The tools

- `chrome.mjs`: `measure(cases)` gives the rects of Chrome, `measureFine(cases)` those without its grid.
- `import-taffy.mjs <checkout of taffy>` writes `cases/taffy.json` from the flexbox fixtures of taffy (MIT, `LICENSE-taffy`). It compares
  its border-box rects with those of the `tests/xml` of taffy, which another Chrome gave, and prints each difference: a fixture with
  scrollbars that take room, or with a text that wraps, which a case holds as a content of a fixed height.
- `region-styles.mjs [--write] [--drop] [<group>...]` compares the rects that the cases of the workbench regions state with those of Chrome. It
  takes the CSS of each component from `regions/<group>.mjs` and needs no component of the page, so it compares a region before a host draws
  it. A new group adds its table there, and `layout-css-regions.test.mjs` holds it to Chrome. `--write` writes `cases/regions-<group>.json`,
  and `--drop` counts the stated rects that differ without each declaration. A table states a component as a function of its props or as data:
  its `layout`, the `modifiers` of its props, its `parts` with the places of the slots, and the layouts `below` a width of its container. A
  case that uses a value outside the form of a case, such as a grid, is compared and not written, and `--write` names it.
- `random.mjs <seed> <count>` prints the inputs of random trees. The seed alone decides them. `reduced` takes one that fails down to the
  least input that fails still.
- `find.mjs [--write] [--module <file>] <seed> <count>` lists the kinds of random trees to which the engine gives other rects than Chrome,
  each taken down to its least tree. `--write` adds one case of each new kind to `cases/found.json`.
- `engines.mjs` runs the engine: its module for wasm32 in Node and the native crate (`examples/layout_solve.rs`). Run as a program it
  prints the answer of the native crate for each line of its input.

## What the cases hold

`packages/workbench/test/layout-css-cases.test.mjs` runs the cases through the module in Node and the native crate,
`packages/layout/tests/css_cases_test.rs` through the native crate, and `packages/workbench-mygo/src/layout_css_cases_test.go` through the
module in wazero: each number within 1/64 px of Chrome. `refused.json` holds the texts that the engine refuses and the words that its
error names. The random trees hold that an input gives the same bytes again, that the native crate and both runs of the module give the
same bytes, that the order of the keys changes nothing, and that an answer fed back as places and sizes changes no rect.
