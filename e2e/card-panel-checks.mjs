// Verdicts of the card panel window check. test/card-panel-checks.test.mjs checks that the verdicts reject invalid input.
import assert from "node:assert/strict";

/**
 * The metrics of a card in points that place the native surface of its active tab, read from the window: the border of the default
 * border width, the head and the foot of the first content card as drawn (core.card.header, core.card.status), the divider of a folded
 * side, and the least size of a content card that core.grid reports (docs/spec/groups.md#minimum-size).
 */
export async function cardMetrics(s) {
  const head = (await s.rect("core.card.header", 0)).height;
  const foot = (await s.rect("core.card.status", 0)).height;
  const { minimum } = await s.get("core.grid");
  return { border: 1, head, foot, divider: 6, minimum };
}

/**
 * Makes the card `id` as high as a card whose content room for top and bottom sides is `room` points: it splits the card toward the
 * bottom with a tab of `plugin` and moves the boundary between both cards (docs/spec/groups.md#splitting). The room is the card height
 * minus the borders, the head, the foot and the least content height, which cardMetrics reads from the window. Returns core.grid.
 */
export async function cardWithRoom(s, id, plugin, room) {
  await s.run("core.card.split", { card: id, side: "bottom", plugin });
  const { border, head, foot, minimum } = await cardMetrics(s);
  const height = room + 2 * border + head + foot + minimum.height;
  const grid = await s.get("core.grid");
  const card = grid.cards.find((item) => item.id === id);
  // A card is shorter than the room between its lines by its share of the gap, which the grid reports as the difference now.
  const share = grid.lines.y[card.r1] - grid.lines.y[card.r0] - card.h;
  await s.run("core.boundary.move", { axis: "y", line: card.r1, position: grid.lines.y[card.r0] + height + share });
  return s.until("core.grid", (value) => Math.abs(value.cards.find((item) => item.id === id).h - height) <= 1,
    `card ${id} did not become ${height} points high`);
}

/** Fails when a panel remains after all panels are turned off. A remaining default panel fails as well. */
export function requireCleared(sidebars) {
  const left = Object.keys(sidebars);
  assert.deepEqual(left, [], `panels remained after clearing: ${left.join(", ")}`);
}

/**
 * The pair of tabs for the tab switch check. It looks in card or in another card for a tab of a plugin other than the active tab of card. When it finds one in another card,
 * from holds the id of that card. It fails when no tab of another plugin exists, because the check cannot run.
 */
export function tabSwitchPair(card, cards) {
  const original = card.tabs.find((tab) => tab.tab === card.active);
  const own = card.tabs.find((tab) => tab.plugin !== original.plugin);
  if (own) return { original, other: own, from: card.id };
  const source = cards.find((item) => item.id !== card.id && item.tabs.some((tab) => tab.plugin !== original.plugin));
  assert.ok(source, `no tab of a plugin other than ${original.plugin} exists for the tab switch`);
  return { original, other: source.tabs.find((tab) => tab.plugin !== original.plugin), from: source.id };
}

/**
 * The DOM width of a top or bottom panel must equal the content column width of the card (the inner width of the card minus the width that the left and right sidebars occupy)
 * (docs/spec/example-model.md). A collapsed face occupies the divider width.
 */
export function requireContentWidth(rect, card, border, divider, side) {
  // default: a face that does not exist occupies no width.
  const extent = (state) => (state ? (state.collapsed ? divider : state.shownSize) : 0);
  const column = card.w - 2 * border - extent(card.sidebars?.left) - extent(card.sidebars?.right);
  assert.ok(Math.abs(rect.width - column) <= 1, `${side} panel is ${rect.width} wide, not the card's content column width ${column}`);
}

/**
 * The rectangle that the native surface of a card's active tab must take in the window: the card inside its border, below the head and
 * above the foot, less the extent of each side (docs/spec/example-model.md). plane is the origin of the plane in the window, and metrics
 * holds border, head, foot and divider in points. An open side takes its shown size, which is smaller than its stored size when the card
 * cannot hold both that size and the layout minimum of the content.
 */
export function panelSurfaceRect(plane, card, metrics) {
  const { border, head, foot, divider } = metrics;
  const band = (side) => (card.sidebars?.[side] ? (card.sidebars[side].collapsed ? divider : card.sidebars[side].shownSize) : 0);
  return {
    x: plane.x + card.x + border + band("left"),
    y: plane.y + card.y + border + head + band("top"),
    w: card.w - 2 * border - band("left") - band("right"),
    h: card.h - 2 * border - head - foot - band("top") - band("bottom"),
  };
}
