import assert from "node:assert/strict";
import test from "node:test";

import { presenceDifferences, presenceOf, sizeDifferences, sizesOf } from "../element-presence.mjs";

const box = (x, y, width, height) => ({ x, y, width, height, document: { x: 0, y: 0 } });

/**
 * A window that answers as a host does: `elements` lists the declared element names, `rects` maps `<surface or ->|<name>` to the
 * rectangles of that read in element order, and a read that holds no element at an index fails with the text of `missing`.
 */
function window({ elements, rects, sidebars = [], grid = { cards: [] }, missing = (name) => `element ${name} has no element` }) {
  return {
    request: async (method) => {
      assert.equal(method, "exposure.list");
      return { status: [], commands: [], element: elements.map((name) => ({ name, registered: true })) };
    },
    get: async (name) => ({ "core.sidebars": sidebars, "core.grid": grid })[name],
    rect: async (name, index = 0, surface) => {
      const rect = rects[`${surface ?? "-"}|${name}`]?.[index];
      if (rect === undefined) throw new Error(missing(name, index, surface));
      return rect;
    },
  };
}

const TAB = { tab: "tab-1", plugin: "layoutprobe", active: true, visible: true };
const grid = { cards: [{ id: "main", tabs: [TAB] }] };

test("an activity icon of a tab that one host does not draw is a difference", async () => {
  const drawn = { "-|core.activity.tab": [box(10, 4, 12, 12)], "-|core.card.tab": [box(0, 0, 80, 28)] };
  const byApp = {
    wailsv3: await presenceOf(window({ elements: ["core.activity.tab", "core.card.tab"], rects: drawn, grid })),
    mygo: await presenceOf(window({ elements: ["core.activity.tab", "core.card.tab"], rects: drawn, grid })),
    gpuikit: await presenceOf(window({ elements: ["core.activity.tab", "core.card.tab"],
      rects: { "-|core.card.tab": [box(0, 0, 80, 28)] }, grid })),
  };
  assert.deepEqual(byApp.gpuikit, { "core.activity.tab": "absent", "core.card.tab": "drawn" });
  assert.deepEqual(presenceDifferences(byApp), ["core.activity.tab: drawn on wailsv3, mygo; absent on gpuikit"]);
});

test("an element without an area and an element that a host does not hold are both absent", async () => {
  const byApp = {
    tauriv2: await presenceOf(window({ elements: ["core.home.add"], rects: { "-|core.home.add": [box(0, 0, 0, 0)] } })),
    gpuikit: await presenceOf(window({ elements: ["core.home.add"], rects: {} })),
  };
  assert.deepEqual(byApp, { tauriv2: { "core.home.add": "absent" }, gpuikit: { "core.home.add": "absent" } });
  assert.deepEqual(presenceDifferences(byApp), []);
});

test("an element of a section that one host answers only for the section surface is drawn on both", async () => {
  const sidebars = [{ sidebar: "window-left", sections: [{ id: "files.tree", surfaceId: "section/files.tree/w1", mounted: true }] }];
  const tree = [box(4, 40, 200, 22), box(4, 62, 200, 22)];
  const surfaceOnly = (name, index, surface) => surface === undefined ? `element ${name} is not registered`
    : `surface ${surface} has not registered element ${name}`;
  const byApp = {
    gpuikit: await presenceOf(window({ elements: ["files.tree.row"], rects: { "-|files.tree.row": tree }, sidebars })),
    wailsv3: await presenceOf(window({ elements: ["files.tree.row"], rects: { "section/files.tree/w1|files.tree.row": tree },
      sidebars, missing: surfaceOnly })),
  };
  assert.deepEqual(byApp, { gpuikit: { "files.tree.row": "drawn" }, wailsv3: { "files.tree.row": "drawn" } });
  assert.deepEqual(presenceDifferences(byApp), []);
});

test("a read that fails for another reason than a missing element ends the reading", async () => {
  const s = window({ elements: ["core.brand"], rects: {}, missing: () => "the main page ended" });
  await assert.rejects(presenceOf(s), /the main page ended/);
});

/** A snapshot whose core group holds `entries`, each `[name, [[text, width, height], ...]]` in element order. */
function snapshot(entries) {
  const element = entries.map(([name, items]) => ({ name, items: items.map(([text, width, height], index) => ({
    index, role: null, text, rect: { x: 0, y: 0, width, height }, fontSize: 12, fontWeight: 400 })) }));
  return { groups: [{ owner: "host", status: [], commands: [], element: [] }, { owner: "core", status: [], commands: [], element }] };
}

test("two hosts that draw the same text of an element in widths 32.6 and 36 differ in size", () => {
  const byApp = {
    tauriv2: sizesOf(snapshot([["core.status.item", [["카드 1", 32.6, 16]]]])),
    gpuikit: sizesOf(snapshot([["core.status.item", [["카드 1", 36, 16]]]])),
  };
  assert.deepEqual(sizeDifferences(byApp),
    ["core.status.item \"카드 1\": width tauriv2 32.6, gpuikit 36; height tauriv2 16, gpuikit 16"]);
});

test("widths 32.6 and 33.2 of the same text are within the tolerance", () => {
  const byApp = {
    tauriv2: sizesOf(snapshot([["core.status.item", [["카드 1", 32.6, 16]]]])),
    gpuikit: sizesOf(snapshot([["core.status.item", [["카드 1", 33.2, 16.8]]]])),
  };
  assert.deepEqual(sizeDifferences(byApp), []);
});

test("an element whose text differs between hosts or that one host does not draw is not compared", () => {
  const byApp = {
    tauriv2: sizesOf(snapshot([["core.path", [["/r8-tauriv2/a", 90, 16]]], ["core.home", [["홈", 9.52, 16]]],
      ["core.icon", [["", 12, 12]]]])),
    gpuikit: sizesOf(snapshot([["core.path", [["/r8-gpuikit/a", 84, 16]]], ["core.icon", [["", 20, 20]]]])),
  };
  assert.deepEqual(sizeDifferences(byApp), []);
});

test("the second element of a name with the same text is compared with the second one of the other host", () => {
  const byApp = {
    wailsv3: sizesOf(snapshot([["core.tab", [["a", 40, 20], ["b", 30, 20], ["a", 40, 20]]]])),
    gpuikit: sizesOf(snapshot([["core.tab", [["a", 40, 20], ["a", 44, 20]]]])),
  };
  assert.deepEqual(sizeDifferences(byApp), ["core.tab \"a\" #2: width wailsv3 40, gpuikit 44; height wailsv3 20, gpuikit 20"]);
});
