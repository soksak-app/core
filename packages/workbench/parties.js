// Parties of the window: groups of touching content cards with one outer outline, an optional leader and the colors
// (docs/spec/parties.md). The commands core.party.* and core.card.get, and the status core.parties, are registered by
// installParties; the rules are applied to the layout of the window that currently shows the grid.
import { outline, touches } from "soksak";
import { windowSidebar } from "./window-sidebars.js";

/** The theme tokens of the default colors of a party, in their order (docs/spec/parties.md#commands). */
const PARTY_TOKENS = ["party-1", "party-2", "party-3", "party-4", "party-5", "party-6"];
const HEX = /^#[0-9a-fA-F]{6}$/;

/** The parties of the window, in creation order. */
let parties = [];

/** Notifies the watchers of core.parties after a change; set by installParties. */
let notify = () => {};

const fail = (text) => {
  throw new Error(text);
};

/** The grid of the window that shows the layout, or null. It is read through installParties, so this module imports no page module. */
let currentGrid = () => null;

/** The cell rectangle of a card in the grid, or undefined. */
const cellOf = (id) => currentGrid()?.card(id);

/** The card ids of the grid in space order. */
// default: a window with no grid shows no cards, so the party status holds no member (docs/spec/parties.md#queries).
const spaceOrder = () => (currentGrid()?.toJSON().cards ?? []).map((card) => card.id);

/** Splits card ids into connected groups of touching cards; each group keeps the order of ids. */
function groupsOf(ids) {
  const left = [...ids];
  const groups = [];
  while (left.length) {
    const group = [left.shift()];
    for (let grown = true; grown;) {
      grown = false;
      for (let i = 0; i < left.length; i++) {
        if (group.some((member) => touches(cellOf(member), cellOf(left[i])))) {
          group.push(left.splice(i, 1)[0]);
          grown = true;
          i--;
        }
      }
    }
    groups.push(group);
  }
  return groups;
}

// default: a card that no party holds reports a null party (docs/spec/parties.md#queries).
const partyOf = (card) => parties.find((party) => party.cards.includes(card)) ?? null;

const byId = (id) => {
  const party = parties.find((candidate) => candidate.id === id);
  if (!party) fail(`unknown party ${id}`);
  return party;
};

/** The smallest p<n> that no party holds. */
function nextId() {
  for (let n = 1; ; n++) if (!parties.some((party) => party.id === `p${n}`)) return `p${n}`;
}

/** The palette of the theme and mode that the window shows; set by installParties (docs/spec/parties.md#drawing). */
let shownPalette = () => null;

/** The value of a setting, the reader of the settings that installParties gives; the drawing reads the settings party.* with it. */
let setting = (key) => fail(`the parties read the setting ${key} before installParties`);

/** Sends the theme when the tokens that the cards give their surfaces changed; set by installParties. */
let surfacesChanged = () => {};

/** The border width bw and the card radius (0 at the seam) of the shown settings; set by installParties. */
let shape = () => fail("the parties read the shape before installParties");

/** The first default color that no party uses, or the first one when all are used. */
function defaultColor() {
  const used = new Set(parties.map((party) => party.color));
  const colors = PARTY_TOKENS.map((token) => shownPalette()[token]);
  // default: when all six party colors are used, the first one is taken (docs/spec/parties.md#identity-and-values).
  return colors.find((color) => !used.has(color)) ?? colors[0];
}

/** The cards of a party in space order. */
const inSpaceOrder = (cards) => spaceOrder().filter((id) => cards.includes(id));

