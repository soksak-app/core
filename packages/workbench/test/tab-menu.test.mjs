import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { tabMenuItems } from "../tab-menu.js";

const itemSpec = JSON.parse(readFileSync(new URL("../../../docs/spec/components/menu.json", import.meta.url), "utf8")).components
  .find(({ name }) => name === "pickerItem");

// The picker item is the generated component used by both the memory action and the layer action.
test("the menu item labels and element names belong to the component spec", () => {
  assert.equal(itemSpec.family, "menu");
  assert.equal(itemSpec.name, "pickerItem");
  assert.equal(itemSpec.role, "button");
  assert.equal(tabMenuItems("t1", ["shown"], ["tab"])[0].expose, "core.tab.menu-keep");
  assert.equal(tabMenuItems("t1", ["shown", "undeclared"], ["layer"])[0].expose, "core.tab.menu-layer");
});

// The layer item is independent of whether the tab can be unloaded.
test("a declared layer presentation adds a layer action", () => {
  assert.deepEqual(tabMenuItems("t1", ["shown", "undeclared"], ["layer"]), [
    { key: "layer", expose: "core.tab.menu-layer", name: "레이어로", mark: "", svg: "", active: false,
      command: "core.layer.place", params: { tab: "t1" } },
  ]);
  assert.deepEqual(tabMenuItems("t1", ["shown"], ["tab", "layer"]).map(({ key }) => key), ["keep", "layer"]);
  assert.deepEqual(tabMenuItems("t1", ["shown"], ["tab"]), [
    { key: "keep", expose: "core.tab.menu-keep", name: "메모리에 유지", mark: "", svg: "", active: false,
      command: "core.tab.keep", params: { tab: "t1", keep: true } },
  ]);
});


test("the keep item toggles the mark kept and shows the current mark", () => {
  const [kept] = tabMenuItems("t1", ["recent", "kept"], ["tab"]);
  assert.equal(kept.active, true);
  assert.deepEqual(kept.params, { tab: "t1", keep: false });
});

test("a tab with no available action has no menu items", () => {
  assert.deepEqual(tabMenuItems("t1", ["shown", "undeclared"], ["tab"]), []);
  assert.deepEqual(tabMenuItems("t1", ["background"], []), []);
});
