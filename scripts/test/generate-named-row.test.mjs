// An item on a named text, and a named row of an item, a label and the role listitem or status (F1987-6.45,
// docs/spec/host-parity.md#components-from-one-spec): the caption of a section is a list item of its section, named by the section,
// whose name is a text of its own element of the same item, and the status line of a card sidebar is a status row of its sidebar.
// A named row of children states the text content of its element by the text parameter of its part text (F1987-31.21).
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

/** A named text of the family sidebar that an item tells apart from the texts of its name. */
const sampleName = (change = {}) => ({
  name: "sampleName",
  family: "sidebar",
  summary: "a sample name of a section",
  element: "name",
  role: null,
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "item", kind: "item" }],
  parts: { kind: "text", text: "text" },
  look: { size: "size-small", wrap: "ellipsis", color: "fg3" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-name" } },
  ...change,
});

/** A named row of the family sidebar: its item, its label and its role. */
const sampleRow = (role = "listitem", change = {}) => ({
  name: "sampleRow",
  family: "sidebar",
  summary: "a sample caption of a section",
  element: "name",
  role,
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "item", kind: "item" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children", label: "label" },
  look: { align: "center", gap: "u-3" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-row" } },
  ...change,
});

test("the reader takes an item on a named text, which mygo binds the text with and gpuikit keys the text of a role by", () => {
  const [component] = readOne(sampleName());
  // The page tells the texts of one name apart by their order, as it tells the pressed elements of an item apart.
  const page = writerOf("page", 0)(component);
  assert.match(page, /export function sampleNameElement\(doc, \{ name, text \} = \{\}\)/);
  assert.doesNotMatch(page, /item/);
  const mygo = writerOf("mygo")(component);
  assert.match(mygo, /func \(s \*Shell\) sampleName\(c \*ui\.Context, name, text, item string\)/);
  assert.match(mygo, /ui\.Text\(s\.binder\.Name\(c, name, item\), text\)/);
  // A text of no role has no id in gpuikit, but its Bound records the item, so the same row has the same item on every host (F2117); a
  // text of a role keys its id by the item too.
  const bare = writerOf("gpuikit")(component);
  assert.match(bare, /item: SharedString,/);
  assert.match(bare, /Bound::new\(self\.binder, self\.name, text\)\n {12}\.item\(self\.item\.clone\(\)\)\n {12}\.text\(self\.text\)/);
  assert.doesNotMatch(bare, /ElementId::Name\(format!/);
  const [paragraph] = readOne(sampleName({ role: "paragraph" }));
  const gpuikit = writerOf("gpuikit")(paragraph);
  assert.match(gpuikit, /item: SharedString,/);
  assert.match(gpuikit, /let id = ElementId::Name\(format!\("\{\}\/\{\}", self\.name, self\.item\)\.into\(\)\);/);
  // An item still needs an element name: a text of no element name is refused. A text of an optional element name keys its element
  // by the item while the name is given (F1987-30.06), so it is read.
  assert.throws(() => readOne(sampleName({ element: null, params: [{ name: "text", kind: "text" }, { name: "item", kind: "item" }] })),
    /an item needs an element name/);
  assert.doesNotThrow(() => readOne(sampleName({ params: [{ name: "name", kind: "element", optional: true }, { name: "text", kind: "text" },
    { name: "item", kind: "item" }] })));
  // A text of an optional element name keys its element by the item while the name is given (F1987-30.06): the page exposes the text when
  // its name is a string, and gpuikit names the element by its builder named.
  const [optional] = readOne(sampleName({ params: [{ name: "name", kind: "element", optional: true }, { name: "text", kind: "text" },
    { name: "item", kind: "item" }] }));
  assert.match(writerOf("page", 0)(optional), /export function sampleNameElement\(doc, \{ name = null, text \} = \{\}\)/);
  assert.match(writerOf("gpuikit")(optional), /pub fn named\(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>\) -> Self/);
});

test("a named row takes an item, a label and the role listitem or status, which each writer draws", () => {
  for (const role of ["listitem", "status"]) {
    const [component] = readOne(sampleRow(role));
    // The page sets the role on the element of the row that its shell creates; the row takes its accessible name from its text.
    assert.match(writerOf("page", 0)(component), new RegExp(`root\\.setAttribute\\("role", "${role}"\\);`));
    const mygo = writerOf("mygo")(component);
    assert.match(mygo, /func \(s \*Shell\) sampleRow\(c \*ui\.Context, name, label, item string, children func\(\)\)/);
    assert.match(mygo, /ui\.Row\(s\.binder\.Name\(c, name, item\)\)/);
    assert.match(mygo, new RegExp(`\\.Role\\(ui\\.Role${role === "listitem" ? "ListItem" : "Status"}\\)\\.Label\\(label\\)`));
    const gpuikit = writerOf("gpuikit")(component);
    assert.match(gpuikit, /label: SharedString,/);
    assert.match(gpuikit, /item: SharedString,/);
    assert.match(gpuikit, /ElementId::Name\(format!\("\{\}\/\{\}", self\.name, self\.item\)\.into\(\)\)/);
    assert.match(gpuikit, new RegExp(`Bound::new\\(self\\.binder, self\\.name, row\\)\\s*\\.item\\(self\\.item\\.clone\\(\\)\\)\\s*\\.role\\("${role}"\\)\\s*\\.text\\(self\\.label\\)`));
  }
  // rustfmt breaks a chain of two calls or more that is wider than 60 columns, so the item, the role and the label of a row stand a line each.
  assert.match(writerOf("gpuikit")(readOne(sampleRow("listitem"))[0]),
    /\n {8}Bound::new\(self\.binder, self\.name, row\)\n {12}\.item\(self\.item\.clone\(\)\)\n {12}\.role\("listitem"\)\n {12}\.text\(self\.label\)\n/);
  // A row of the role group keeps its element name as its label and sets no role on the page.
  const [group] = readOne(sampleRow("group", { params: [{ name: "name", kind: "element" }, { name: "children", kind: "children" }],
    parts: { kind: "row", children: "children" } }));
  assert.doesNotMatch(writerOf("page", 0)(group), /setAttribute/);
  assert.match(writerOf("mygo")(group), /\.Role\(ui\.RoleGroup\)\.Label\(name\)/);
});

test("the roles listitem and status belong to a named row, and the label of a row is a text parameter", () => {
  for (const [component, refusal] of [
    [sampleRow("button"), /a row of an element needs the role group, listbox, listitem, status, row, tablist or dialog/],
    [sampleName({ role: "status" }), /the role status needs a row of an element name/],
    [sampleName({ role: "listitem" }), /the role listitem needs a row of an element name/],
    [sampleRow("listitem", { parts: { kind: "row", children: "children", label: "missing" } }), /its row is labelled by missing, which is no text parameter/],
    [sampleRow("listitem", { element: null, role: null, params: [{ name: "label", kind: "text" }, { name: "children", kind: "children" }] }),
      /a row of a label needs the role group or list/],
  ]) {
    assert.throws(() => readOne(component), refusal);
  }
});
/** A named row of the family controls whose children draw its message, as the help line under a control. */
const sampleLine = (change = {}) => ({
  name: "sampleLine",
  family: "controls",
  summary: "a sample line under a control",
  element: "name",
  role: "status",
  params: [{ name: "name", kind: "element" }, { name: "item", kind: "item" }, { name: "text", kind: "text", default: "" },
    { name: "children", kind: "children" }, { name: "shown", kind: "flag" }],
  parts: { kind: "row", children: "children", text: "text" },
  look: { align: "center", gap: "u-2", margin: ["u-2", "u-0", "u-0", "u-0"], reveal: { flags: ["shown"], leave: true } },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-line" } },
  ...change,
});

test("a named row of the part text states its text parameter as the text of its element in gpuikit alone", () => {
  const [component] = readOne(sampleLine());
  // gpuikit records the text of an element apart from its children (docs/spec/exposure.md#window-snapshot).
  const gpuikit = writerOf("gpuikit")(component);
  assert.match(gpuikit, /    item: SharedString,\n    text: SharedString,\n    shown: bool,/);
  assert.match(gpuikit, /        item: impl Into<SharedString>,\n        text: impl Into<SharedString>,\n        shown: bool,/);
  assert.match(gpuikit, /            item: item\.into\(\),\n            text: text\.into\(\),/);
  assert.match(gpuikit, /\n {8}Bound::new\(self\.binder, self\.name, row\)\n {12}\.item\(self\.item\.clone\(\)\)\n {12}\.role\("status"\)\n {12}\.text\(self\.text\.clone\(\)\)\n/);
  // The page reads the text content of its element and mygo the texts of its tree, so their writers take no parameter.
  assert.match(writerOf("page", 0)(component), /export function sampleLineApply\(root, \{ shown = false \} = \{\}\)/);
  assert.match(writerOf("mygo")(component), /func \(s \*Shell\) sampleLine\(c \*ui\.Context, name, item string, children func\(\), shown bool\)/);
});

test("the text of a row part names a text parameter of a named row of no label", () => {
  for (const [component, refusal] of [
    [sampleLine({ element: null, role: null, params: [{ name: "text", kind: "text" }, { name: "children", kind: "children" }] }),
      /a row of no element name states the text of no element/],
    [sampleLine({ params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "text", kind: "text" }, { name: "children", kind: "children" }],
      parts: { kind: "row", children: "children", label: "label", text: "text" } }), /a row of a label states its text by its label/],
    [sampleLine({ parts: { kind: "row", children: "children", text: "shown" } }), /its text is shown, which is no text parameter/],
  ]) {
    assert.throws(() => readOne(component), refusal);
  }
});