/** Validates a card list in the order of the refusal table of the specification. */
function checkCards(cards) {
  if (!Array.isArray(cards)) fail("cards must be a list of card ids");
  for (const card of cards) if (!cellOf(card)) fail(`unknown card ${card}`);
  for (const card of cards) if (windowSidebar(card)) fail(`card ${card} is a window sidebar`);
  cards.forEach((card, index) => {
    if (cards.indexOf(card) !== index) fail(`card ${card} is listed more than once`);
  });
  if (cards.length < 2) fail("a party needs at least 2 cards");
  // The refusal lists the cards outside the group of the first card, in request order (docs/spec/parties.md#commands).
  const anchor = groupsOf(cards).find((group) => group.includes(cards[0]));
  const outside = cards.filter((card) => !anchor.includes(card));
  if (outside.length) fail(`cards are not touching: ${outside.join(", ")}`);
}

/**
 * Applies the split rule to the cards that remain of a party after a change (docs/spec/parties.md#changes-of-the-layout). The part
 * with the leader stays, else the part with the most cards, and equal counts keep the part whose first card comes first in the space
 * order. Returns the kept cards and the reason of the split, or null when the cards still form one group.
 */
function splitRule(party, remaining) {
  const groups = groupsOf(remaining);
  if (groups.length <= 1) return { cards: remaining, reason: null };
  const order = spaceOrder();
  const first = (group) => Math.min(...group.map((card) => order.indexOf(card)));
  const withLeader = groups.find((group) => group.includes(party.leader));
  if (withLeader) return { cards: inSpaceOrder(withLeader), reason: "split-leader" };
  // default: the group that the split keeps is the largest, and the first card breaks a tie (docs/spec/parties.md#changes-of-the-layout).
  const kept = [...groups].sort((a, b) => b.length - a.length || first(a) - first(b))[0];
  return { cards: inSpaceOrder(kept), reason: "split-most-cards" };
}

/**
 * Settles a party after its cards changed: a card that left the grid leaves the party, a split keeps one part, and a party with
 * fewer than 2 cards is deleted. before is the card list before the change, and the row lists the cards that left the party.
 */
function settle(party, reason, before) {
  const present = party.cards.filter((card) => cellOf(card));
  let finalReason = reason;
  if (present.length !== party.cards.length && !finalReason) finalReason = "closed";
  party.cards = present;
  if (party.leader && !present.includes(party.leader)) party.leader = null;
  if (party.cards.length >= 2) {
    const split = splitRule(party, party.cards);
    if (split.reason) {
      party.cards = split.cards;
      if (!party.cards.includes(party.leader)) party.leader = null;
      finalReason = split.reason;
    }
  }
  const deleted = party.cards.length < 2;
  party.reason = deleted ? "too-few" : finalReason;
  // default: a party with no recorded member before the change removes no card, and a deleted party lists every card it had (docs/spec/parties.md#commands).
  const removed = (before ?? []).filter((card) => deleted || !party.cards.includes(card));
  return { party: party.id, removed, leader: deleted ? null : party.leader, deleted };
}

/** Removes the parties that have fewer than 2 cards, as settle deletes them. */
function finish() {
  parties = parties.filter((party) => party.cards.length >= 2);
}

/** Members of the party as card states, the leader first and the other cards in space order. */
function memberStates(party) {
  return [party.leader, ...party.cards.filter((card) => card !== party.leader)].filter(Boolean).map(cardState);
}

/** The card state of a card (docs/spec/parties.md#queries). */
export function cardState(card) {
  const cell = cellOf(card);
  const party = partyOf(card);
  // default: a card with no tab data has no tabs (docs/spec/parties.md#queries).
  const tabs = (cell.data?.tabs ?? []).map((tab) => ({ tab: tab.id, plugin: tab.plugin, status: {} }));
  // default: a card with no tab data reports no active tab, and a card in no party reports a null party (docs/spec/parties.md#queries).
  return { card, party: party?.id ?? null, leader: party?.leader === card, activeTab: cell.data?.activeId ?? null, tabs };
}

/**
 * The touching cards that a card in no party can group with: the cards in no party that are not window sidebars (docs/spec/parties.md#card-menu).
 * A card in a party has no candidates.
 */
export function groupCandidates(card) {
  if (partyOf(card)) return [];
  return currentGrid().toJSON().cards.map((c) => c.id)
    .filter((other) => other !== card && !partyOf(other) && !windowSidebar(other) && touches(cellOf(card), cellOf(other)));
}

