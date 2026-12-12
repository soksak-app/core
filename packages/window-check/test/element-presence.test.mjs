import assert from "node:assert/strict";
import test from "node:test";

import { presenceDifferences, presenceOf } from "../element-presence.mjs";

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
