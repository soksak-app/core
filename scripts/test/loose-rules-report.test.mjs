// The report of the loose hand rules (F1987-27.91): a row names the rule, its place, its class, the part that an override writes into and the
// draft status of that part; the repository gives each of its loose rules one class, and the report prints them and writes nothing.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { reportRow, repositoryLooseRules } from "../loose-rules.mjs";
import { unplacedRules } from "../component-coverage.mjs";

const inventory = { parts: [{ name: "sidebarTab", family: "sidebar", spec: "sidebarTab", page: [], mygo: [], gpuikit: [] }] };
const at = { file: "packages/workbench/app.css", line: 7 };

test("an override row names the inventory part of its component and the status of a generated part", () => {
  const row = reportRow({ ...at, selector: ".tab", class: "override", target: "sidebarTab" }, inventory);
  assert.deepEqual(row, { rule: ".tab", at: "packages/workbench/app.css:7", class: "override", target: "sidebarTab", status: "generated" });
});

test("a holder row names no part and is a new part; a dead row has no status", () => {
  assert.equal(reportRow({ ...at, selector: ".tabs", class: "holder", target: null }, inventory).status, "new part");
  const dead = reportRow({ ...at, selector: ".ghost", class: "dead", target: null }, inventory);
  assert.deepEqual([dead.target, dead.status], ["-", "-"]);
});

test("every loose rule of the repository has one of the four classes", () => {
  const rules = repositoryLooseRules();
  assert.equal(rules.length, unplacedRules().length);
  for (const rule of rules) assert.ok(["dead", "base", "override", "holder"].includes(rule.class), `${rule.file}:${rule.line} ${rule.selector}`);
});

test("the report prints the loose rules and their count", () => {
  const script = fileURLToPath(new URL("../loose-rules.mjs", import.meta.url));
  const run = spawnSync(process.execPath, [script, "--report"], { encoding: "utf8" });
  assert.equal(run.status, 0, run.stderr);
  assert.match(run.stdout, /\d+ loose hand rules: dead \d+, override \d+, holder \d+, base \d+/);
});