/**
 * The card menu items of a content card that are party items (docs/spec/parties.md#card-menu). Each item names its element and the command
 * it runs with its params. A card in a party gets the leader item, one color item per theme token party-1 to party-6, and a take item per
 * other party that touches the card. The group item is the chooser of groupCandidates, which the card tools menu opens.
 */
export function partyMenuItems(card) {
  const cell = cellOf(card);
  const party = partyOf(card);
  const items = [];
  if (party) {
    items.push(party.leader === card
      ? { element: "core.party.menu.leader", label: "대표 카드 해제", command: "core.party.update", params: { party: party.id, leader: null } }
      : { element: "core.party.menu.leader", label: "대표 카드로 지정", command: "core.party.update", params: { party: party.id, leader: card } });
    for (const token of PARTY_TOKENS) {
      items.push({ element: "core.party.menu.color", label: `색 ${token.slice("party-".length)}`, command: "core.party.update", params: { party: party.id, color: shownPalette()[token] } });
    }
  }
  // A take removes the card from its holder, so a card in no party has no take item (docs/spec/parties.md#card-menu).
  for (const other of party ? parties : []) {
    if (other === party || !other.cards.some((member) => touches(cell, cellOf(member)))) continue;
    // A take that leaves its former party with fewer than 2 cards deletes that party, and the label states it (docs/spec/parties.md#card-menu).
    const note = party.cards.length === 2 ? `, 파티 ${party.id}가 사라짐` : "";
    items.push({ element: "core.party.menu.take", label: `파티 ${other.id}에 합치기${note}`, command: "core.party.add", params: { party: other.id, card, take: true } });
  }
  return items;
}

/**
 * The rectilinear loops of the outline of rects (docs/spec/parties.md#drawing). Adjacent cards join at half the gap of the grid, and the
 * outline is inset by half the border width. A card with no neighbour has the same outline alone.
 */
function partyLoops(grid, rects) {
  return pairsOf(partyOutline(grid, rects).loops);
}

/** The loops of an outline as lists of [x, y] points. */
const pairsOf = (loops) => loops.map((loop) => loop.map((point) => [point.x, point.y]));

/**
 * The line offset d of the party look: the distance from the edge of a card to the center of the party line, at most g/2 - w/2 so that
 * the outer side of the line ends at the middle of the gap and the lines of two adjacent parties never overlap
 * (docs/spec/parties.md#drawing). g is the plane gap.
 */
function lineOffset(g) {
  const w = setting("party.width");
  const d = {
    center: g / 2 - w / 2,
    half: Math.max(g / 4, w / 2 + 1),
    hug: w / 2 + shape().bw + 1.5,
    offset: setting("party.offset"),
  }[setting("party.place")];
  return Math.min(d, g / 2 - w / 2);
}

/**
 * The corner radius of the party line for the line offset d: square 0, small 4, and concentric with the card corner, which is square at the
 * seam, where r + d is negative.
 */
function cornerRadius(d) {
  return { square: 0, small: 4, concentric: Math.max(0, shape().radius + d) }[setting("party.corner")];
}

/** The outline of the cards of a party: each card padded by half the gap and the union inset to the line offset. */
function partyOutline(grid, rects) {
  const d = lineOffset(grid.gap);
  return outline(rects, { pad: grid.gap / 2, inset: grid.gap / 2 - d, radius: cornerRadius(d) });
}

/** The party record of core.parties and core.party.get, with its outline in window points. */
function record(party) {
  const rects = party.cards.map((card) => currentGrid().rect(card)).filter(Boolean);
  return {
    id: party.id, cards: [...party.cards], leader: party.leader, color: party.color, leaderColor: party.leaderColor,
    outline: partyLoops(currentGrid(), rects), reason: party.reason,
  };
}

