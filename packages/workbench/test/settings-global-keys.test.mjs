// The global keys are the keys of the setting items with scope "global" in settingsPages; workbench.json holds no list of them, and a
// declaration with the list settings.global is refused with an error that names the file (docs/spec/settings.md#values).
import assert from "node:assert/strict";
import { test } from "node:test";
import declaration from "../workbench.json" with { type: "json" };
import { GLOBAL, globalKeysOf } from "../settings-global.js";

const scopedKeys = (pages) => pages.flatMap((page) => page.sections.flatMap((section) => section.items.filter((item) => item.scope === "global").map((item) => item.key)));

test("the global keys are the keys of the items with scope global, in page order, and workbench.json lists none", () => {
  assert.equal(Object.hasOwn(declaration.settings, "global"), false);
  assert.deepEqual(GLOBAL, scopedKeys(declaration.settingsPages));
  assert.ok(GLOBAL.length > 0);
});

test("an item with scope global is a global key without a list naming it", () => {
  const item = { component: "Toggle", key: "probe", label: "Probe", default: true, scope: "global" };
  const pages = [{ id: "probe", label: "Probe", description: "Probe.", sections: [{ id: "main", label: "Main", items: [item] }] }];
  assert.deepEqual(globalKeysOf({ settings: {}, settingsPages: pages }), ["probe"]);
});

test("a declaration with the list settings.global is refused with an error that names workbench.json", () => {
  assert.throws(() => globalKeysOf({ settings: { global: ["textSize"] }, settingsPages: declaration.settingsPages }),
    { message: "workbench.json: settings.global is not read; the global keys are the items with scope global in settingsPages" });
});
