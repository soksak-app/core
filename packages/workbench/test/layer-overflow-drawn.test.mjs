// The drawing of the overflow of the layer buttons of the status bar (docs/spec/cases/layer-overflow-drawn.json,
// docs/spec/plugins.md#layers, Status bar overflow drawing): the page measures each layer button in its forms and the fold button, folds
// them by overflowLayers for the room of the bar and draws the items of the result in the generated work status bar.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { createWorkStatusBar } from "../components-bars.js";
import { drawnLayers, overflowLayers } from "../layer-status.js";

const CASES = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/layer-overflow-drawn.json", import.meta.url), "utf8"));

// JSDOM lays out nothing, so the page test measures a button by its text: each character 6 points, a full title in full, a cut title at
// most 14 characters, an icon form 20 points, as a font of one width would measure it; the native tests measure in their own fonts.
const GAP = 4;
const measure = {
  layer: (layer, form) => (form === "icon" ? 20 : 26 + 6 * (form === "short" ? Math.min(14, layer.title.length) : layer.title.length)),
  fold: (count) => 16 + 6 * `진행 +${count}`.length,
  lump: (attention, count) => 16 + 6 * `확인 ${attention} · 진행 +${count}`.length,
  gap: GAP,
};

/** The work status bar with the layers drawn for room, and the items that the bar draws in its order. */
function drawAt(layers, room) {
  const { document } = new JSDOM('<div id="bar"></div>').window;
  globalThis.document = document;
  const root = document.getElementById("bar");
  const entries = layers.map((layer) => ({ ...layer, plugin: "p", icon: "", shown: false, home: "main" }));
  const bound = [];
  createWorkStatusBar(root, { values: () => ({ project: "", cards: 0, theme: "t", mode: "m", settingsKey: "", rooms: [], ...drawnLayers(entries, measure, room) }),
    bind: (element, command, params) => bound.push([element.dataset.expose, element.dataset.key, command, params]) }).draw(true);
  const items = [...root.querySelectorAll('[data-expose="core.statusbar.layer"], [data-expose="core.statusbar.fold"]')].map((element) => {
    if (element.dataset.expose === "core.statusbar.layer") {
      // The form is what the element draws: no title for an icon, the title cut at w-label for a short one.
      const title = element.querySelector(".statusbar__layer__label");
      const form = title === null ? "icon" : element.dataset.form;
      return { name: "core.statusbar.layer", key: element.dataset.key, form };
    }
    const counts = element.textContent.match(/\d+/g).map(Number);
    return element.dataset.key === "lump"
      ? { name: "core.statusbar.lump", key: "lump", attention: counts[0], count: counts[0] + counts[1], warn: element.classList.contains("statusbar__fold--attention") }
      : { name: "core.statusbar.fold", key: "fold", count: counts[0] };
  });
  return { items, bound, root };
}

/** The items of overflowLayers for the measured widths, as the drawn items name them. */
function expected(layers, room) {
  const widths = layers.map((layer) => ({ tab: layer.tab, activity: layer.activity, title: measure.layer(layer, "title"), short: measure.layer(layer, "short"), icon: measure.layer(layer, "icon") }));
  return overflowLayers({ layers: widths, room, gap: GAP, fold: measure.fold(layers.length) }).map((item) => {
    if (item.fold !== undefined) return { name: "core.statusbar.fold", key: "fold", count: item.fold.length };
    if (item.lump !== undefined) return { name: "core.statusbar.lump", key: "lump", attention: item.attention, count: item.lump.length, warn: true };
    return { name: "core.statusbar.layer", key: item.tab, form: item.form };
  });
}

/** The least room of each band of the steps, from the widest room down to 0: the rooms at which the result of the next smaller room differs. */
function bands(layers) {
  const rooms = [];
  for (let room = 4000; room >= 0; room -= 1) {
    if (room === 0 || JSON.stringify(expected(layers, room)) !== JSON.stringify(expected(layers, room - 1))) rooms.push(room);
  }
  return rooms;
}

// contract: layer-overflow-drawn.every-case
test("every case of layer-overflow-drawn.json draws the layer buttons of the bar for its room", () => {
  for (const kase of CASES.cases) {
    if (kase.returns !== undefined) {
      const { items } = drawAt(kase.layers, kase.room);
      assert.deepEqual(items.map(({ warn, ...item }) => item), kase.returns, kase.name);
      for (const item of items.filter((each) => each.name === "core.statusbar.lump")) assert.equal(item.warn, true, `${kase.name}: the lump has no warn outline`);
      continue;
    }
    // Each band of the steps: from the widest room down, the least room at which the result changes.
    const forms = new Set();
    for (const room of bands(kase.layers)) {
      const want = expected(kase.layers, room);
      assert.deepEqual(drawAt(kase.layers, room).items, want, `${kase.name} at ${room}`);
      for (const item of want) forms.add(item.form ?? item.name);
    }
    assert.deepEqual([...forms].sort(), ["core.statusbar.fold", "core.statusbar.lump", "icon", "short", "title"], kase.name);
  }
});

// A press of a fold button runs core.layers.folded with its kind (docs/spec/plugins.md#layers, Status bar overflow drawing).
test("a fold button of the bar runs core.layers.folded with its kind", () => {
  const layers = CASES.cases[2].layers;
  const room = bands(layers).find((width) => expected(layers, width).some((item) => item.name === "core.statusbar.fold" && item.key === "fold"));
  const { bound } = drawAt(layers, room);
  assert.deepEqual(bound.filter(([name]) => name === "core.statusbar.fold"), [["core.statusbar.fold", "fold", "core.layers.folded", { kind: "fold" }]]);
});