/** The parties of the window in the form of the storage member of a space (docs/spec/parties.md#storage). */
export function storedParties() {
  return parties.map(({ id, cards, leader, color, leaderColor }) => ({ id, cards: [...cards], leader, color, leaderColor }));
}

/**
 * Replaces the parties of the window with the parties of the shown space (docs/spec/parties.md#storage). A loaded party changes no
 * composition, so its reason is null.
 */
export function loadParties(stored) {
  parties = stored.map(({ id, cards, leader, color, leaderColor }) => ({ id, cards: [...cards], leader, color, leaderColor, reason: null }));
  notify();
}

/** The list of the party records, one per party (core.parties). */
export function partyList() {
  return parties.map(record);
}

/** Creates the party of a card list and returns the reply of core.party.create. */
function create({ cards, color, leader, leaderColor, take = false }) {
  checkCards(cards);
  const existing = parties.find((party) => party.cards.length === cards.length && cards.every((card) => party.cards.includes(card)));
  if (existing) return { party: record(existing), taken: [], changed: [] };
  for (const card of cards) {
    const holder = partyOf(card);
    if (holder && !take) fail(`card ${card} belongs to party ${holder.id}`);
  }
  if (leader !== undefined && leader !== null && !cards.includes(leader)) fail(`leader ${leader} is not in the party`);
  if (color !== undefined && !HEX.test(color)) fail("color must be #rrggbb");
  if (leaderColor !== undefined && leaderColor !== null && !HEX.test(leaderColor)) fail("color must be #rrggbb");
  // The identifier is the smallest one that no party holds when the party is created (docs/spec/parties.md#identity-and-values), so it is
  // chosen before a former party that the take empties is deleted, and the new party never takes the identifier of a former party.
  const id = nextId();
  const taken = [];
  const changed = [];
  for (const card of cards) {
    const holder = partyOf(card);
    if (!holder) continue;
    taken.push({ card, from: holder.id });
    const before = [...holder.cards];
    holder.cards = holder.cards.filter((member) => member !== card);
    if (holder.leader === card) holder.leader = null;
    changed.push(settle(holder, "taken", before));
  }
  finish();
  const party = {
    // default: a create without a leader, a color or a leader color takes the rules of docs/spec/parties.md#identity-and-values: no leader, the first unused color and a leader color that follows the theme.
    id, cards: inSpaceOrder(cards), leader: leader ?? null, color: color ?? defaultColor(),
    // default: the leader color that the person did not choose follows party-leader of the theme (docs/spec/parties.md#identity-and-values).
    leaderColor: leaderColor ?? null, reason: "created",
  };
  parties.push(party);
  changed.push({ party: party.id, removed: [], leader: party.leader, deleted: false });
  return { party: record(party), taken, changed };
}

/** Updates the color, the leader or the leader color of a party. */
function update({ party: id, color, leader, leaderColor }) {
  const party = byId(id);
  if (color !== undefined && !HEX.test(color)) fail("color must be #rrggbb");
  if (leaderColor !== undefined && leaderColor !== null && !HEX.test(leaderColor)) fail("color must be #rrggbb");
  if (leader !== undefined && leader !== null && !party.cards.includes(leader)) fail(`leader ${leader} is not in the party`);
  const before = JSON.stringify([party.leader, party.color, party.leaderColor]);
  if (leader !== undefined) party.leader = leader;
  if (color !== undefined) party.color = color;
  if (leaderColor !== undefined) party.leaderColor = leaderColor;
  const changed = JSON.stringify([party.leader, party.color, party.leaderColor]) === before
    ? [] : [{ party: party.id, removed: [], leader: party.leader, deleted: false }];
  if (changed.length) party.reason = "updated";
  return { party: record(party), changed };
}

