// Manages the content override and the size of the fixed window sidebars of the four sides (docs/spec/external-sidebars.md).
import { WINDOW_SIDES } from "@soksak/plugin-api";

export { WINDOW_SIDES };

export function windowSidebar(id) {
  return WINDOW_SIDES.includes(id) ? { side: id, plugin: null } : null;
}

/** The axis of the sidebar of a side: x for left and right, y for top and bottom. */
export function windowAxis(side) {
  if (!windowSidebar(side)) throw new Error(`unknown window sidebar ${side}`);
  return side === "left" || side === "right" ? "x" : "y";
}

/** The names of the sides in the status line, the fold control and the chrome switch of a window sidebar. */
export const SIDE_NAMES = Object.freeze({ left: "왼쪽", right: "오른쪽", top: "위", bottom: "아래" });

/** The hide button of the head of each side: the design × of the card-close icon, on every side. */
export const FOLD_ICONS = Object.freeze({ left: "card-close", right: "card-close", top: "card-close", bottom: "card-close" });

/**
 * The switches of the window sidebars in the window chrome, one per side in the fixed order left, right, top, bottom: the side, the icon,
 * the tooltip and the exposure element of each (docs/spec/external-sidebars.md#window-tools).
 */
export function chromeSwitches() {
  return [
    { side: "left", icon: "panel-left", title: "왼쪽 사이드바 보이기", expose: "core.chrome.left" },
    { side: "right", icon: "panel-right", title: "오른쪽 사이드바 보이기", expose: "core.chrome.right" },
    { side: "top", icon: "panel-top", title: "위 사이드바 보이기", expose: "core.chrome.top" },
    { side: "bottom", icon: "panel-bottom", title: "아래 사이드바 보이기", expose: "core.chrome.bottom" },
  ];
}

/**
 * Whether element takes the typed keys as text, so that the side keys leave them to it: an input, a textarea or an editable element
 * (docs/spec/exposure.md#keyboard-shortcuts). The rows of the side keys hold only while no text input has focus.
 */
export function textInputFocused(element) {
  return element?.matches?.("input, textarea, [contenteditable]") === true; // default: without a focused element no text input has focus, as docs/spec/exposure.md states: "no text input has focus".
}

/** The orientation of the sections of the sidebar of a side: vertical at left and right, horizontal at top and bottom. */
export function windowOrientation(side) {
  return windowAxis(side) === "x" ? "vertical" : "horizontal";
}

/** The member of the saved size of the sidebar of a side: width for left and right, height for top and bottom. */
export function sizeKey(side) {
  return windowAxis(side) === "x" ? "width" : "height";
}

export function windowSidebarCards(units, links, focused = null) {
  // When the focus is on a tab of a plugin that is not loaded, the link of that plugin chooses no content and the general choice is shown
  // (docs/spec/plugins.md).
  const focusedPlugin = focused !== null && units.some(unit => unit.id === focused) ? focused : null;
  const out = [];
  for (const side of WINDOW_SIDES) {
    const choices = links.filter(link => link.place === side || link.place === `window-${side}`);
    if (!choices.length) continue;
    const override = focusedPlugin === null ? undefined : choices.find(link => link.place === `window-${side}` && link.plugin === focusedPlugin);
    const general = choices.find(link => link.place === side && link.plugin === null);
    // default: without an override of the focused plugin, the general choice is used (docs/spec/external-sidebars.md).
    const chosen = override ?? general;
    // default: without a choice, that fixed sidebar has no content set.
    out.push({ id: side, side, plugin: override ? focusedPlugin : null, set: chosen?.set ?? null });
  }
  return out;
}

