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

test("the reader takes a kit factory only for a text, a button or radios of a family that a plugin draws, under one name each", () => {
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
  assert.throws(() => read(row), /a kit factory draws a text, a button, radios, a select or a field/);
});

// A choice parameter of a modifier (a variant of a button) is an option of the kit factory with its default, and an attribute of the
// element of the plugin binding whose type names its values, so the kit and the binding draw every modifier that the page draws.
test("a choice of a modifier is an option of the kit factory and an attribute of the element", () => {
  const variant = { name: "variant", kind: "choice", values: ["plain", "primary"], default: "plain" };
  const button = radio({ name: "sampleButton", role: "button", params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, variant],
    states: [], modifiers: [{ modifier: "variant", value: "primary", look: { color: "fg" } }],
    targets: { page: { class: "sample-button", kit: "formSampleButton" } } });
  const [component] = readSpec({ components: [button] }, DECLARATION);
  const page = writerOf("page")(component);
  assert.ok(page.includes('export function formSampleButton(doc, { label, variant = "plain" }) {\n'), page);
  assert.ok(page.includes("  el.dataset.variant = variant;\n"), page);
  const [element, types] = generator.TARGETS.filter((entry) => entry.target === "plugin").map((entry) => entry.write(component));
  assert.ok(element.includes('  static observedAttributes = ["name", "label", "variant"];\n'), element);
  assert.ok(element.includes('  get variant() { return this.getAttribute("variant") ?? "plain"; }\n'), element);
  assert.ok(element.includes("shapes.formSampleButton(doc, { label: this.label, variant: this.variant })"), element);
  assert.ok(types.includes('  variant: "plain" | "primary";\n'), types);
  const [positional] = readSpec({ components: [{ ...button, targets: { page: { class: "sample-button" } } }] }, DECLARATION);
  const drawn = generator.TARGETS.filter((entry) => entry.target === "plugin")[0].write(positional);
  assert.ok(drawn.includes("shapes.sampleButtonElement(doc, { name: this.name, label: this.label, variant: this.variant })"), drawn);
});