/** Adds a card that touches the party. */
function add({ party: id, card, take = false }) {
  const party = byId(id);
  checkCards([...party.cards.filter((member) => member !== card), card]);
  if (party.cards.includes(card)) return { party: record(party), taken: [], changed: [] };
  const holder = partyOf(card);
  if (holder && !take) fail(`card ${card} belongs to party ${holder.id}`);
  if (!party.cards.some((member) => touches(cellOf(member), cellOf(card)))) fail(`cards are not touching: ${card}`);
  const taken = [];
  const changed = [];
  if (holder) {
    taken.push({ card, from: holder.id });
    const before = [...holder.cards];
    holder.cards = holder.cards.filter((member) => member !== card);
    if (holder.leader === card) holder.leader = null;
    changed.push(settle(holder, "taken", before));
  }
  finish();
  party.cards = inSpaceOrder([...party.cards, card]);
  party.reason = "taken";
  changed.push({ party: party.id, removed: [], leader: party.leader, deleted: false });
  return { party: record(party), taken, changed };
}

/** Removes a card from a party and applies the split rule to the rest. A card that the party does not hold is refused. */
function remove({ party: id, card }) {
  const party = byId(id);
  if (!party.cards.includes(card)) fail(`card ${card} is not in party ${id}`);
  const before = [...party.cards];
  party.cards = party.cards.filter((member) => member !== card);
  if (party.leader === card) party.leader = null;
  const row = settle(party, "removed", before);
  finish();
  return { party: row.deleted ? null : record(party), changed: [row] };
}

/** Deletes a party and keeps its cards in the layout. */
function deleteParty({ party: id }) {
  const party = byId(id);
  const row = { party: party.id, removed: [...party.cards], leader: null, deleted: true };
  parties = parties.filter((candidate) => candidate !== party);
  return { party: { id: party.id }, changed: [row] };
}

/**
 * Corrects each party that a layout change affected, in the same change (docs/spec/parties.md#changes-of-the-layout), then draws the
 * parties and tells the watchers of core.parties when a party changed. change names what the grid alone does not show: `moved`, the
 * cards that the change moved, and `split`, the new card `born` of each split with the card `card` it was split from. A card that left
 * the grid leaves its party (closed); the new card of a split joins the party of the card it was split from (split); a moved card whose
 * party is no longer one group leaves it (moved); the remaining cards that are no longer connected keep one part by the split rule, and
 * a party with fewer than 2 cards is deleted. Returns one row for each corrected party, in the order of the parties.
 */
export function reconcile({ moved, split }) {
  // default: a window with no grid shows no cards, so no layout change reaches its parties (docs/spec/parties.md#queries).
  if (!currentGrid()) return [];
  const rows = [];
  for (const party of parties) {
    const before = [...party.cards];
    let reason = null;
    if (party.cards.some((card) => !cellOf(card))) reason = "closed";
    for (const { card, born } of split) {
      if (cellOf(born) && party.cards.includes(card) && !partyOf(born)) {
        party.cards = inSpaceOrder([...party.cards, born]);
        reason = "split";
      }
    }
    for (const card of moved) {
      if (!party.cards.includes(card) || groupsOf(party.cards.filter((member) => cellOf(member))).length <= 1) continue;
      party.cards = party.cards.filter((member) => member !== card);
      if (party.leader === card) party.leader = null;
      reason = "moved";
    }
    if (!reason && groupsOf(party.cards).length <= 1) continue;
    rows.push(settle(party, reason, before));
  }
  finish();
  if (rows.length) {
    drawParties();
    notify();
  }
  return rows;
}

// The width of the leader card line of party.leader card, and the distance of its center inside the card edge (docs/spec/parties.md#drawing).
const LEADER_CARD_WIDTH = 1.5;
const SVG_NS = "http://www.w3.org/2000/svg";
// The layer that holds the party paths. It is created in the plane on the first drawing.
let layer = null;
// The plane element of the page, or null when the window has no page (a test of the registry has none).
let planeOf = () => null;

function drawnPath(attributes) {
  const element = document.createElementNS(SVG_NS, "path");
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, String(value));
  return element;
}

