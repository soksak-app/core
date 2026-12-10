// The label of a plugin category comes from categoryLabels of workbench.json; a category without a label shows its name as the plugin
// declares it (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import test from "node:test";

const { CATEGORY_LABELS } = await import("../settings.js");
const { categoryLabel } = await import("../settings-plugins.js");

test("categoryLabels of workbench.json maps the plugin category terminal to 터미널", () => {
  assert.equal(CATEGORY_LABELS.terminal, "터미널");
});

test("the label of a category is its declared label, and a category without one shows its name", () => {
  assert.equal(categoryLabel("terminal"), "터미널");
  assert.equal(categoryLabel("unlabelled-category"), "unlabelled-category");
});

// The labels of categoryLabels are the labels of the plugin categories of core, the list of the case file in the same order.
// contract: plugin-categories.every-case
test("categoryLabels labels each plugin category of the case file, in the order of the case file", async () => {
  const { readFileSync } = await import("node:fs");
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/plugin-categories.json", import.meta.url), "utf8"));
  assert.deepEqual(Object.keys(CATEGORY_LABELS), cases.categories);
});