export function restoreWindowSidebars(saved) {
  if (!saved || typeof saved !== "object" || Array.isArray(saved)) throw new Error("invalid window sidebar records");
  const out = {};
  for (const [id, record] of Object.entries(saved)) {
    if (!windowSidebar(id)) throw new Error(`unknown window sidebar ${id}`);
    const key = sizeKey(id);
    const other = key === "width" ? "height" : "width";
    const keys = record && typeof record === "object" && !Array.isArray(record) ? Object.keys(record) : null;
    // The record of the other axis is an earlier or a wrong form; it is refused, not converted (docs/spec/external-sidebars.md).
    if (keys?.length === 1 && keys[0] === other) throw new Error(`window sidebar ${id} saves ${key}, not ${other}`);
    if (!keys || keys.some(item => item !== key) || !Number.isFinite(record[key]) || record[key] <= 0) throw new Error(`invalid window sidebar ${id}`);
    out[id] = { [key]: record[key] };
  }
  return out;
}

export function reconcileWindowSidebars(records, descriptors, initialWidth) {
  if (!Number.isFinite(initialWidth) || initialWidth <= 0) throw new Error("invalid initial window sidebar width");
  for (const descriptor of descriptors) {
    if (!windowSidebar(descriptor.id)) throw new Error(`unknown window sidebar ${descriptor.id}`);
    // default: a fixed sidebar without a size record starts with the initial size on its axis.
    records[descriptor.id] ??= { [sizeKey(descriptor.id)]: initialWidth };
  }
}

/**
 * Returns the link that chooses the set that the fixed sidebar place shows. It is the window-* link if the override of the focused plugin applies,
 * otherwise the general link, and null if there is no set. An unknown place is an exception.
 */
export function standingLink(place, descriptors) {
  const descriptor = descriptors.find(item => item.id === place);
  if (!descriptor) throw new Error(`unknown window sidebar ${place}`);
  if (descriptor.set === null) return null;
  return descriptor.plugin === null ? { place: descriptor.side, plugin: null } : { place: `window-${descriptor.side}`, plugin: descriptor.plugin };
}

/** The fixed sidebars to bind with the focused card by the rail. Only sidebars to which a plugin override applied and that are in the plane are bound. */
export function railSidebars(descriptors, present) {
  return descriptors.filter(item => item.plugin !== null && present(item.id)).map(item => item.id);
}

/** Copies the size drawn on its axis of the fixed sidebar cards of the plane into the records records: the width of a left or right card, the height of a top or bottom card. */
export function keepWindowSidebarWidths(cards, records) {
  for (const card of cards.filter(card => windowSidebar(card.id))) {
    const key = sizeKey(card.id);
    if (card[key] !== undefined) records[card.id] = { [key]: card[key] };
  }
}

/** The plane state of the last dock of each grid and the arrangement it could not place: a refused dock writes it, and a settle on the same plane state does not attempt the refused arrangement again. */
const dockedPlanes = new WeakMap();

/** One string that changes when the plane changes: the count of the cards, the lines of both axes with their places, and the size of the plane. */
function planeToken(grid) {
  return `${grid.cards.length}|${grid.lines("x")}|${grid.lines("y")}|${grid.width}x${grid.height}`;
}

/** The px below which a drawn size counts as smaller than the size it was given: the shares of the layout are floating point. */
const DRAWN_SIZE_TOLERANCE = 1e-6;

/**
 * Inserts the card init at the boundary line on axis and keeps it only when the plane draws it at its size on axis
 * (docs/spec/external-sidebars.md#fixed-placement-and-persistence). insertAt of the layout keeps every other card at the layout's
 * minimum by drawing the inserted card smaller than its size, so an insertion that it accepts does not by itself hold the size; one
 * that draws the card smaller is undone by putting the state before it back. Returns whether the card stands at its size.
 */
function insertsAt(grid, axis, line, init) {
  const before = grid.toJSON();
  const id = grid.insertAt(axis, line, init);
  if (id === null) return false;
  const drawn = grid.rect(id);
  if ((axis === "x" ? drawn.w : drawn.h) >= init.size - DRAWN_SIZE_TOLERANCE) return true;
  grid.replace(before);
  return false;
}

