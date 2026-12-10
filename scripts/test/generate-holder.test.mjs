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
  assert.throws(() => read(label({ look: { gap: "u-2" } })), /the holder sampleHead draws over a text only color, weight, background, border, fixed, margin and alignSelf/);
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

// A holder drawn by hand (F1987-12.06): the child keeps its look, the holder only gives its condition. The entry names the page class of
// the holder, and the page marks a condition by data-<flag>; the hand holder code of mygo and gpuikit passes the flag.
const handLabel = (holder) => label({ holder: "noticeEntry", page: "notice-center__entry", direct: undefined, ...holder });
const readHand = (child) => readSpec({ components: [child] }, DECLARATION)[0];

test("a hand holder marks its flag and its value by data attributes on the page", () => {
  const rules = writerOf("page", 1)(readHand(handLabel({ flag: "kind", value: "error", look: { color: "no" } })));
  assert.ok(rules.split("\n").some((line) => line === '.notice-center__entry[data-kind="error"] .sample-label{color:var(--no)}'), rules);
  const flagged = writerOf("page", 1)(readHand(handLabel({ flag: "shown", look: { color: "fg" } })));
  assert.ok(flagged.includes(".notice-center__entry[data-shown] .sample-label{"), flagged);
  const go = writerOf("mygo")(readHand(handLabel({ flag: "kind", value: "error", look: { color: "no" } })));
  assert.ok(go.includes("innoticeentrykinderror bool"), go);
});

test("the reader refuses a hand holder without its page class and a page class of a holder of the spec", () => {
  assert.throws(() => readHand(handLabel({ page: undefined, flag: "kind", value: "error" })), /the holder noticeEntry is no component of the spec and names no page class/);
  assert.throws(() => read(label({ page: "sample-head" })), /the holder sampleHead is a component of the spec; its page class is that of its targets/);
});

test("the hover and the focus within a holder are conditions that the page draws by pseudo-classes", () => {
  const hover = writerOf("page", 1)(readHand(handLabel({ flag: "hover", look: { color: "fg" } })));
  assert.ok(hover.includes(".notice-center__entry:hover .sample-label{color:var(--fg)"), hover);
  const focus = writerOf("page", 1)(read(label({ flag: "focus", look: { color: "fg" } })));
  assert.ok(focus.includes(".sample-head:focus-within > .sample-label{color:var(--fg)"), focus);
  const rust = writerOf("gpuikit")(readHand(handLabel({ flag: "hover", look: { color: "fg" } })));
  assert.ok(rust.includes(".when(self.innoticeentryhover, |"), rust);
});
