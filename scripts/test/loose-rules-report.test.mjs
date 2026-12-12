// The report of the loose hand rules (F1987-27.91): a row names the rule, its place, its class, the part it moves into and the draft
// status of the move, A, B or C as scripts/spec-from-page.mjs sorts a draft, with what a move that is not A waits for. The repository
// gives each of its loose rules one class and one status, and the report prints them and writes nothing.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { RECORD, classOfSelector, componentOf, reportRow, repositoryLooseRules, worldOf } from "../loose-rules.mjs";

const worldParts = () => worldOf().parts;
import { unplacedRules } from "../component-coverage.mjs";

// The component an override moves into: a row with a children parameter, a hover state and a fill modifier, of the page class tab,
// as the reader of the generator reads a component and as a spec file writes it.
const component = {
  name: "sidebarTab", family: "sidebar", summary: "the tab of a sidebar", element: null, role: null, params: [{ name: "children", kind: "children" }, { name: "fill", kind: "flag" }],
  parts: { kind: "row", children: "children" }, look: {}, states: [{ state: "hover", look: { background: "bg4" } }], modifiers: [{ modifier: "fill", look: { background: "acc-soft" } }], behaviors: [], targets: { page: { class: "tab" } },
};
const world = {
  componentOf: () => component,
  rawOf: () => component,
  handDraftOf: (name) => (name === "groupCard" ? { group: "C", missing: ["look field for align-items"] } : null),
  classDraftOf: (cls) => (cls === "tabs" ? { group: "A", missing: [] } : { group: "C", missing: ["look field for align-self"] }),
};
const ruleOf = (head, body, klass, extra = {}) => {
  const selectors = head.split(",").map((selector) => selector.trim());
  return { file: "packages/workbench/app.css", line: 7, selector: selectors[0], head, body, class: klass, target: null, subject: null, selectors, ...extra };
};

test("an override row gives the draft status of its declarations in the look of its component", () => {
  const row = (head, body) => reportRow(ruleOf(head, body, "override", { target: "sidebarTab" }), world);
  assert.deepEqual(row(".tab", "gap:var(--u-1)"), { rule: ".tab", at: "packages/workbench/app.css:7", class: "override", target: "sidebarTab", status: "A", missing: "" });
  const lacks = row(".tab", "align-items:stretch");
  assert.deepEqual([lacks.status, lacks.missing], ["C", "look field for align-items"]);
  // A field the reader of the generator refuses waits for a generator key: a level needs a place or a stage.
  assert.deepEqual([row(".tab", "z-index:4").status, row(".tab", "z-index:4").missing], ["C", "generator refuses: the look level needs place or stage, as only a placed or staged part has an order"]);
  // A rule of a state the component has is the look of that state; one of a state it lacks waits for its flag.
  assert.equal(row(".tab:hover", "background:var(--bg)").status, "A");
  assert.equal(row(".tab:focus-visible", "outline:0").status, "B");
  // A rule under a holder or a context is a todo of its own.
  assert.equal(row("body[data-screen=home] .tab", "gap:0").status, "C");
});

test("a holder row gives the draft status of its part, or of its class when the part does not exist", () => {
  assert.deepEqual(reportRow(ruleOf(".tabs", "display:flex", "holder", { target: null, subject: "tabs" }), world), { rule: ".tabs", at: "packages/workbench/app.css:7", class: "holder", target: "new part .tabs", status: "A", missing: "" });
  const group = reportRow(ruleOf(".group[hidden]", "display:none", "holder", { target: "groupCard", subject: "group" }), world);
  assert.deepEqual([group.target, group.status, group.missing], ["groupCard", "C", "look field for align-items"]);
  const dead = reportRow(ruleOf(".ghost", "color:red", "dead"), world);
  assert.deepEqual([dead.target, dead.status, dead.missing], ["-", "-", ""]);
  assert.deepEqual(reportRow(ruleOf("button:focus-visible", "outline:0", "base"), world).status, "base");
});

