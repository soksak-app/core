// Holder rules (F1987-12, docs/spec/host-parity.md#components-from-one-spec): a look that a holder draws over a part it holds, as
// .holder[data-active] > .part {color} on the page. The spec names the holder and its condition on the held part; every host reads the
// same entry: the page from its CSS context, mygo and gpuikit from a flag that the holder sets.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A head that is active while its flag active is set. */
const head = () => ({
  name: "sampleHead",
  family: "debug",
  summary: "a sample head",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }, { name: "active", kind: "flag" }],
  parts: { kind: "text", text: "text" },
  look: { size: "size-base", color: "fg" },
  states: [{ state: "active", look: {} }],
  behaviors: [],
  targets: { page: { class: "sample-head" } },
});

/** A label that its head draws strong while the head is active. */
const label = (holder = {}) => ({
  name: "sampleLabel",
  family: "debug",
  summary: "a sample label",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { size: "size-base", color: "fg2" },
  states: [],
  holders: [{ holder: "sampleHead", flag: "active", direct: true, look: { color: "fg", weight: "weight-strong" }, ...holder }],
  behaviors: [],
  targets: { page: { class: "sample-label" } },
});

const read = (child = label()) => readSpec({ components: [head(), child] }, DECLARATION)[1];

test("the reader takes a holder of the spec and refuses a holder or a condition it does not know", () => {
  assert.doesNotThrow(() => read());
  assert.throws(() => read(label({ holder: "nothing" })), /the holder nothing is no component of the spec/);
  assert.throws(() => read(label({ flag: "open" })), /the holder sampleHead has no flag or choice open/);
  assert.throws(() => read(label({ look: { gap: "u-2" } })), /the holder sampleHead draws only color, weight, background and border/);
});

test("the page draws the look under the holder in its condition, and the factory takes no flag of it", () => {
  const component = read();
  const rules = writerOf("page", 1)(component);
  const rule = rules.split("\n").find((line) => line.startsWith(".sample-head[data-active] > .sample-label{"));
  assert.ok(rule !== undefined, rules);
  assert.ok(rule.includes("color:var(--fg)"), rule);
  assert.ok(rule.includes("font-weight:var(--weight-strong)") || rule.includes("font-weight:600"), rule);
  const factory = writerOf("page", 0)(component);
  assert.ok(!factory.includes("insampleheadactive"), factory);
});

test("a holder without a condition and not direct holds every descendant", () => {
  const rules = writerOf("page", 1)(read(label({ flag: undefined, direct: undefined })));
  assert.ok(rules.split("\n").some((line) => line.startsWith(".sample-head .sample-label{")), rules);
});

test("mygo takes the flag that the holder sets and draws the look while it is set", () => {
  const go = writerOf("mygo")(read());
  assert.ok(/func \(s \*Shell\) sampleLabel\(c \*ui\.Context, [^)]*insampleheadactive bool/.test(go), go);
  assert.ok(go.includes("if insampleheadactive {"), go);
});

test("gpuikit takes the flag that the holder sets and draws the look in when", () => {
  const rust = writerOf("gpuikit")(read());
  assert.ok(rust.includes("insampleheadactive: bool"), rust);
  assert.ok(rust.includes(".when(self.insampleheadactive, |"), rust);
});
