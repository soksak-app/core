// A rule of a workbench stylesheet outside every generated block draws by hand, so the coverage counts it even when no part of the
// inventory names it as a place (F1987-27.85): the holder of the project tabs (.tabs, .tabs--project of app.css) is drawn by hand while
// the inventory names no part for it, and the count of the parts drawn by hand missed it.
import assert from "node:assert/strict";
import test from "node:test";
import { unplacedRules } from "../component-coverage.mjs";

const CSS = [
  "/* generated:begin sample by scripts/generate-components.mjs from docs/spec/components/menu.json; edit the spec, not this block */",
  ".sample{display:flex}",
  "/* generated:end sample */",
  ".placed{gap:0}",
  ".loose{display:flex;",
  "  gap:var(--u-1)}",
  ":root{--x:0px}",
].join("\n");

test("a rule outside the generated blocks that no place names is drawn by hand", () => {
  const inventory = { parts: [{ name: "placed", family: "menu", spec: null, page: [{ file: "packages/workbench/app.css", symbol: ".placed" }], mygo: [], gpuikit: [] }] };
  const rules = unplacedRules(inventory, (path) => (path === "packages/workbench/app.css" ? CSS : ""), ["packages/workbench/app.css"]);
  assert.deepEqual(rules.map((rule) => rule.selector), [".loose"]);
});

test("the holder of the project tabs is a rule drawn by hand in the repository", () => {
  const selectors = unplacedRules().map((rule) => rule.selector);
  assert.ok(selectors.includes(".tabs") && selectors.includes(".tabs--project"), selectors.join("\n"));
});
