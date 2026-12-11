// A rule of a workbench stylesheet outside every generated block draws by hand, so the coverage counts it even when no part of the
// inventory names it as a place (F1987-27.85): the holder of the project tabs (.tabs, .tabs--project of app.css) is drawn by hand while
// the inventory names no part for it, and the count of the parts drawn by hand missed it.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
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

// The holder of the project tabs is the generated block projectTabs of menu.json since F1987-48.04, so .tabs is no loose rule.
test("the holder of the project tabs, drawn from the spec, is no loose rule of the repository (F1987-48.04)", () => {
  const css = readFileSync(fileURLToPath(new URL("../../packages/workbench/app.css", import.meta.url)), "utf8");
  assert.match(css, /generated:begin projectTabs [^\n]*\n\.tabs\{/);
  assert.ok(!unplacedRules().some((rule) => rule.selector === ".tabs"));
});

test("the selector of a loose rule is the first of its list, split outside the parentheses (F1987-27.113)", () => {
  const list = ".placed{gap:0}\n:is(.chrome, .group__head) > .more, .other{display:none}";
  const inventory = { parts: [{ name: "placed", family: "menu", spec: null, page: [{ file: "packages/workbench/app.css", symbol: ".placed" }], mygo: [], gpuikit: [] }] };
  assert.deepEqual(unplacedRules(inventory, () => list, ["packages/workbench/app.css"]).map((rule) => rule.selector), [":is(.chrome, .group__head) > .more"]);
});

test("component-coverage counts the loose hand rules in a line of its own and exits 1 while any remain (F1987-27.113)", () => {
  const script = fileURLToPath(new URL("../component-coverage.mjs", import.meta.url));
  const run = spawnSync(process.execPath, [script], { encoding: "utf8" });
  const counted = /^(\d+) loose hand rules$/m.exec(run.stdout);
  assert.ok(counted !== null, run.stdout.slice(-400));
  assert.equal(Number(counted[1]), unplacedRules().length);
  if (Number(counted[1]) > 0) assert.notEqual(run.status, 0);
});
