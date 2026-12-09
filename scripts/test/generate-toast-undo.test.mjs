// The undo toast of the settings tab (F1987-7.55, docs/spec/settings.md#saving-and-undo, docs/spec/host-parity.md#components-from-one-spec):
// a row of the role status, labelled by its text, at least set-toast-h high and growing to hold its text, which wraps inside a long word.
// The page, mygo, gpuikit and the plugin kit draw it from toastUndo and toastUndoText of docs/spec/components/controls.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

/** A row of the role status labelled by its text, at least set-toast-h high. */
const sampleStatus = (change = {}) => ({
  name: "sampleStatus",
  family: "toast",
  summary: "a sample status",
  element: "name",
  role: "status",
  params: [
    { name: "name", kind: "element" },
    { name: "text", kind: "text" },
    { name: "children", kind: "children" },
  ],
  parts: { kind: "row", children: "children", label: "text" },
  look: { minHeight: "set-toast-h", align: "center", gap: "u-4", padding: ["u-0", "u-2", "u-0", "set-toast-pad-l"], radius: "set-r", background: "bg4" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-status" } },
  ...change,
});

const readOne = (component) => {
  try {
    return readSpec({ components: [component] }, DECLARATION);
  } catch (error) {
    return `the reader refused: ${error.message}`;
  }
};
const readFirst = (component) => {
  const out = readOne(component);
  assert.ok(Array.isArray(out), out);
  return out[0];
};
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const written = (target, component, index = 0) => {
  try {
    return writerOf(target, index)(component);
  } catch (error) {
    return `the writer failed: ${error.message}`;
  }
};
const has = (out, text, where) => assert.ok(out.includes(text), `${where} lacks ${text}\n--- in ---\n${out}`);

test("the reader takes a row of the role status labelled by a text and a least height, and refuses the rest", () => {
  readFirst(sampleStatus());
  const refused = (component, refusal) => assert.match(String(readOne(component)), refusal);
  refused(sampleStatus({ parts: { kind: "row", children: "children" } }), /a row of the role status needs a label/);
  refused(sampleStatus({ role: "group" }), /a label of a row needs the role status/);
  refused(sampleStatus({ parts: { kind: "row", children: "children", label: "name" } }), /its row is labelled by name, which is no text parameter/);
  refused(sampleStatus({ look: { ...sampleStatus().look, minHeight: "u-99" } }), /the look minHeight u-99 is no/);
  refused(sampleStatus({ look: { ...sampleStatus().look, height: "set-toast-h" } }), /the look has both height and minHeight/);
});

test("a status row of the page has the role status and grows from its least height in a border box", () => {
  const component = readFirst(sampleStatus());
  has(written("page", component), '  root.setAttribute("role", "status");', "the page factory");
  const rules = written("page", component, 1);
  has(rules, "box-sizing:border-box", "the page rules");
  has(rules, "min-height:var(--set-toast-h)", "the page rules");
  assert.ok(!/[{;]height:/.test(rules), `the page rules fix the height:\n${rules}`);
});

test("a status row of mygo has ui.RoleStatus, its text as its label and a least height", () => {
  const out = written("mygo", readFirst(sampleStatus()));
  has(out, "func (s *Shell) sampleStatus(c *ui.Context, name string, text string, children func())", "mygo");
  has(out, ".MinHeight(s.metrics.setToastH)", "mygo");
  has(out, ".Role(ui.RoleStatus).Label(text)", "mygo");
  assert.ok(!out.includes(".Height(s.metrics.setToastH)"), "mygo fixes the height");
});

test("a status row of gpuikit records the role status with its text as its accessible name and a least height", () => {
  const out = written("gpuikit", readFirst(sampleStatus()));
  has(out, "    text: SharedString,", "gpuikit struct");
  has(out, '.min_h(d.length("set-toast-h"))', "gpuikit");
  has(out, '"status"', "gpuikit");
  has(out, "self.text.clone()", "gpuikit");
  has(out, '.role("status")', "gpuikit");
  const components = read("packages/workbench-gpuikit/src/components.rs");
  has(components, '"status" => Role::Status,', "components.rs accessible()");
});

test("toastUndo of the spec draws the undo toast in every host and the kit, and no host draws it by hand", () => {
  const spec = Object.fromEntries(JSON.parse(read("docs/spec/components/controls.json")).components.map((component) => [component.name, component]));
  assert.equal(spec.toastUndo?.role, "status", "controls.json lacks the status row toastUndo");
  assert.equal(spec.toastUndo.look.minHeight, "set-toast-h");
  assert.equal(spec.toastUndo.look.radius, "set-r");
  assert.equal(spec.toastUndoText?.look.wrap, "anywhere", "controls.json lacks the wrapping text toastUndoText");
  const css = read("packages/workbench/settings.css");
  for (const name of ["toastUndo", "toastUndoText"]) has(css, `generated:begin ${name}`, "settings.css");
  assert.ok(!/^\.set-toast(__text)? \{/m.test(css), "settings.css still draws the toast by hand");
  assert.ok(!read("packages/workbench/components-form.js").includes("export function formToast("), "components-form.js still makes the toast by hand");
  has(read("packages/plugin-api/ui.js"), "toastUndoElement(", "the kit Toast");
  const go = read("packages/workbench-mygo/src/components_settings.go");
  assert.ok(!go.includes("func (s *Shell) drawSettingsToast("), "mygo still draws the toast by hand");
  has(read("packages/workbench-mygo/src/shell.go"), 'read("set-toast-h", &m.setToastH)', "mygo metrics");
  has(read("packages/workbench-mygo/src/shell.go"), 'read("set-toast-pad-l", &m.setToastPadL)', "mygo metrics");
  const rust = read("packages/workbench-gpuikit/src/components_settings.rs");
  assert.ok(!rust.includes("pub fn toast("), "gpuikit still draws the toast by hand");
  const inventory = JSON.parse(read("docs/spec/component-inventory.json")).parts;
  for (const name of ["toastUndo", "toastUndoText"]) assert.equal(inventory.find((part) => part.name === name)?.spec, name);
});
