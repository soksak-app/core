// The regions over the window (notes/regions-overlays.md, F2190): their styles are the field layout of the component specs.
import { specStyles } from "../spec-styles.mjs";

/** The regions whose components stand in STYLES. */
export const REGIONS = ["toasts", "notice-center", "picker", "dialogs", "layers", "debug"];

/** The styles of each component: (props, holder) => the CSS properties that differ from those of every node. */
export const STYLES = specStyles(REGIONS);

/** The parts that a component draws before its children and that stand in no tree: the grip of the chip of a layer. */
export const PARTS = { layerChip: { style: { "flex-shrink": 0 }, size: [11.5, 11] } };

/** The place of a menu (docs/spec/example-model.md#place-of-a-menu). */
function place(anchor, size, seat, align, gap, inside) {
  const w = Math.min(size.w, seat.w - 2 * inside);
  const below = seat.h - inside - (anchor.y + anchor.h + gap), above = anchor.y - gap - inside;
  const up = size.h > below && above > below;
  const h = Math.min(size.h, Math.max(0, up ? above : below));
  const x = align === "end" ? anchor.x + anchor.w - w : anchor.x;
  return { left: Math.min(Math.max(x, inside), seat.w - inside - w), top: up ? anchor.y - gap - h : anchor.y + anchor.h + gap, width: w, height: h };
}

/**
 * The props that the root of a region takes for its second layout, from the size of the first one in a seat without an end, or null for a
 * region that is laid out once.
 */
export function placed(region, state, size, seat) {
  if (region === "picker") return { placed: true, ...place(state.anchor, { w: size.w, h: state.grouped ? Math.min(size.h, seat.h - 24) : size.h }, seat, state.align, 6, 2) };
  if (region === "notice-center" && state.style === "popover") return { placed: true, ...place(state.anchor, size, seat, "end", 6, 12) };
  return null;
}
