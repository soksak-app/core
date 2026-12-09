// A list (F1987-17.03, docs/spec/host-parity.md#components-from-one-spec): a row of no element name of the role list, named by a text
// parameter, as the box of the status rows of the settings (.integ-list of the design) and the side list of a sidebar group; the page
// states the role and the label and resets the marks and the indent of a list, mygo gives the column ui.RoleList and the label, and
// gpuikit makes the div accessible as a list. The test reads the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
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
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A list of no element name, labelled by label. */
const list = (change = {}) => ({
  name: "sampleList",
  family: "settings",
  summary: "a sample list",
  element: null,
  role: "list",
  params: [{ name: "label", kind: "text" }, { name: "items", kind: "children" }],
  parts: { kind: "row", children: "items", label: "label" },
  look: { direction: "column" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-list" } },
  ...change,
});

test("the reader takes a list of no element name with a label, and refuses a list without a label or of an element", () => {
  assert.equal(read(list()).role, "list");
  assert.throws(() => read(list({ parts: { kind: "row", children: "items" } })), /a list needs a label/);
  assert.throws(() => read(list({ element: "name", params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "items", kind: "children" }] })),
    /a row of an element needs the role group, listbox, listitem, status, row, tablist or dialog/);
});

test("every host names the list: role and aria-label with no marks on the page, ui.RoleList in mygo, an accessible list in gpuikit", () => {
  const component = read(list());
  const factory = writerOf("page", 0)(component);
  // A list of an empty label is no list, as a section of no title names no box.
  assert.match(factory, /export function sampleListElement\(root, \{ label = "" \} = \{\}\)/);
  assert.match(factory, /if \(label !== ""\) \{\n    root\.setAttribute\("role", "list"\);\n    root\.setAttribute\("aria-label", label\);/);
  assert.match(writerOf("page", 1)(component), /\.sample-list\{[^}]*margin:0;[^}]*list-style:none/);
  assert.match(writerOf("mygo")(component), /\.Role\(ui\.RoleList\)\.Label\(label\)/);
  const rust = writerOf("gpuikit")(component);
  assert.match(rust, /crate::components::accessible\(div\(\)\.id\(id\), "list", self\.label\.clone\(\)\)/);
  // The id is the key of the row, else its label, so two lists of one label are two elements.
  assert.match(rust, /let id = ElementId::Name\(self\.key\.unwrap_or_else\(\|\| self\.label\.clone\(\)\)\);/);
});
