// The placement of a spec surface on the page by the one layout engine (packages/layout, docs/spec/spec-layout.md, F2183): the drawn
// tree goes to the engine with the length of each token of the kinds table, read from the custom properties of the surface root, and
// the box of each leaf as its generated component draws it; each node then stands in an absolute box at its rect, so no flex of the
// page places a node of a spec surface. mygo and gpuikit place the same tree at the same rects. A leaf whose height follows its width
// (a wrapped text, a field of lines) is measured again at the width that the engine asks for, and a size that changes after the draw (a field that
// grows, a list space) places the tree again.
import { genericListSpaceElement, genericListSpacePlace } from "./components-generic.js";
import { layoutEngine } from "./layout-engine.js";

/** The engine of the page: the module layout.wasm beside this file, instantiated once. */
let engine = null;
export function specLayoutEngine(url = new URL("./layout.wasm", import.meta.url)) {
  // default: the page fetches the engine once, so a later call takes the first one.
  engine ??= fetch(url).then((response) => {
    if (!response.ok) throw new Error(`${url}: ${response.status}`);
    return response.arrayBuffer();
  }).then((bytes) => layoutEngine(bytes));
  return engine;
}

/**
 * The length in points of each token of the kinds table on el, the root of a surface, as the theme and the scale set them. A token of
 * an expression (--gutter) has its length as the scroll margin of el, which the browser computes in px and which places nothing.
 */
export function specLengths(solver, el) {
  const style = el.ownerDocument.defaultView.getComputedStyle(el);
  const lengths = {};
  for (const name of solver.tokens) {
    const text = style.getPropertyValue(`--${name}`).trim();
    if (text === "") continue;
    if (/^-?[\d.]+(px)?$/.test(text)) {
      lengths[name] = Number.parseFloat(text);
      continue;
    }
    el.style.scrollMarginTop = `var(--${name})`;
    lengths[name] = Number.parseFloat(style.scrollMarginTop);
    el.style.scrollMarginTop = "";
  }
  return lengths;
}

/** The props of a drawn node that a modifier of the kinds table reads: its words, numbers and flags. */
function propsOf(node) {
  const props = {};
  for (const [name, value] of Object.entries(node.props)) if (["string", "number", "boolean"].includes(typeof value)) props[name] = value;
  return props;
}

/**
 * The drawn tree of the engine: each node that drew an element, by its path, with the drawn nodes under it when its kind holds
 * children; leaves gets the path of each leaf of the engine, the spaces of a windowed list too.
 */
function drawnOf(kinds, nodes, placed, leaves) {
  return nodes.filter((node) => placed.has(node.path)).map((node) => {
    const holder = kinds[node.kind]?.holder === true;
    const windowed = placed.has(`${node.path}/scroll`);
    if (!holder) leaves.push(node.path);
    if (windowed) leaves.push(`${node.path}/before`, `${node.path}/after`);
    return { kind: node.kind, path: node.path, props: propsOf(node), children: holder ? drawnOf(kinds, node.children, placed, leaves) : [], windowed };
  });
}

/** The kind of the space before and after the drawn rows of a windowed list. */
const SPACE = "genericListSpace";

/** The sizes that this placement wrote on each element, so a measure tells them from the sizes that a component writes itself. */
const written = new WeakMap();

/** Clears the size that the last placement wrote on el; a size that the component wrote since stays. */
function clearWritten(el) {
  const last = written.get(el);
  if (last === undefined) return;
  if (el.style.width === last.width) el.style.width = "";
  if (el.style.height === last.height) el.style.height = "";
}

/** The box [w, h] of each leaf of leaves as its component draws it: at its own width, or at its width in widths. */
function measureLeaves(leaves, widths) {
  for (const [path, el] of leaves) {
    if (el.dataset.layoutKind === SPACE) continue;
    clearWritten(el);
    el.style.position = "absolute";
    el.style.width = widths === null ? "max-content" : `${widths[path]}px`;
  }
  const measure = {};
  for (const [path, el] of leaves) {
    // A space of a windowed list has the height of the rows that it stands for, which the list writes (specList).
    if (el.dataset.layoutKind === SPACE) measure[path] = [0, Number.parseFloat(el.style.height) || 0];
    else {
      const rect = el.getBoundingClientRect();
      measure[path] = [rect.width, rect.height];
    }
  }
  return measure;
}

/** The width of the left and top border of el, which an absolute child is placed inside. */
function borderOf(el) {
  const style = el.ownerDocument.defaultView.getComputedStyle(el);
  // default: a side of no border has the width 0.
  return [Number.parseFloat(style.borderLeftWidth) || 0, Number.parseFloat(style.borderTopWidth) || 0];
}

