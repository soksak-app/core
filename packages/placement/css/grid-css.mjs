// The card grid as plain CSS: a slicing tree of cuts, boxes and cards (packages/soksak/docs/layout.md#the-model) written as a tree of flex
// styles, whose rects are those that R5 of that document gives while every cut has room for its costs (notes/card-grid.md). Every number is known from the tree alone, without the plane:
//   - a cut is a row or a column of the gap u, and a box the padding of its head and its frames;
//   - a kid of a fraction grows by its share from the frames inside it, at least the costs inside it, and beside a px size at least its
//     part of one least card;
//   - a px size is a basis that shrinks in its proportion, and grows in it in a cut where no kid takes a fraction; a fixed card shrinks last.

/** A shrink factor against that of a fixed card, so the px sizes that share are gone before a fixed card shrinks. */
const FIRST = 1e6;
/** CSS gives out only the part of the room that factors of a sum below 1 name, so each share stands well above 1. */
const WEIGHT = 100;

const along = (axis, x, y) => (axis === "x" ? x : y);

/** The px that the frames and the heads of the boxes of node take on axis. */
function frames(node, axis, u, heads) {
  return node.box === undefined ? 0 : frames(node.inner, axis, u, heads) + along(axis, 2 * u, u + heads[node.box]);
}

/** The px size that node keeps on axis: px, the sizes of its cards, and cost, its gaps, frames and heads; null for a node of a fraction. */
export function kept(node, axis, u, heads) {
  if (node.card !== undefined) {
    const px = along(axis, node.width, node.height);
    return px === undefined ? null : { px, cost: 0 };
  }
  if (node.box !== undefined) {
    const inner = kept(node.inner, axis, u, heads);
    return inner === null ? null : { px: inner.px, cost: inner.cost + along(axis, 2 * u, u + heads[node.box]) };
  }
  const kids = node.kids.map((kid) => kept(kid.node, axis, u, heads));
  if (node.cut === axis) {
    return kids.includes(null) ? null : kids.reduce((sum, kid) => ({ px: sum.px + kid.px, cost: sum.cost + kid.cost }), { px: 0, cost: (kids.length - 1) * u });
  }
  return kids.reduce((most, kid) => (kid !== null && (most === null || kid.px + kid.cost > most.px + most.cost) ? kid : most), null);
}

/** The px that node takes on axis at no size of its cards. */
function costs(node, axis, u, heads) {
  const held = kept(node, axis, u, heads);
  if (held !== null) return held.px + held.cost;
  if (node.card !== undefined) return 0;
  if (node.box !== undefined) return costs(node.inner, axis, u, heads) + along(axis, 2 * u, u + heads[node.box]);
  const kids = node.kids.map((kid) => costs(kid.node, axis, u, heads));
  return node.cut === axis ? kids.reduce((sum, cost) => sum + cost, (kids.length - 1) * u) : Math.max(...kids);
}

/**
 * The px of each kid of a fraction when together they have room px: the frames inside each and its share of the rest, at least the costs
 * inside it, as CSS gives a flexible length. A larger room gives no kid less.
 */
function shared(kids, room) {
  const sizes = new Map();
  for (;;) {
    const open = kids.filter((kid) => !sizes.has(kid));
    const left = room - [...sizes.values()].reduce((sum, size) => sum + size, 0) - open.reduce((sum, kid) => sum + kid.frames, 0);
    const shares = open.reduce((sum, kid) => sum + kid.share, 0);
    const of = (kid) => kid.frames + Math.max(0, left) * kid.share / shares;
    const short = open.filter((kid) => of(kid) < kid.costs);
    if (short.length === 0) return kids.map((kid) => sizes.get(kid) ?? of(kid));
    for (const kid of short) sizes.set(kid, kid.costs);
  }
}

/**
 * The style of each kid of a cut along its axis. Beside a px size the kids that share hold one least card together (R5): each has at
 * least what it gets of that room, so the px sizes shrink only until the room is left, and a fixed card only after them.
 */
function kidStyles(node, u, heads, least) {
  const axis = node.cut;
  const floor = along(axis, least.width, least.height);
  const size = along(axis, "width", "height");
  const kids = node.kids.map((kid) => ({ share: kid.share, held: kept(kid.node, axis, u, heads), fixed: kid.node.card !== undefined && kid.node.fixed === true,
    frames: frames(kid.node, axis, u, heads), costs: costs(kid.node, axis, u, heads), pad: kid.node.box === undefined ? 0 : along(axis, 2 * u, u + heads[kid.node.box]) }));
  const open = kids.filter((kid) => kid.held === null);
  const px = kids.filter((kid) => kid.held !== null && !kid.fixed);
  const fixed = kids.filter((kid) => kid.held !== null && kid.fixed);
  const asked = px.reduce((sum, kid) => sum + kid.held.px, 0);
  const leastOf = new Map();
  if (open.length > 0) {
    const room = px.length + fixed.length === 0 ? 0 : Math.max(floor, open.reduce((sum, kid) => sum + kid.costs, 0));
    const sizes = room === 0 ? open.map((kid) => kid.costs) : shared(open, room);
    open.forEach((kid, index) => leastOf.set(kid, sizes[index]));
  }
  for (const kid of px) leastOf.set(kid, kid.held.cost + (open.length === 0 && fixed.length > 0 && asked > 0 ? floor * kid.held.px / asked : 0));
  return kids.map((kid) => {
    if (kid.held === null) return { "flex-grow": WEIGHT * kid.share, "flex-shrink": 0, "flex-basis": kid.frames, [`min-${size}`]: leastOf.get(kid) };
    const basis = kid.held.px + kid.held.cost;
    const grows = open.length === 0 && (!kid.fixed || px.length === 0);
    // CSS weighs a shrink factor by the basis inside the padding of the item, and only the px of the cards are to shrink.
    const shrink = basis > kid.pad ? kid.held.px / (basis - kid.pad) : 0;
    return { "flex-grow": grows ? kid.held.px : 0, "flex-shrink": (kid.fixed ? 1 : FIRST) * shrink, "flex-basis": basis, [`min-${size}`]: leastOf.get(kid) ?? kid.held.cost };
  });
}

/** The tree of styles of node (packages/layout/css/README.md) with the gap u, the px of each head and the least card. */
export function gridStyles(node, { u, heads, least }) {
  const build = (each, style) => {
    if (each.card !== undefined) return { id: each.card, style: { "box-sizing": "border-box", ...style } };
    if (each.box !== undefined) {
      return { id: each.box, style: { "box-sizing": "border-box", display: "flex", "flex-direction": "column", "align-items": "stretch", "padding-top": heads[each.box], "padding-right": u, "padding-bottom": u, "padding-left": u, ...style },
        children: [build(each.inner, { "flex-grow": 1, "flex-shrink": 1, "flex-basis": 0, "min-height": 0 })] };
    }
    const styles = kidStyles(each, u, heads, least);
    return { id: each.id, style: { "box-sizing": "border-box", display: "flex", "flex-direction": along(each.cut, "row", "column"), "align-items": "stretch", gap: u, ...style },
      children: each.kids.map((kid, index) => build(kid.node, styles[index])) };
  };
  return build(node, { width: "100%", height: "100%" });
}