/**
 * The largest whole px size below wanted and from minimum up that an insertion at the boundary holds with every card above the
 * layout's minimum (docs/spec/external-sidebars.md#fixed-placement-and-persistence), found in steps of 1 px by asking the insertion
 * itself: a refused insertion restores the plane, and an accepted one is undone by putting the recorded state back. A larger size
 * leaves less room, so the search halves the range of whole sizes. Returns 0 when no size from minimum holds.
 */
function fittingSize(grid, axis, line, minimum, wanted) {
  const restore = grid.toJSON();
  const holds = (size) => {
    if (!insertsAt(grid, axis, line, { size })) return false;
    grid.replace(restore);
    return true;
  };
  let low = Math.ceil(minimum), high = Math.ceil(wanted) - 1;
  if (low > high || !holds(low)) return 0;
  while (low < high) {
    const mid = Math.floor((low + high + 1) / 2);
    if (holds(mid)) low = mid;
    else high = mid - 1;
  }
  return low;
}

/** The sides that hold a window sidebar, in the order: a side that has a choice (sides) and whose switch is on. */
export function arrangedSides(order, sides, shown) {
  return order.filter(side => sides.includes(side) && shown(side));
}

/**
 * The place that the order gives the sidebar of each arranged side, in grid lines: the line of its side on its axis, and its range on the
 * other axis from the border or the inner line of the sidebar of an earlier side of that axis to the opposite border or the inner line of
 * such a sidebar (docs/spec/external-sidebars.md#fixed-placement-and-persistence). A side whose earlier cross sidebar is not on the
 * plane takes the border. Returns a map from side to {axis, side, line, from, to}.
 */
export function arrangedPlaces(grid, arranged) {
  const last = { x: grid.lines("x").length - 1, y: grid.lines("y").length - 1 };
  const places = new Map();
  arranged.forEach((side, index) => {
    const axis = windowAxis(side);
    const cross = axis === "x" ? "y" : "x";
    const earlier = arranged.slice(0, index);
    const low = cross === "y" ? "top" : "left";
    const high = cross === "y" ? "bottom" : "right";
    const lowCard = earlier.includes(low) ? grid.card(low) : undefined;
    const highCard = earlier.includes(high) ? grid.card(high) : undefined;
    const end = cross === "y" ? ["r0", "r1"] : ["c0", "c1"];
    places.set(side, {
      axis,
      line: side === "left" || side === "top" ? 0 : last[axis],
      from: lowCard ? lowCard[end[1]] : 0,
      to: highCard ? highCard[end[0]] : last[cross],
    });
  });
  return places;
}

/** Whether the window sidebars of grid stand where the order places the arranged sides, and no other window sidebar is on the plane. */
export function windowSidebarsArranged(grid, arranged) {
  const present = grid.cards.filter(card => windowSidebar(card.id)).map(card => card.id);
  if (present.length !== arranged.length || arranged.some(side => !present.includes(side))) return false;
  const places = arrangedPlaces(grid, arranged);
  return arranged.every(side => {
    const card = grid.card(side);
    const place = places.get(side);
    const [own0, own1, cross0, cross1] = place.axis === "x" ? ["c0", "c1", "r0", "r1"] : ["r0", "r1", "c0", "c1"];
    const atSide = side === "left" || side === "top" ? card[own0] === place.line : card[own1] === place.line;
    return card.fixed && atSide && card[cross0] === place.from && card[cross1] === place.to;
  });
}

/** Closes each window sidebar of the plane that leaves(card) selects; a sidebar that cannot leave yet waits until another selected
 * window sidebar has left. Returns whether a sidebar left. */
function removeWindowSidebars(grid, leaves) {
  const leaving = () => grid.cards.filter(card => windowSidebar(card.id) && leaves(card));
  let removed = false;
  for (let left = leaving(); left.length; left = leaving()) {
    const closed = left.find(card => {
      grid.setFixed(card.id, false);
      if (grid.close(card.id)) return true;
      grid.setFixed(card.id, true);
      return false;
    });
    if (!closed) throw new Error(`cannot remove window sidebars ${left.map(card => card.id).join(", ")}`);
    removed = true;
  }
  return removed;
}