/**
 * Draws the parties into the plane by the settings party.* (docs/spec/parties.md#drawing): the outer outline of each party, its leader
 * indication, the tint of its cards and the rule stretches between two parties. The outline is built from the presented rectangles of
 * the cards. It runs at each render of the plane (index.html), so the card elements and the rule elements of that render are read.
 */
export function drawParties() {
  const grid = currentGrid();
  const planeElement = planeOf();
  if (!grid || !planeElement) return;
  if (!layer || !layer.isConnected) {
    layer = document.createElementNS(SVG_NS, "svg");
    layer.setAttribute("class", "parties");
    layer.setAttribute("style", "position:absolute;left:0;top:0;width:100%;height:100%;overflow:visible;pointer-events:none");
    planeElement.append(layer);
  }
  layer.replaceChildren();
  const width = setting("party.width");
  const opacity = setting("party.opacity") / 100;
  const corner = setting("party.corner");
  for (const party of parties) {
    const rects = party.cards.map((card) => grid.rect(card)).filter(Boolean);
    const drawn = partyOutline(grid, rects);
    const loops = pairsOf(drawn.loops);
    if (setting("party.wrap") !== "fill") {
      layer.append(drawnPath({
        "data-party": party.id, d: corner === "square" ? loopsPath(loops) : drawn.path, fill: "none", stroke: party.color,
        "stroke-width": width, "stroke-opacity": opacity, "stroke-linejoin": corner === "square" ? "miter" : "round",
      }));
    }
    if (party.leader) layer.append(...leaderIndication(grid, party, loops, width, opacity));
  }
  tintCards(planeElement);
  cutRules(planeElement, grid);
  surfacesChanged();
}

/** The elements of the leader indication of a party by party.leader and its color by party.leaderColor (docs/spec/parties.md#drawing). */
function leaderIndication(grid, party, loops, width, opacity) {
  // default: a party with no leader color draws its leader indication in the theme token party-leader (docs/spec/parties.md#drawing).
  const color = setting("party.leaderColor") === "party" ? party.color : party.leaderColor ?? shownPalette()["party-leader"];
  const kind = setting("party.leader");
  if (kind === "sides") {
    const leaderLoops = partyLoops(grid, [grid.rect(party.leader)]);
    return [drawnPath({
      "data-party-leader": party.id, d: sidesPath(leaderBorder(loops, leaderLoops)), fill: "none", stroke: color,
      "stroke-width": width, "stroke-opacity": opacity,
    })];
  }
  if (kind === "card") {
    const line = outline([grid.rect(party.leader)], { pad: -LEADER_CARD_WIDTH / 2, radius: shape().radius });
    return [drawnPath({ "data-party-leader": party.id, d: line.path, fill: "none", stroke: color, "stroke-width": LEADER_CARD_WIDTH })];
  }
  return [];
}

/**
 * The color #rrggbb of a mixed with b by percent: round(a × (1 − t) + b × t) for each sRGB channel (docs/spec/parties.md#drawing). The
 * value is computed here because the specification fixes this formula for every host, and the color-mix of CSS mixes in a color space
 * of its own and gives the hosts no value to send.
 */
function mix(a, b, percent) {
  const t = percent / 100;
  const channel = (hex, index) => parseInt(hex.slice(1 + index * 2, 3 + index * 2), 16);
  return `#${[0, 1, 2].map((index) => Math.round(channel(a, index) * (1 - t) + channel(b, index) * t).toString(16).padStart(2, "0")).join("")}`;
}

/** The card background of a card: the card color mixed with the color of its party by party.tint, or null when it has no tint. */
export function cardBackground(card) {
  const party = setting("party.wrap") === "line" ? null : partyOf(card);
  return party ? mix(shownPalette().card, party.color, setting("party.tint")) : null;
}

/**
 * The tokens that the cards of the parties give their surfaces (docs/spec/native-surfaces.md#view-surfaces): {<surface>: {"--card": <card
 * background>}} for each tab of a card with a tint; the surface of a tab has the identifier of the tab.
 */
