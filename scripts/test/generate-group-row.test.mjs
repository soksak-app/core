// A group row of no element name (F1987-8.21, docs/spec/host-parity.md#components-from-one-spec): a frame that holds parts of other
// elements, as the frame of the two group split buttons of a card head, is a group of the element tree labelled by a text parameter in
// each host, with no element name of its own.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A framed group row of the family card of no element name, labelled by label. */
const sampleGroup = (change = {}) => ({
  name: "sampleGroup",
  family: "card",
  summary: "a sample frame of two buttons",
  element: null,
  role: "group",
  params: [{ name: "label", kind: "text" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children", label: "label" },
  look: { align: "center", gap: "card-acts-gap", padding: ["card-group-frame-pad", "card-group-frame-pad", "card-group-frame-pad", "card-group-frame-pad"],
    radius: "card-group-frame-radius", border: { sides: ["top", "right", "bottom", "left"], color: "edge" }, fixed: true },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-group" } },
  ...change,
});

test("a group row of no element name is a labelled group in each host", () => {
  const [component] = readOne(sampleGroup());
  const page = writerOf("page")(component);
  // An empty label names no group, as a section of no title names no box.
  assert.match(page, /export function sampleGroupElement\(root, \{ label = "" \} = \{\}\) \{/);
  assert.match(page, /if \(label !== ""\) \{\n {4}root\.setAttribute\("role", "group"\);\n {4}root\.setAttribute\("aria-label", label\);\n {2}\}/);
  const mygo = writerOf("mygo")(component);
  assert.match(mygo, /func \(s \*Shell\) sampleGroup\(c \*ui\.Context, label string, children func\(\)\) \{/);
  assert.match(mygo, /ui\.Row\(c\)[^\n]*\.Role\(ui\.RoleGroup\)\.Label\(label\)\.Children\(children\)/);
  const gpuikit = writerOf("gpuikit")(component);
  assert.match(gpuikit, /label: SharedString,/);
  assert.match(gpuikit, /let id = ElementId::Name\(self\.key\.unwrap_or_else\(\|\| self\.label\.clone\(\)\)\);/);
  assert.match(gpuikit, /crate::components::accessible\(div\(\)\.id\(id\), "group", self\.label\.clone\(\)\)/);
});

test("the reader refuses a group row of no label and a label on a row of no group or list", () => {
  assert.throws(() => readOne(sampleGroup({ params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" } })),
    /a group row of no element name needs a label/);
  assert.throws(() => readOne(sampleGroup({ role: null })), /a row of a label needs the role group or list/);
});
