// The look of the parties follows the settings party.* (docs/spec/settings.md#values, docs/spec/parties.md#drawing). The window is one
// row of the cards a to p in the dark midnight theme, gap 12, so the plane gap g is 12 and the card color is #191b24. Each test sets
// the settings it reads, draws the parties as a render of the page does (drawParties, index.html onRender) and restores the defaults.
import assert from "node:assert/strict";
import { test } from "node:test";
import { openPartyWindow } from "./support/party-window.mjs";

const PARTY_KEYS = ["party.wrap", "party.place", "party.offset", "party.corner", "party.width", "party.opacity", "party.tint",
  "party.head", "party.palette", "party.leader", "party.leaderColor", "party.rules"];

// Whether the settings of the process are connected to the store in memory; the first window of the file connects them.
let connected = false;

/** The window with a settings store in memory, so that a test changes settings through the one change path. */
async function openLookWindow() {
  const window = await openPartyWindow();
  const settings = await import("../settings.js");
  if (!connected) {
    connected = true;
    const memory = { common: {}, projects: [] };
    await settings.connectSettings({
      snapshot: async () => structuredClone(memory),
      // A value undefined removes the stored value, as the host store does.
      settings: async (_id, values) => {
        memory.common = Object.fromEntries(Object.entries({ ...memory.common, ...values }).filter(([, value]) => value !== undefined));
      },
      onChange: () => () => {},
    });
  }
  const { drawParties } = await import("../parties.js");
  const { currentGrid } = await import("../plane.js");
  const look = async (patch) => {
    await settings.set(patch, "common", "test");
    drawParties();
  };
  const restore = () => settings.set(Object.fromEntries(PARTY_KEYS.map((key) => [key, undefined])), "common", "test");
  return { ...window, settings, look, restore, grid: currentGrid, drawParties };
}

/** The least x of the points of the loops of a party record. */
const leastX = (loops) => Math.min(...loops.flat().map((point) => point[0]));

test("the defaults draw the party line of the rail width at half the gap less half the width", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  try {
    await window.reset();
    await window.run("core.party.create", { cards: ["a", "b"] });
    const party = await window.run("core.party.get", { party: "p1" });
    const path = document.querySelector('path[data-party="p1"]');
    assert.equal(path.getAttribute("stroke-width"), "4");
    // center: d = g/2 - w/2 = 6 - 2 = 4, so the line stands 4 left of card a.
    assert.equal(leastX(party.outline), window.grid().rect("a").x - 4, "the default line offset is not g/2 - w/2");
  } finally {
    window.close();
  }
});

test("the width, the place and the offset of the settings move and widen the party line", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  try {
    await window.reset();
    await window.run("core.party.create", { cards: ["a", "b"] });
    const x = window.grid().rect("a").x;
    await window.look({ "party.width": 1.5 });
    let party = await window.run("core.party.get", { party: "p1" });
    assert.equal(document.querySelector('path[data-party="p1"]').getAttribute("stroke-width"), "1.5");
    assert.equal(leastX(party.outline), x - 5.25, "center with the width 1.5 does not give d = 6 - 0.75");
    await window.look({ "party.place": "half" });
    party = await window.run("core.party.get", { party: "p1" });
    assert.equal(leastX(party.outline), x - 3, "half does not give d = max(g/4, w/2 + 1) = 3");
    await window.look({ "party.place": "hug" });
    party = await window.run("core.party.get", { party: "p1" });
    assert.equal(leastX(party.outline), x - 3.25, "hug does not give d = w/2 + bw + 1.5 = 3.25");
    await window.look({ "party.place": "offset", "party.offset": 9 });
    party = await window.run("core.party.get", { party: "p1" });
    assert.equal(leastX(party.outline), x - 5.25, "an offset past g/2 - w/2 is not drawn at g/2 - w/2");
  } finally {
    await window.restore();
    window.close();
  }
});

