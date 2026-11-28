// The chips of Browse follow the order of categoryLabels in workbench.json, which declares the ten plugin categories in the order of the
// design (docs/spec/settings.md#browse): agent, terminal, edit, web, git, lang, data, side, theme, tool.
import assert from "node:assert/strict";
import test from "node:test";

const { CATEGORY_LABELS } = await import("../settings.js");
const { BROWSE_CATEGORIES } = await import("../settings-state.js");

const DESIGN_ORDER = ["agent", "terminal", "edit", "web", "git", "lang", "data", "side", "theme", "tool"];

test("categoryLabels of workbench.json lists the ten plugin categories in the order of the design", () => {
  assert.deepEqual(Object.keys(CATEGORY_LABELS), DESIGN_ORDER);
});

test("the chips of Browse are 전체 followed by the categories in the order of categoryLabels", () => {
  assert.deepEqual(BROWSE_CATEGORIES, ["all", ...Object.keys(CATEGORY_LABELS)]);
});