export function surfaceTokens() {
  const out = {};
  if (!currentGrid()) return out;
  for (const party of parties) {
    for (const card of party.cards) {
      const background = cardBackground(card);
      if (background === null) continue;
      // default: a card with no tab data has no tabs and gives no surface a token (docs/spec/parties.md#queries).
      for (const tab of cellOf(card)?.data?.tabs ?? []) out[tab.id] = { "--card": background };
    }
  }
  return out;
}

/** Sets the card background --card on each card of a party with a tint and the header row tint on its chrome; removes it elsewhere. */
function tintCards(planeElement) {
  for (const element of planeElement.querySelectorAll("article.card[data-card-id]")) {
    const background = cardBackground(element.dataset.cardId);
    const head = element.querySelector(":scope > .chrome");
    if (background === null) {
      element.style.removeProperty("--card");
      head?.style.removeProperty("--card");
      continue;
    }
    element.style.setProperty("--card", background);
    head?.style.setProperty("--card", mix(background, partyOf(element.dataset.cardId).color, setting("party.head")));
  }
}

/**
 * The stretches of the boundaries between two cards of two different parties, {axis, at, from, to} in plane points: at is the position of
 * the rule element across its axis, and from and to the extent along it, half a gap past the two cards as a solid rule reaches.
 */
function partyBoundaries(grid) {
  const half = grid.gap / 2;
  const out = [];
  parties.forEach((one, index) => {
    for (const other of parties.slice(index + 1)) {
      for (const a of one.cards) {
        for (const b of other.cards) {
          const cellA = cellOf(a);
          const cellB = cellOf(b);
          if (!cellA || !cellB || !touches(cellA, cellB)) continue;
          const ra = grid.rect(a);
          const rb = grid.rect(b);
          if (cellA.c1 === cellB.c0 || cellB.c1 === cellA.c0) {
            const before = cellA.c1 === cellB.c0 ? ra : rb;
            out.push({ axis: "x", at: before.x + before.w + half - 0.5, from: Math.max(ra.y, rb.y) - half, to: Math.min(ra.y + ra.h, rb.y + rb.h) + half });
          } else {
            const above = cellA.r1 === cellB.r0 ? ra : rb;
            out.push({ axis: "y", at: above.y + above.h + half - 0.5, from: Math.max(ra.x, rb.x) - half, to: Math.min(ra.x + ra.w, rb.x + rb.w) + half });
          }
        }
      }
    }
  });
  return out;
}

/**
 * With party.rules party, leaves out the part of each solid rule element that lies on a boundary between two parties: a rule wholly on
 * such boundaries is hidden, and a rule partly on them is clipped to the rest (docs/spec/parties.md#drawing). The faint full lines and the
 * grips are other elements and stay.
 */
function cutRules(planeElement, grid) {
  const boundaries = setting("party.rules") === "party" ? partyBoundaries(grid) : [];
  for (const element of planeElement.querySelectorAll('.sp-rule[data-virtual="false"]')) {
    const axis = element.dataset.axis;
    const across = parseFloat(axis === "x" ? element.style.left : element.style.top);
    const start = parseFloat(axis === "x" ? element.style.top : element.style.left);
    const length = parseFloat(axis === "x" ? element.style.height : element.style.width);
    const thickness = parseFloat(axis === "x" ? element.style.width : element.style.height);
    const cuts = boundaries.filter((boundary) => boundary.axis === axis && Math.abs(boundary.at - across) < 1);
    element.style.removeProperty("visibility");
    element.style.removeProperty("clip-path");
    if (!cuts.length) continue;
    let pieces = [[start, start + length]];
    for (const cut of cuts) {
      pieces = pieces.flatMap(([lo, hi]) => [[lo, Math.min(hi, cut.from)], [Math.max(lo, cut.to), hi]]).filter(([lo, hi]) => hi > lo);
    }
    if (!pieces.length) {
      element.style.visibility = "hidden";
      continue;
    }
    const local = pieces.map(([lo, hi]) => (axis === "x"
      ? `M0 ${lo - start}H${thickness}V${hi - start}H0Z`
      : `M${lo - start} 0H${hi - start}V${thickness}H${lo - start}Z`));
    element.style.setProperty("clip-path", `path("${local.join("")}")`);
  }
}

