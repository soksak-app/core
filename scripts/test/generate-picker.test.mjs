// The parts of the picker (F1987-6.31, docs/spec/host-parity.md#structure-fields): the heading of a group is a row of its map and its
// name whose start side grows by the indent for each level of its depth, as an item of the picker stands at the depth of its group.
// No test here reaches the plugin writer: the family menu has no element of the plugin binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
// A component that the reader refuses fails the test by an assertion, not by the error of the reader.
const readOk = (component) => {
  let out;
  assert.doesNotThrow(() => {
    out = read(component);
  });
  return out;
};
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A heading of a picker group: a row of the frame of no element name, indented by u-6 for each level of its depth. */
const heading = (change = {}) => ({
  name: "sampleHeading",
  family: "menu",
  summary: "a sample heading",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }, { name: "depth", kind: "depth" }],
  parts: { kind: "row", children: "children" },
  look: { align: "center", gap: "u-4", padding: ["u-3", "u-4", "u-2", "u-4"], indent: "u-6", frame: true },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-heading" } },
  ...change,
});

test("the reader takes an indent on a row of a depth parameter and refuses one without its padding or its depth", () => {
  assert.equal(readOk(heading()).look.indent, "u-6");
  assert.throws(() => read(heading({ look: { align: "center", indent: "u-6" } })), /the look indent needs a padding/);
  assert.throws(() => read(heading({ params: [{ name: "children", kind: "children" }] })), /the look indent needs a parameter of the kind depth/);
});

test("the page row of an indent takes its depth, sets --depth on its root and grows its start side", () => {
  const component = readOk(heading());
  const factory = writerOf("page")(component);
  assert.ok(factory.includes("export function sampleHeadingElement(root, { depth = 0 } = {}) {\n"), factory);
  assert.ok(factory.includes('  root.style.setProperty("--depth", String(depth));\n'), factory);
  const rules = writerOf("page", 1)(component);
  assert.ok(rules.includes("padding:var(--u-3) var(--u-4) var(--u-2) var(--u-4);padding-inline-start:calc(var(--u-4) + var(--depth) * var(--u-6))"), rules);
});

test("the mygo row of an indent takes its depth after its children and adds it to the left side at the frame factor", () => {
  const drawn = writerOf("mygo")(readOk(heading()));
  assert.ok(drawn.includes("func (s *Shell) sampleHeading(c *ui.Context, children func(), depth int) {"), drawn);
  assert.ok(drawn.includes('.Padding(s.frameLength(s.step("u-3")), s.frameLength(s.step("u-4")), s.frameLength(s.step("u-2")), '
    + 's.frameLength(s.step("u-4"))+float32(depth)*s.frameLength(s.step("u-6")))'), drawn);
});

test("the gpuikit row of an indent keeps its depth and adds it to pl", () => {
  const drawn = writerOf("gpuikit")(readOk(heading()));
  assert.ok(drawn.includes("    depth: u32,\n"), drawn);
  assert.ok(/pub fn new\(depth: u32, look: FrameLook\) -> Self \{/.test(drawn), drawn);
  assert.ok(drawn.includes('.pl(self.look.step("u-4") + self.look.step("u-6") * self.depth as f32)'), drawn);
});
