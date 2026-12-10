// The apply of a class of the loose hand rules (F1987-27.101): node scripts/loose-rules.mjs --apply <class> does the work for the whole
// class at once and the oracle decides whether it may write: what the page draws must stay the same on every element of the recorded
// page cases. The class dead removes the rules that no element can match. A rule that was read dead while an element of the page cases
// matches it changes what the page draws: it stays, and the apply names the element, the property and both values.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { classifyRules, planDead, repositoryLooseRules, sheetSelectors, withoutRules } from "../loose-rules.mjs";

const SHEET = "packages/workbench/app.css";
const CSS = [".live{color:red}", ".dead-one{display:flex;", "  gap:1px}", "/* a comment */", ".dead-one:hover{color:blue}", ".kept{gap:0}"].join("\n");
const rule = (selector, line, body) => ({ file: SHEET, line, selector, head: selector, body, class: "dead", target: null, subject: null, selectors: [selector] });

test("withoutRules removes each rule from its first line to the line that closes it and keeps the rest", () => {
  assert.equal(withoutRules(CSS, [2]), [".live{color:red}", "/* a comment */", ".dead-one:hover{color:blue}", ".kept{gap:0}"].join("\n"));
  assert.equal(withoutRules(CSS, [2, 5]), [".live{color:red}", "/* a comment */", ".kept{gap:0}"].join("\n"));
  assert.equal(withoutRules(CSS, []), CSS);
});

test("the plan of the class dead removes the dead rules when what the page draws stays the same", () => {
  // The record holds every selector of the stylesheet before and after: an element that matches nothing is no element of it.
  const record = { selectors: [".live", ".dead-one", ".dead-one:hover", ".kept"], classes: ["live"], contexts: [["div.live < body < html", { rest: [0] }]] };
  const plan = planDead([rule(".dead-one", 2, "display:flex; gap:1px"), rule(".dead-one:hover", 5, "color:blue")], [{ path: SHEET, text: CSS }], record);
  assert.deepEqual(plan.found, []);
  assert.deepEqual(plan.removed.map((each) => each.selector), [".dead-one", ".dead-one:hover"]);
  assert.equal(plan.files[0].text, [".live{color:red}", "/* a comment */", ".kept{gap:0}"].join("\n"));
});

test("a rule read dead that an element of the page cases matches stays: the oracle names what its leaving would draw", () => {
  // The element carries the class although no page code names it: the rule is not dead.
  const record = {
    selectors: [".live", ".dead-one", ".dead-one:hover", ".kept"],
    classes: ["live", "dead-one"],
    contexts: [["div.dead-one < body < html", { rest: [1] }], ["div.live < body < html", { rest: [0] }]],
  };
  const plan = planDead([rule(".dead-one", 2, "display:flex; gap:1px")], [{ path: SHEET, text: CSS }], record);
  assert.deepEqual(plan.removed, []);
  assert.deepEqual(plan.found.map(({ element, property, before, after }) => ({ element, property, before, after })), [
    { element: "div.dead-one < body < html", property: "display", before: "flex", after: null },
    { element: "div.dead-one < body < html", property: "gap", before: "1px", after: null },
  ]);
  assert.equal(plan.files[0].text, CSS);
});

test("a rule whose :has() names a class that no element carries is dead: nothing can match it", () => {
  const world = { code: "row.className = \"set-row\";", generated: new Map(), carried: new Set(["set-row"]), creators: () => [], parts: [], hand: null };
  const [has, not] = classifyRules([{ file: SHEET, line: 1, selector: ".set-row:has(.set-reset)", head: ".set-row:has(.set-reset)", body: "gap:0" }, { file: SHEET, line: 2, selector: ".set-row:not(.set-reset)", head: ".set-row:not(.set-reset)", body: "gap:0" }], world);
  assert.equal(has.class, "dead");
  assert.equal(not.class, "holder");
});

test("--apply dead without a record refuses, and with one it plans and writes nothing when --dry is given", () => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-loose-rules-"));
  try {
    const script = fileURLToPath(new URL("../loose-rules.mjs", import.meta.url));
    const refused = spawnSync(process.execPath, [script, "--apply", "dead", "--dry", join(folder, "none.json")], { encoding: "utf8" });
    assert.equal(refused.status, 2);
    // A record of every selector of the stylesheets and of no element: it holds the matches of no element, which is what the oracle reads.
    const record = join(folder, "record.json");
    writeFileSync(record, JSON.stringify({ selectors: sheetSelectors(), classes: [], contexts: [] }));
    const dry = spawnSync(process.execPath, [script, "--apply", "dead", "--dry", record], { encoding: "utf8" });
    assert.equal(dry.status, 0, dry.stderr);
    // Every rule that leaves is named with its place, and the count of the plan is the count of the dead rules of the repository;
    // the apply of 27.103 removed the twelve that were dead, so the plan of the repository is empty now.
    const leaving = dry.stdout.split("\n").filter((line) => /^\S+\s+packages\/workbench\/[^:]+:\d+$/.test(line));
    const dead = repositoryLooseRules({ selectors: sheetSelectors(), classes: [], contexts: [] }).rules.filter((rule) => rule.class === "dead");
    assert.deepEqual(leaving, dead.map((rule) => `${rule.selector}  ${rule.file}:${rule.line}`));
    assert.match(dry.stdout, /the page draws the same: \d+ rules leave\n--dry: nothing is written/);
    const unknown = spawnSync(process.execPath, [script, "--apply", "gone"], { encoding: "utf8" });
    assert.equal(unknown.status, 2);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