/** The path of closed loops of points. */
function loopsPath(loops) {
  return loops.map((loop) => `${loop.map((point, index) => `${index === 0 ? "M" : "L"}${point[0]} ${point[1]}`).join(" ")} Z`).join(" ");
}

/** The path of separate sides, each a move and a line. */
function sidesPath(sides) {
  return sides.map((side) => `M${side[0][0]} ${side[0][1]} L${side[1][0]} ${side[1][1]}`).join(" ");
}

/** The sides of the loops, each side from a point to the next point of its loop. */
function loopSides(loops) {
  return loops.flatMap((loop) => loop.map((point, index) => [point, loop[(index + 1) % loop.length]]));
}

/**
 * The parts of the outline loops that lie on the border of the leader card (docs/spec/parties.md#drawing): a side of the party outline
 * that is on a side of the leader card's own loop, with the overlap of the two sides.
 */
function leaderBorder(loops, leaderLoops) {
  const borders = loopSides(leaderLoops);
  const out = [];
  for (const side of loopSides(loops)) {
    for (const border of borders) {
      const shared = sharedPart(side, border);
      if (shared) out.push(shared);
    }
  }
  return out;
}

/** The overlap of two axis-aligned sides on the same line, or null. */
function sharedPart(a, b) {
  const horizontal = a[0][1] === a[1][1] && b[0][1] === b[1][1] && a[0][1] === b[0][1];
  const vertical = a[0][0] === a[1][0] && b[0][0] === b[1][0] && a[0][0] === b[0][0];
  if (!horizontal && !vertical) return null;
  // The coordinate along the side: x for a horizontal side, y for a vertical one.
  const along = horizontal ? 0 : 1;
  const lo = Math.max(Math.min(a[0][along], a[1][along]), Math.min(b[0][along], b[1][along]));
  const hi = Math.min(Math.max(a[0][along], a[1][along]), Math.max(b[0][along], b[1][along]));
  if (!(lo < hi)) return null;
  const line = horizontal ? a[0][1] : a[0][0];
  return horizontal ? [[lo, line], [hi, line]] : [[line, lo], [line, hi]];
}

/**
 * Registers the party commands and the party status of the window. notifyChange is called after each change so the watchers of
 * core.parties read the new value. status is the registration function of the core exposure and registry is the core registry, whose
 * command registers each party command under its declared name (the exposure check reads the name at that call).
 */
export function installParties({ status, registry, notifyChange, grid, plane, palette, setting: read, shape: shapeValues, surfacesChanged: sendSurfaces }) {
  notify = notifyChange;
  currentGrid = grid;
  shownPalette = palette;
  setting = read;
  shape = shapeValues;
  // default: a registry without a page has no surface that receives a theme.
  surfacesChanged = sendSurfaces ?? (() => {});
  // default: a registry without a page passes no plane, so nothing is drawn.
  planeOf = plane ?? (() => null);
  status("core.parties", () => (currentGrid() ? partyList() : []));
  const run = (fn) => (params) => {
    const result = fn(params);
    drawParties();
    notify();
    return result;
  };
  registry.command("core.party.create", run(create));
  registry.command("core.party.update", run(update));
  registry.command("core.party.add", run(add));
  registry.command("core.party.remove", run(remove));
  registry.command("core.party.delete", run(deleteParty));
  registry.command("core.party.get", ({ party }) => ({ ...record(byId(party)), members: memberStates(byId(party)) }));
  registry.command("core.card.get", ({ card }) => {
    if (!cellOf(card)) fail(`unknown card ${card}`);
    return cardState(card);
  });
}
