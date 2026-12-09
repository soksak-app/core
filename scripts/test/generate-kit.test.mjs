// The factories of the view component kit from the spec (S1 of F1987, docs/spec/plugins.md#view-component-kit): a component whose page
// target names a kit factory gets that factory on the page in the shape of the kit, doc and one object of options, without its element
// name, which the kit binds with the command (bind of @soksak/plugin-api/ui). The element of the plugin binding draws the same factory
// and sets the element name itself.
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

/** A radio of the family controls with the kit factory formSample: its label, its element name and its checked flag. */
const radio = (change = {}) => ({
  name: "sampleRadio",
  family: "controls",
  summary: "a sample radio",
  element: "name",
  role: "radio",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "checked", kind: "flag" }],
  parts: { kind: "button", text: "label" },
  look: { size: "size-caption", wrap: "none", color: "muted" },
  states: [{ state: "checked", look: { color: "fg" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-radio", kit: "formSample" } },
  ...change,
});

test("the page writes the kit factory of a component in the shape of the kit, without its element name", () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  assert.equal(writerOf("page")(component), `/** Creates a sample radio in the document doc, showing label; the kit binds its element name and its command. */
export function formSample(doc, { label, checked = false }) {
  const el = doc.createElement("button");
  el.className = "sample-radio";
  el.type = "button";
  el.setAttribute("role", "radio");
  el.setAttribute("aria-checked", String(checked));
  el.textContent = label;
  return el;
}`);
});

test("an optional text of a kit factory is null and a text with a default takes it", () => {
  const params = [{ name: "text", kind: "text" }, { name: "hint", kind: "text", optional: true }, { name: "mode", kind: "text", default: "plain" }];
  const note = { ...radio(), element: null, role: null, params, parts: { kind: "text", text: "text" }, states: [], behaviors: [],
    targets: { page: { class: "sample-note", kit: "formNote" } } };
  const [component] = readSpec({ components: [note] }, DECLARATION);
  assert.ok(writerOf("page")(component).includes('export function formNote(doc, { text, hint = null, mode = "plain" }) {\n'), writerOf("page")(component));
});

test("the element of a component with a kit factory draws the kit factory and sets its element name", () => {
  const [component] = readSpec({ components: [radio()] }, DECLARATION);
  const element = generator.TARGETS.filter((entry) => entry.target === "plugin")[0].write(component);
  assert.ok(element.includes(`  draw(doc) {
    const el = shapes.formSample(doc, { label: this.label, checked: this.checked });
    if (this.name !== null) el.dataset.expose = this.name;
    return this.pressOn(el);
  }`), element);
});

test("the reader takes a kit factory only for a text or a button of a family that a plugin draws, under one name each", () => {
  const read = (...components) => readSpec({ components }, DECLARATION);
  for (const [components, refusal] of [
    [[radio({ family: "status" })], /the kit factory formSample is of a family that a plugin draws, controls or room/],
    [[radio({ targets: { page: { class: "sample-radio", kit: "FormSample" } } })], /the kit factory FormSample is no name of a function/],
    [[radio({ targets: { page: { class: "sample-radio", kit: "form-sample" } } })], /the kit factory form-sample is no name of a function/],
    [[radio(), radio({ name: "otherRadio" })], /the kit factory formSample is named twice/],
  ]) {
    assert.throws(() => read(...components), refusal);
  }
  const row = { name: "sampleRow", family: "controls", summary: "a sample row", element: null, role: null,
    params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" },
    look: { gap: "u-2" }, states: [], behaviors: [], targets: { page: { class: "sample-row", kit: "formSampleRow" } } };
  assert.throws(() => read(row), /a kit factory draws a text or a button/);
});