/**
 * Places the drawn nodes of root, the generated root of a spec surface, at the rects of the engine: placed holds the element of each
 * drawn node and part by its path. With content the root takes the height of its content, as a region in a scrolling page. It returns
 * the last input of the engine and its answer: the rects, or the refusal {error}, which the caller reports.
 */
export function specPlace(solver, root, nodes, placed, { content = false } = {}) {
  const paths = [];
  const drawn = drawnOf(solver.kinds, nodes, placed, paths);
  const leaves = paths.map((path) => [path, placed.get(path)]);
  const holders = new Map([...placed].map(([path, el]) => [el, path]));
  const box = root.getBoundingClientRect();
  const seat = { w: box.width, h: content ? null : box.height };
  const lengths = specLengths(solver, root);
  // The one measuring procedure of every host (docs/spec/spec-layout.md#leaves): the natural box of each leaf, then the height of each
  // leaf that the engine asks for at its width.
  const input = { drawn, seat, lengths, measure: measureLeaves(leaves, null), heights: {} };
  let answer = solver.solve(input);
  while (answer.error === undefined && answer.ask !== undefined) {
    const { ask } = answer;
    const asked = measureLeaves(leaves.filter(([path]) => ask[path] !== undefined), ask);
    for (const [path, width] of Object.entries(ask)) input.heights[path] = [width, asked[path][1]];
    answer = solver.solve(input);
  }
  if (answer.error !== undefined) return { input, answer };
  root.style.position = "relative";
  // default: a region that draws no node has no height.
  if (content) root.style.height = `${Math.max(0, ...nodes.map((node) => (answer.rects[node.path] === undefined ? 0 : answer.rects[node.path].y + answer.rects[node.path].h)))}px`;
  for (const [path, el] of placed) {
    const rect = answer.rects[path];
    if (rect === undefined) continue;
    const holder = holderOf(el, root, holders);
    // default: the root, path "", has no rect of the engine and stands at the origin of its own box.
    const at = answer.rects[holder.path] ?? { x: 0, y: 0 };
    const [left, top] = borderOf(holder.el);
    const width = `${rect.w}px`;
    const height = `${rect.h}px`;
    el.style.position = "absolute";
    el.style.left = `${rect.x - at.x - left}px`;
    el.style.top = `${rect.y - at.y - top}px`;
    el.style.width = width;
    if (el.dataset.layoutKind !== SPACE) el.style.height = height;
    written.set(el, { width, height });
  }
  // A scroll holds the content of the engine: absolute boxes add no padding at the end of a scroll, so a space of the content height
  // stands at its top.
  for (const [path, el] of placed) {
    const rect = answer.rects[path];
    if (rect === undefined || rect.content === 0) continue;
    let space = [...el.children].find((child) => child.dataset.content === "true");
    if (space === undefined) {
      space = genericListSpaceElement(el.ownerDocument);
      space.dataset.content = "true";
      el.prepend(space);
    }
    genericListSpacePlace(space, { height: rect.content - borderOf(el)[1] });
    space.style.position = "absolute";
  }
  return { input, answer };
}

/**
 * The box [x, y, w, h] of each placed element of root by its path as the browser laid it out, relative to root at no scroll, which the
 * status core.ui.layout gives beside the answer of the engine.
 */
export function specDrawnBoxes(root, placed) {
  const seat = root.getBoundingClientRect();
  return Object.fromEntries([...placed].map(([path, el]) => {
    const rect = el.getBoundingClientRect();
    let y = rect.y - seat.y;
    for (let at = el.parentElement; at !== null && at !== root; at = at.parentElement) y += at.scrollTop;
    return [path, [rect.x - seat.x, y, rect.width, rect.height]];
  }));
}

/**
 * Records el as the box of the drawn node or part at path of kind, the first box of a path: a list records its parts before the
 * dispatcher records the element that its drawer returns.
 */
export function specBox(boxes, path, kind, el) {
  if (boxes === undefined || boxes.has(path)) return;
  el.dataset.layoutKind = kind;
  boxes.set(path, el);
}

/** The nearest placed ancestor of el, the box that holds it, by the path of each placed box, or the root of the surface at "". */
function holderOf(el, root, paths) {
  for (let at = el.parentElement; at !== null && at !== root; at = at.parentElement) {
    if (paths.has(at)) return { el: at, path: paths.get(at) };
  }
  return { el: root, path: "" };
}
