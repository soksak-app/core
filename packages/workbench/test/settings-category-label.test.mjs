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
test("categoryLabels labels each plugin category of the case file, in the order of the case file", async () => {
  const { readFileSync } = await import("node:fs");
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/plugin-categories.json", import.meta.url), "utf8"));
  assert.deepEqual(Object.keys(CATEGORY_LABELS), cases.categories);
});

// Every copy of workbench.json that a host embeds declares the same categoryLabels as the workbench declaration, so each copy labels the
// plugin categories of the case file in the same order.
test("every copy of workbench.json declares the categoryLabels of the case file in the same order", async () => {
  const { readFileSync } = await import("node:fs");
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/plugin-categories.json", import.meta.url), "utf8"));
  const copies = ["../workbench.json", "../../host/go/src/workbench.json", "../../host/rust/src/workbench.json", "../../sok/go/src/workbench.json", "../../workbench-mygo/src/workbench.json"];
  for (const copy of copies) {
    const declared = JSON.parse(readFileSync(new URL(copy, import.meta.url), "utf8")).categoryLabels;
    assert.deepEqual(Object.keys(declared), cases.categories, `${copy} declares the categories in another order`);
  }
});
