// Verifies the named exemptions of the workbenches: the lists of an item of a workbench and the rules that end them
// (docs/spec/host-parity.md#workbench-conformance, rule 5).
import assert from "node:assert/strict";
import test from "node:test";
import { auditExemptions, workbenchExemptions } from "../workbench-exemptions.mjs";

const ROWS = [
  { name: "web", packages: ["packages/web", "packages/web-layout"], language: "JavaScript", applications: ["web"] },
  { name: "bench", packages: ["packages/bench"], language: "Rust", applications: ["bench"] },
];
const states = { " ": "", "~": " Remains: the gaps.", o: " Done: the gaps.", "-": " Closed: replaced by F2.", "!": " Held: the gaps. Cause: a release. Retry when: the release is published." };
const item = (state, text) => workbenchExemptions([{ file: "docs/features.md", text: `- [${state}] F1 — ${text}${states[state]}` }], ROWS);

test("an item of a workbench names a package of its row in a code span and lists its gaps under each label", () => {
  assert.deepEqual(item(" ", "The gaps of `packages/bench`: Cases: `area.one`, `area.two`. Names: `core.x`. Host calls: `linkOpen`, `logQuery`. View calls: `tab.title`, `page.done`. Events: `host theme`. Requests: `surface.window`. Listeners: `components.rs Card::render`. Case reads: `a.json`. Mentions: `src/a.rs web`. Runtime: `case.one`, `schema core.x`."), [
    { file: "docs/features.md", item: "F1", open: true, workbench: "bench", lists: {
      cases: ["area.one", "area.two"], names: ["core.x"], hostCalls: ["linkOpen", "logQuery"], viewCalls: ["tab.title", "page.done"], events: ["host theme"],
      requests: ["surface.window"], listeners: ["components.rs Card::render"], caseReads: ["a.json"], mentions: ["src/a.rs web"], runtime: ["case.one", "schema core.x"],
    } },
  ]);
  assert.deepEqual(item(" ", "The second package `packages/web-layout`. Names: `core.y`.").map(({ workbench }) => workbench), ["web"]);
  assert.deepEqual(item(" ", "The bench of packages/bench. Names: `core.x`."), [], "a package outside a code span names no workbench");
  assert.deepEqual(item(" ", "`packages/bench` has no list."), []);
  assert.deepEqual(item("~", "`packages/bench`. Names: `core.x`.").map(({ open }) => open), [true]);
  assert.deepEqual(item("!", "`packages/bench`. Names: `core.x`.").map(({ open }) => open), [true]);
  assert.deepEqual(item("o", "`packages/bench`. Names: `core.x`.").map(({ open }) => open), [false]);
  assert.deepEqual(item("-", "`packages/bench`. Names: `core.x`.").map(({ open }) => open), [false]);
});

test("a checklist that the reader refuses is an error", () => {
  assert.throws(() => workbenchExemptions([{ file: "docs/features.md", text: "- [~] F1 — `packages/bench`. Names: `core.x`." }], ROWS),
    /docs\/features.md:1: active checklist item F1 states no remaining work with `Remains:`/);
});

test("a gap that no open item lists, a listed id that is no gap and a closed item that lists a gap fail and name their file", () => {
  const gaps = new Map([["core.x", "packages/bench"], ["core.y", "packages/bench"]]);
  const judge = (exemptions) => auditExemptions({ workbench: "bench", key: "names", what: "the declared name", gaps, exemptions });
  assert.deepEqual(judge(item(" ", "`packages/bench`. Names: `core.x`, `core.y`.")), []);
  assert.deepEqual(judge(item(" ", "`packages/bench`. Names: `core.x`.")), [
    "packages/bench: bench is missing the declared name core.y, and no open item of bench lists it under Names:",
  ]);
  assert.deepEqual(judge(item(" ", "`packages/bench`. Names: `core.x`, `core.y`, `core.z`.")), [
    "docs/features.md: F1 lists the declared name core.z under Names:, and bench is not missing it",
  ]);
  assert.deepEqual(judge(item("o", "`packages/bench`. Names: `core.x`, `core.y`.")), [
    "docs/features.md: F1 is closed, and bench is still missing the declared name core.x that it lists",
    "docs/features.md: F1 is closed, and bench is still missing the declared name core.y that it lists",
    "packages/bench: bench is missing the declared name core.x, and no open item of bench lists it under Names:",
    "packages/bench: bench is missing the declared name core.y, and no open item of bench lists it under Names:",
  ]);
  assert.deepEqual(auditExemptions({ workbench: "bench", key: "names", what: "the declared name", gaps: new Map(), exemptions: item("o", "`packages/bench`. Names: `core.x`.") }), []);
});

test("a list of another workbench or of another label exempts nothing, and a listed id is compared in its normal form", () => {
  const gaps = new Map([["link_open", "packages/bench/src/host_calls.rs"]]);
  const judge = (exemptions) => auditExemptions({ workbench: "bench", key: "hostCalls", what: "the host call", gaps, exemptions, normalize: (id) => id.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`) });
  assert.deepEqual(judge(item(" ", "`packages/bench`. Host calls: `linkOpen`.")), []);
  const unlisted = ["packages/bench/src/host_calls.rs: bench is missing the host call link_open, and no open item of bench lists it under Host calls:"];
  assert.deepEqual(judge(item(" ", "`packages/web`. Host calls: `linkOpen`.")), unlisted);
  assert.deepEqual(judge(item(" ", "`packages/bench`. Names: `linkOpen`.")), unlisted);
});