test("the corner, the opacity and the wrap of the settings change the party line", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  try {
    await window.reset();
    await window.run("core.party.create", { cards: ["a", "b"] });
    await window.look({ "party.corner": "concentric", "party.opacity": 85 });
    const path = document.querySelector('path[data-party="p1"]');
    assert.match(path.getAttribute("d"), /A/, "a concentric corner draws no arc");
    assert.equal(path.getAttribute("stroke-opacity"), "0.85");
    assert.equal(path.getAttribute("stroke-linejoin"), "round");
    await window.look({ "party.wrap": "fill" });
    assert.equal(document.querySelector('path[data-party="p1"]'), null, "fill draws a party line");
  } finally {
    await window.restore();
    window.close();
  }
});

test("the tint mixes the party color into the card background and the header row", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  try {
    await window.reset();
    await window.run("core.party.create", { cards: ["a", "b"] });
    const card = document.querySelector('article.card[data-card-id="a"]');
    const other = document.querySelector('article.card[data-card-id="c"]');
    assert.equal(card.style.getPropertyValue("--card"), "", "the line look tints the card");
    await window.look({ "party.wrap": "both", "party.tint": 8, "party.head": 20 });
    // #191b24 mixed with #a06ce0 by 8 percent, and that mixed with #a06ce0 by 20 percent.
    assert.equal(card.style.getPropertyValue("--card"), "#242133");
    assert.equal(card.querySelector(".chrome").style.getPropertyValue("--card"), "#3d3056");
    assert.equal(other.style.getPropertyValue("--card"), "", "a card outside the party is tinted");
    await window.look({ "party.wrap": "line" });
    assert.equal(card.style.getPropertyValue("--card"), "", "the line look keeps the tint");
  } finally {
    await window.restore();
    window.close();
  }
});

test("the leader settings draw the leader card line in the party color", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  try {
    await window.reset();
    await window.run("core.party.create", { cards: ["a", "b"], leader: "a" });
    await window.look({ "party.leader": "card", "party.leaderColor": "party" });
    const party = await window.run("core.party.get", { party: "p1" });
    const leader = document.querySelector('path[data-party-leader="p1"]');
    assert.equal(leader.getAttribute("stroke"), party.color, "the leader line is not in the party color");
    assert.equal(leader.getAttribute("stroke-width"), "1.5");
    assert.match(leader.getAttribute("d"), /A/, "the leader card line has no card radius");
    await window.look({ "party.leader": "mark" });
    assert.equal(document.querySelector('path[data-party-leader="p1"]'), null, "mark draws a leader line");
  } finally {
    await window.restore();
    window.close();
  }
});

test("the rules setting leaves out the rule stretch between two parties", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  try {
    await window.reset();
    await window.run("core.party.create", { cards: ["a", "b"] });
    await window.run("core.party.create", { cards: ["c", "d"] });
    const between = window.grid().rect("c").x - window.grid().gap / 2 - 0.5;
    const ruleAt = (x) => [...document.querySelectorAll('.sp-rule[data-virtual="false"][data-axis="x"]')]
      .find((el) => Math.abs(parseFloat(el.style.left) - x) < 1);
    assert.ok(ruleAt(between), "no solid rule between the parties");
    await window.look({ "party.rules": "party" });
    assert.equal(ruleAt(between).style.visibility, "hidden", "the rule between two parties is drawn");
    const inside = window.grid().rect("b").x - window.grid().gap / 2 - 0.5;
    assert.notEqual(ruleAt(inside).style.visibility, "hidden", "the rule inside a party is left out");
  } finally {
    await window.restore();
    window.close();
  }
});

test("the apart palette gives new parties the purple and the teal of the mode", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  try {
    await window.reset();
    await window.look({ "party.palette": "apart" });
    const first = await window.run("core.party.create", { cards: ["a", "b"] });
    const second = await window.run("core.party.create", { cards: ["c", "d"] });
    assert.deepEqual([first.party.color, second.party.color], ["#a06ce0", "#3fc1a5"]);
  } finally {
    await window.restore();
    window.close();
  }
});

