// The workbench verifies the plane only while the window draws it (docs/spec/hosts.md#application-log): a plane exists and neither the
// project home nor the settings tab stands in front of it. While the settings tab is in front, the window draws no surface
// (docs/spec/settings.md#opening-and-closing), so a verification would compare surfaces that the window does not draw.
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM('<header></header><div id="plane"></div>');
globalThis.window = dom.window;
globalThis.document = dom.window.document;
const { planeDrawn } = await import("../page-layout.js");

test("the window draws its plane only while a plane stands in front", () => {
  const grid = {};
  assert.equal(planeDrawn({ grid, home: false, settingsFront: false }), true, "the work screen in front draws its plane");
  assert.equal(planeDrawn({ grid: null, home: false, settingsFront: false }), false, "a window without a plane draws none");
  assert.equal(planeDrawn({ grid, home: true, settingsFront: false }), false, "the project home in front draws no plane");
  assert.equal(planeDrawn({ grid, home: false, settingsFront: true }), false, "the settings tab in front draws no plane");
});
