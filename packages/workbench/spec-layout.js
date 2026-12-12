// The solver of the places of the nodes of a spec surface (docs/spec/spec-layout.md, F2183): a pure function of the layout tree, the
// size of the seat and the measures of its leaves, which gives the rectangle of each node relative to the seat. mygo (spec_layout.go) and
// gpuikit (spec_layout.rs) run the same steps; the shared cases are docs/spec/cases/spec-layout-solver.json.

/** The size of a node on one axis: {px: n}, "content" or {fill: weight}. */
const isFill = (size) => size !== null && typeof size === "object" && typeof size.fill === "number";
const isPx = (size) => size !== null && typeof size === "object" && typeof size.px === "number";

/** The main and cross field names of an axis. */
const AXES = Object.freeze({
  row: { main: "width", cross: "height", mainAt: 0, crossAt: 1 },
  column: { main: "height", cross: "width", mainAt: 1, crossAt: 0 },
});

/** The padding [top, right, bottom, left] of a node, and its sums on the two axes. */
function paddingOf(node) {
  const [top, right, bottom, left] = node.padding ?? [0, 0, 0, 0];
  return { top, right, bottom, left, x: left + right, y: top + bottom };
}

/** The least size of a node on axis (0 width, 1 height). */
const minOf = (node, at) => (node.min ?? [0, 0])[at];

/**
 * The content size {w, h} of node at most width wide (step 4): a leaf is its measure; a holder is the sum of the content of its flow
 * children along its axis and the largest across it, with its gaps and its padding.
 */
export function contentSize(node, width, measure) {
  const children = node.children ?? [];
  const pad = paddingOf(node);
  if (children.length === 0) {
    const leaf = node.leaf === true ? measure(node, Math.max(0, width - pad.x)) : { w: 0, h: 0 };
    return { w: leaf.w + pad.x, h: leaf.h + pad.y };
  }
  const axis = AXES[node.axis];
  const flow = children.filter((child) => child.anchor === undefined);
  const inner = Math.max(0, width - pad.x);
  let along = 0;
  let across = 0;
  for (const child of flow) {
    const size = sizeOn(child, inner, measure);
    along += axis.main === "width" ? size.w : size.h;
    across = Math.max(across, axis.main === "width" ? size.h : size.w);
  }
  along += (node.gap ?? 0) * Math.max(0, flow.length - 1);
  return axis.main === "width" ? { w: along + pad.x, h: across + pad.y } : { w: across + pad.x, h: along + pad.y };
}

/** The size {w, h} of child that it takes of itself in a room of width room: its px, else its content (a fill counts as its content). */
function sizeOn(child, room, measure) {
  const width = isPx(child.width) ? child.width.px : room;
  const content = contentSize(child, width, measure);
  return {
    w: Math.max(minOf(child, 0), isPx(child.width) ? child.width.px : content.w),
    h: Math.max(minOf(child, 1), isPx(child.height) ? child.height.px : content.h),
  };
}

/**
 * The rectangle of each node of tree in a seat of {w, h}, by the steps of docs/spec/spec-layout.md#the-solver, keyed by the id of each
 * node. measure(node, width) gives the content size {w, h} of a leaf at most width wide. A holder of scroll y also gets its content height
 * as content in its rectangle.
 */
export function solve(tree, seat, measure) {
  const rects = {};
  place(tree, { x: 0, y: 0, w: seat.w, h: seat.h }, measure, rects);
  return rects;
}

function place(node, rect, measure, rects) {
  rects[node.id] = { ...rect };
  const children = node.children ?? [];
  if (children.length === 0) return;
  const axis = AXES[node.axis];
  const pad = paddingOf(node);
  // Step 1: the room of the holder.
  const room = { x: rect.x + pad.left, y: rect.y + pad.top, w: Math.max(0, rect.w - pad.x), h: Math.max(0, rect.h - pad.y) };
  const main = axis.main === "width" ? room.w : room.h;
  const crossRoom = axis.main === "width" ? room.h : room.w;
  const scrolls = node.scroll === "y";
  // Step 2: the flow children.
  const flow = children.filter((child) => child.anchor === undefined);
  const gap = node.gap ?? 0;
  // Step 3: the cross size of each flow child.
  const crossOf = (child) => {
    const size = child[axis.cross];
    if (isPx(size)) return Math.min(crossRoom, Math.max(minOf(child, axis.crossAt), size.px));
    if (isFill(size) || node.cross === "stretch") return crossRoom;
    const content = contentSize(child, axis.main === "width" ? (isPx(child.width) ? child.width.px : main) : crossRoom, measure);
    return Math.min(crossRoom, Math.max(minOf(child, axis.crossAt), axis.cross === "width" ? content.w : content.h));
  };
  const crosses = flow.map(crossOf);
  // Step 5: the main size of each fixed and content child; a fill of a scroll takes its content.
  const mains = flow.map((child, i) => {
    const size = child[axis.main];
    if (isPx(size)) return Math.max(minOf(child, axis.mainAt), size.px);
    if (isFill(size) && !scrolls) return null;
    const width = axis.main === "width" ? main : crosses[i];
    const content = contentSize(child, width, measure);
    return Math.max(minOf(child, axis.mainAt), axis.main === "width" ? content.w : content.h);
  });
  const used = mains.reduce((sum, each) => sum + (each ?? 0), 0) + gap * Math.max(0, flow.length - 1);
  // Step 6: the fill children share the free room by weight from 0.
  const free = scrolls ? 0 : Math.max(0, main - used);
  const weights = flow.reduce((sum, child, i) => sum + (mains[i] === null ? child[axis.main].fill : 0), 0);
  flow.forEach((child, i) => {
    if (mains[i] === null) mains[i] = Math.max(minOf(child, axis.mainAt), weights > 0 ? (free * child[axis.main].fill) / weights : 0);
  });
  // Steps 7 and 8: along the main axis from the start of the room, across by the cross alignment of the holder.
  let at = 0;
  let content = 0;
  flow.forEach((child, i) => {
    const fills = isFill(child[axis.cross]) || node.cross === "stretch";
    const offset = fills ? 0 : node.cross === "center" ? (crossRoom - crosses[i]) / 2 : node.cross === "end" ? crossRoom - crosses[i] : 0;
    const childRect = axis.main === "width"
      ? { x: room.x + at, y: room.y + offset, w: mains[i], h: crosses[i] }
      : { x: room.x + offset, y: room.y + at, w: crosses[i], h: mains[i] };
    place(child, childRect, measure, rects);
    at += mains[i] + gap;
    content = at - gap;
  });
  // Step 9: the children of an anchor stand at their offset from their edge inside the padding of the holder.
  for (const child of children.filter((each) => each.anchor !== undefined)) {
    const size = sizeOn(child, room.w, measure);
    const w = isFill(child.width) ? room.w : size.w;
    const h = isFill(child.height) ? room.h : size.h;
    const { edge, offset } = child.anchor;
    const x = edge === "left" ? room.x + offset : edge === "right" ? room.x + room.w - offset - w
      : node.cross === "center" ? room.x + (room.w - w) / 2 : node.cross === "end" ? room.x + room.w - w : room.x;
    const y = edge === "top" ? room.y + offset : edge === "bottom" ? room.y + room.h - offset - h
      : node.cross === "center" ? room.y + (room.h - h) / 2 : node.cross === "end" ? room.y + room.h - h : room.y;
    place(child, { x, y, w, h }, measure, rects);
  }
  // Step 10: a scroll keeps its rectangle and records its content height.
  if (scrolls) rects[node.id].content = content + pad.y;
}
