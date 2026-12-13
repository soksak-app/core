// The frame of the native modal view of a menu (docs/spec/native-modals.md). A view cuts its document at its bounds, so the view of a
// card with a shadow is larger than the card by the reach of the shadow.

/** How far a computed box-shadow reaches over each side of its box, in CSS pixels. An inset shadow reaches over none. */
export function shadowReach(boxShadow) {
  const reach = { left: 0, top: 0, right: 0, bottom: 0 };
  if (boxShadow === "" || boxShadow === "none") return reach;
  // A comma inside the parentheses of a color separates no shadows.
  for (const shadow of boxShadow.split(/,(?![^(]*\))/)) {
    if (/\binset\b/.test(shadow)) continue;
    const [x, y, blur, spread] = shadow.match(/-?[\d.]+(?=px)/g).map(Number);
    const size = blur + spread;
    reach.left = Math.max(reach.left, Math.ceil(size - x));
    reach.right = Math.max(reach.right, Math.ceil(size + x));
    reach.top = Math.max(reach.top, Math.ceil(size - y));
    reach.bottom = Math.max(reach.bottom, Math.ceil(size + y));
  }
  return reach;
}

/**
 * The frame rect of the view of a menu whose card stands at `at` in the page, and the place card of the card in that view. The view
 * ends at the edges of the window, and the card stands at whole points in the view, so the fit of the view to pixels moves both alike.
 */
export function menuFrame(at, boxShadow, { width, height }) {
  const reach = shadowReach(boxShadow);
  const before = (room, side) => Math.max(0, Math.min(side, Math.floor(room)));
  const left = before(at.x, reach.left), top = before(at.y, reach.top);
  const right = before(width - at.x - at.w, reach.right), bottom = before(height - at.y - at.h, reach.bottom);
  return { rect: { x: at.x - left, y: at.y - top, w: left + at.w + right, h: top + at.h + bottom }, card: { x: left, y: top, w: at.w, h: at.h } };
}