test("every loose rule of the repository has one of the four classes and a draft status", () => {
  // A record of no element: with the page code alone the classes no code names are dead.
  const { rules } = repositoryLooseRules({ selectors: [], classes: [], contexts: [] });
  assert.equal(rules.length, unplacedRules().length);
  for (const rule of rules) {
    assert.ok(["dead", "override", "holder", "base"].includes(rule.class), `${rule.file}:${rule.line} ${rule.selector}`);
    assert.ok(["A", "B", "C", "-", "base", "no draft"].includes(reportRow(rule).status), `${rule.file}:${rule.line} ${rule.selector}`);
  }
  // What each class names: an override a component of the spec, a holder of a part a part of the inventory, a holder of a new part
  // its class, and a holder a class for the draft of that part.
  for (const rule of rules) {
    if (rule.class === "override") assert.ok(componentOf(rule.target) !== undefined, `${rule.selector}: ${rule.target}`);
    if (rule.class === "holder" && rule.target !== null) assert.ok(worldParts().some((part) => part.name === rule.target), `${rule.selector}: ${rule.target}`);
    if (rule.class === "holder" && rule.target === null) assert.equal(typeof rule.subject, "string", rule.selector);
  }
  const bySelector = new Map(rules.map((rule) => [rule.selector, rule]));
  assert.equal(bySelector.has(".tabs"), false);
  assert.match(readFileSync(new URL("../../packages/workbench/app.css", import.meta.url), "utf8"), /generated:begin projectTabs[^\n]*\n\.tabs\{[^}]*\}\n:root\[data-frame-text\] \.tabs\{zoom:var\(--frame-text\)\}/);
  // The twelve dead rules of the repository left with the apply of 27.103 (.text-field, .sr-only among them).
  assert.equal(rules.filter((rule) => rule.class === "dead").length, 0);
  // The project tab close button is drawn by the generated blocks on the integrate tip, so no loose rule names bar-tab__x any more.
  assert.equal(rules.some((rule) => rule.selector.includes("bar-tab__x")), false);
});

test("the report prints the loose rules, their classes and their draft statuses and writes nothing", () => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-loose-rules-"));
  try {
    const record = join(folder, "record.json");
    writeFileSync(record, JSON.stringify({ selectors: [], classes: [], contexts: [] }));
    const script = fileURLToPath(new URL("../loose-rules.mjs", import.meta.url));
    const run = spawnSync(process.execPath, [script, "--report"], { encoding: "utf8", env: { ...process.env, SOK_LOOSE_RULES_RECORD: record } });
    assert.equal(run.status, 0, run.stderr);
    assert.match(run.stdout, /\d+ loose hand rules: dead \d+, override \d+, holder \d+, base \d+; drafts: A \d+, B \d+, C \d+/);
    // Without a record the report refuses: the classes the page cases carry would be guessed.
    const refused = spawnSync(process.execPath, [script, "--report", join(folder, "none.json")], { encoding: "utf8" });
    assert.equal(refused.status, 2);
    assert.match(refused.stderr, /run node scripts\/loose-rules\.mjs --record/);
    assert.equal(RECORD.endsWith("build/loose-rules/page-dom.json"), true);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

// A contextual rule (a descendant or child of a generated class) draws a look of the part of that class, so it is an override of
// that part, not a holder that needs a part of its own (F1987-27.113).
test("a contextual rule under a generated class is an override of that class's component", () => {
  const world = { code: "", generated: new Map([["card", "cardFrame"]]), carried: new Set(["card", "side"]), creators: () => [], parts: [], hand: null };
  const contextual = classOfSelector(".card > .side", world);
  assert.deepEqual([contextual.class, contextual.target], ["override", "cardFrame"]);
  // Without a generated ancestor the rule stays a holder of its own subject.
  const alone = classOfSelector(".side .inner", { ...world, carried: new Set(["side", "inner"]), generated: new Map() });
  assert.equal(alone.class, "holder");
});