test("a party setting of another form is refused with the setting and the value", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  const refused = (patch) => assert.throws(() => window.settings.set(patch, "common", "test"));
  try {
    assert.throws(() => window.settings.set({ "party.width": 3 }, "common", "test"),
      { message: "Invalid setting party.width: 3 is not one of 1, 1.5, 2, 4" });
    assert.throws(() => window.settings.set({ "party.offset": 0.3 }, "common", "test"),
      { message: "Invalid setting party.offset: 0.3 is not a number from 0.5 to 24 in steps of 0.5" });
    assert.throws(() => window.settings.set({ "party.opacity": 42 }, "common", "test"),
      { message: "Invalid setting party.opacity: 42 is not a number from 40 to 100 in steps of 5" });
    refused({ "party.tint": 41 });
    refused({ "party.head": -1 });
    refused({ "party.wrap": "edge" });
    refused({ "party.place": "middle" });
    refused({ "party.palette": "warm" });
  } finally {
    window.close();
  }
});

test("a tinted party card gives each surface of the card its card background through the theme", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  try {
    await window.reset();
    await window.look({ "party.wrap": "both", "party.tint": 8 });
    assert.deepEqual(window.settings.pageTheme().surfaces, {}, "a window without parties gives a surface a token");
    await window.run("core.party.create", { cards: ["a", "b"] });
    const tabs = (card) => window.grid().card(card).data.tabs.map((tab) => tab.id);
    const expected = Object.fromEntries([...tabs("a"), ...tabs("b")].map((tab) => [tab, { "--card": "#242133" }]));
    assert.deepEqual(window.settings.pageTheme().surfaces, expected, "the surfaces of the party cards do not get their card background");
    // The party command drew the parties, which sent the theme with these surfaces, so a second send finds nothing new.
    assert.equal(window.settings.sendSurfaceTheme(), false, "the party change did not send the theme of the surfaces");
    await window.run("core.party.delete", { party: "p1" });
    assert.deepEqual(window.settings.pageTheme().surfaces, {});
    assert.equal(window.settings.sendSurfaceTheme(), false, "the deletion did not send the theme of the surfaces");
  } finally {
    await window.restore();
    window.close();
  }
});

/** The greatest x of the points of the loops of a party record. */
const greatestX = (loops) => Math.max(...loops.flat().map((point) => point[0]));

test("the band of a party line ends at the middle of the gap, so two neighbouring bands never overlap", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  try {
    await window.reset();
    await window.run("core.party.create", { cards: ["a", "b"] });
    await window.run("core.party.create", { cards: ["c", "d"] });
    // g = 12 and w = 4: hug gives 2 + 1 + 1.5 = 4.5 and the offset 13, both past g/2 - w/2 = 4.
    for (const patch of [{ "party.place": "hug" }, { "party.place": "offset", "party.offset": 13 }]) {
      await window.look(patch);
      const first = await window.run("core.party.get", { party: "p1" });
      const second = await window.run("core.party.get", { party: "p2" });
      const middle = window.grid().rect("c").x - window.grid().gap / 2;
      assert.ok(greatestX(first.outline) + 2 <= middle && leastX(second.outline) - 2 >= middle,
        `${JSON.stringify(patch)}: the band of p1 ends at ${greatestX(first.outline) + 2} and the band of p2 starts at ${leastX(second.outline) - 2}, across the middle ${middle}`);
    }
  } finally {
    await window.restore();
    window.close();
  }
});

test("a concentric corner at the seam is square, with no radius below 0", { timeout: 10000 }, async () => {
  const window = await openLookWindow();
  const { halfGap } = window.settings;
  const { setGap, settle } = await import("../plane.js");
  try {
    await window.reset();
    await window.settings.set({ gap: 0 }, "common", "test");
    setGap(halfGap());
    settle();
    await window.run("core.party.create", { cards: ["a", "b"] });
    await window.look({ "party.corner": "concentric" });
    const party = await window.run("core.party.get", { party: "p1" });
    const points = (document.querySelector('path[data-party="p1"]').getAttribute("d").match(/-?\d+(?:\.\d+)?/g) ?? []).map(Number);
    const corners = party.outline.flat().flatMap((point) => point);
    assert.doesNotMatch(document.querySelector('path[data-party="p1"]').getAttribute("d"), /A/, "the seam corner has an arc");
    assert.deepEqual([...new Set(points)].sort((p, q) => p - q), [...new Set(corners)].sort((p, q) => p - q),
      "the seam corner is not at the corner of the outline");
  } finally {
    await window.settings.set({ gap: undefined }, "common", "test");
    setGap(halfGap());
    settle();
    await window.restore();
    window.close();
  }
});