/**
 * Arranges the window sidebars in the order (docs/spec/external-sidebars.md#fixed-placement-and-persistence). order lists the four sides,
 * sides are the sides that have a choice, and shown(side) is the switch of a side. When the window sidebars of the plane already stand
 * where the order places them, nothing moves, so a change of focus or of the override does not move a sidebar. Otherwise every window
 * sidebar is closed, its node leaving the tree, and the arranged sides are inserted in the reverse of the order at the
 * border line of their side with their saved size, or initialWidth without one, and set fixed, so the first side reaches across the
 * plane; the plane may not hold a saved size with every card above the layout's minimum, so a sidebar stands at the largest whole px
 * size that an insertion holds from minWidth up, and its record follows that size; a side whose sidebar no such size holds is skipped
 * and keeps no new record, the refusal names the skipped sides in the order, and a dock that the same plane state already refused is
 * not attempted again. A sidebar whose only filler is a fixed card while its slots hold another card cannot leave yet (R7 of
 * packages/soksak/docs/layout.md); it leaves after the others.
 * Returns whether the plane changed.
 */
export function arrangeWindowSidebars(grid, order, sides, records, initialWidth, minWidth, shown) {
  if (!Number.isFinite(initialWidth) || initialWidth <= 0) throw new Error("invalid initial window sidebar width");
  if (!Number.isFinite(minWidth) || minWidth <= 0) throw new Error("invalid minimum window sidebar width");
  const arranged = arrangedSides(order, sides, shown);
  reconcileWindowSidebars(records, grid.cards.filter(card => windowSidebar(card.id)).map(card => ({ id: card.id })), initialWidth);
  // A plane without a size, such as one adopted while the settings tab or the project home is in front, holds no insertion and no
  // width to keep: the sidebars of sides that the arrangement leaves out leave it, and the arranged sides wait for the next
  // arrangement after the plane has a size.
  if (!(grid.width > 0 && grid.height > 0)) return removeWindowSidebars(grid, card => !arranged.includes(card.id));
  const token = planeToken(grid);
  const seen = dockedPlanes.get(grid);
  keepWindowSidebarWidths(grid.cards, records);
  // A dock that this plane state already refused is not attempted again, so a plane that holds no size for a sidebar keeps answering.
  if (windowSidebarsArranged(grid, arranged) || (seen?.token === token && JSON.stringify(seen.refused) === JSON.stringify(arranged))) return false;
  removeWindowSidebars(grid, () => true);
  const unplaceable = [];
  for (const side of [...arranged].reverse()) {
    const axis = windowAxis(side);
    const line = side === "left" || side === "top" ? 0 : grid.lines(axis).length - 1;
    if (!grid.canInsertAt(axis, line)) throw new Error(`cannot place window sidebar ${side}`);
    // default: a sidebar without a saved size starts with the initial size on its axis.
    const saved = records[side]?.[sizeKey(side)] ?? initialWidth;
    let size = saved;
    if (!insertsAt(grid, axis, line, { id: side, data: null, size })) {
      size = fittingSize(grid, axis, line, minWidth, saved);
      if (size <= 0 || !insertsAt(grid, axis, line, { id: side, data: null, size })) {
        // The plane holds no size for this sidebar, so the others still stand and the refusal names it.
        unplaceable.unshift(side);
        continue;
      }
    }
    grid.setFixed(side, true);
    records[side] = { [sizeKey(side)]: size };
  }
  dockedPlanes.set(grid, { token: planeToken(grid), refused: unplaceable.length ? arranged : undefined });
  if (unplaceable.length) throw new Error(`the plane holds no window sidebar of ${unplaceable.join(", ")} at ${minWidth} px or more`);
  return true;
}
