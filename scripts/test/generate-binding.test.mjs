// The plugin binding of the components spec (docs/spec/host-parity.md#targets-of-the-generator): the writer of the plugin target gives each
// component of a family that a plugin draws (controls and room) a custom element sok-<name> in packages/plugin-api/ui-elements.js and its
// TypeScript declarations in ui-elements.d.ts. The element draws its part with the page factory of the component, so the binding adds no
// shape of its own; packages/plugin-api/test/ui-elements.test.mjs runs the elements in a document.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { FAMILIES, readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const plugin = (index) => generator.TARGETS.filter((entry) => entry.target === "plugin")[index];

/** A button of the family controls that a plugin presses: its label, the element name that exposes it, and the press. */
const button = {
  name: "sampleButton",
  family: "controls",
  summary: "a sample button",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }],
  parts: { kind: "button", text: "label" },
  look: { size: "size-caption", wrap: "none", color: "fg3" },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-button" } },
};

/** A radio of the family room: a button whose checked state is its flag, and whose element name is optional. */
const radio = {
  ...button,
  name: "sampleRadio",
  family: "room",
  role: "radio",
  params: [{ name: "name", kind: "element", optional: true }, { name: "label", kind: "text" }, { name: "checked", kind: "flag" }],
  states: [{ state: "checked", look: { color: "fg" } }],
  targets: { page: { class: "sample-radio" } },
};

test("the plugin target writes the families that a plugin draws into ui-elements.js and ui-elements.d.ts", () => {
  assert.equal(typeof plugin(0)?.write, "function", "the generator has no plugin target");
  assert.equal(plugin(0).file("controls"), "packages/plugin-api/ui-elements.js");
  assert.equal(plugin(1).file("room"), "packages/plugin-api/ui-elements.d.ts");
  // A family that core draws has no element of the plugin binding.
  for (const family of Object.keys(FAMILIES).filter((name) => !["controls", "room"].includes(name))) {
    assert.equal(plugin(0).file(family), null, family);
    assert.equal(plugin(1).file(family), null, family);
  }
});

test("the element of a button draws the page factory of its family with its attributes and dispatches press", () => {
  const [component] = readSpec({ components: [button] }, DECLARATION);
  assert.equal(plugin(0).write(component), `/** <sok-sample-button>: a sample button. */
ELEMENTS.set("sok-sample-button", (Base) => class extends Base {
  static observedAttributes = ["name", "label"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  draw(doc) {
    return this.pressOn(shapes.sampleButtonElement(doc, { name: this.name, label: this.label }));
  }
});`);
});

test("the element of a radio reads its flag as a boolean attribute and draws the factory of the room", () => {
  const [component] = readSpec({ components: [radio] }, DECLARATION);
  assert.equal(plugin(0).write(component), `/** <sok-sample-radio>: a sample button. */
ELEMENTS.set("sok-sample-radio", (Base) => class extends Base {
  static observedAttributes = ["name", "label", "checked"];
  static required = [];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its label attribute takes the declared default of the parameter.
  get label() { return this.getAttribute("label") ?? ""; }
  set label(value) { this.setAttribute("label", value); }
  get checked() { return this.hasAttribute("checked"); }
  set checked(value) { this.toggleAttribute("checked", Boolean(value)); }
  draw(doc) {
    return this.pressOn(room.sampleRadioElement(doc, { name: this.name, label: this.label, checked: this.checked }));
  }
});`);
});

test("the declarations of an element name its properties, its events and its tag", () => {
  const [pressed, checked] = readSpec({ components: [button, radio] }, DECLARATION);
  assert.equal(plugin(1).write(pressed), `/** <sok-sample-button>: a sample button. */
export interface SokSampleButtonElement extends HTMLElement {
  name: string | null;
  label: string;
  addEventListener<K extends keyof SokSampleButtonEventMap>(type: K, listener: (this: SokSampleButtonElement, event: SokSampleButtonEventMap[K]) => unknown, options?: boolean | AddEventListenerOptions): void;
  addEventListener(type: string, listener: EventListenerOrEventListenerObject, options?: boolean | AddEventListenerOptions): void;
}
/** The events of <sok-sample-button>: press, when the person presses it. */
export interface SokSampleButtonEventMap extends HTMLElementEventMap {
  press: CustomEvent<null>;
}
declare global {
  interface HTMLElementTagNameMap {
    "sok-sample-button": SokSampleButtonElement;
  }
}`);
  const types = plugin(1).write(checked);
  assert.ok(types.includes("  checked: boolean;\n"), types);
  assert.ok(types.includes('    "sok-sample-radio": SokSampleRadioElement;\n'), types);
});

test("a text of no element name has an element with no press, and a color parameter is refused until the binding names its token", () => {
  const note = { ...button, name: "sampleNote", element: null, role: null, params: [{ name: "text", kind: "text" }],
    parts: { kind: "text", text: "text" }, behaviors: [], targets: { page: { class: "sample-note" } } };
  const [text] = readSpec({ components: [note] }, DECLARATION);
  const element = plugin(0).write(text);
  assert.ok(element.includes("    return shapes.sampleNoteElement(doc, { text: this.text });\n"), element);
  assert.ok(!plugin(1).write(text).includes("EventMap"), "a text without a behavior declares no events");
  const [tinted] = readSpec({ components: [{ ...note, params: [...note.params, { name: "tone", kind: "color", default: "fg" }], look: { ...note.look, color: "tone" } }] }, DECLARATION);
  assert.throws(() => plugin(0).write(tinted), /sampleNote: the plugin binding takes no color parameter tone yet/);
});

// A parameter becomes a property of the element, so a name that every element already has (a property of HTMLElement and of the
// elements above it, or a member of the runtime of ui-elements.js) would change how the element acts without a word. The names of the
// HTML element are read, not written by hand.
test("the plugin binding refuses a parameter whose name every element already has", () => {
  for (const name of ["title", "hidden", "id", "slot", "dir", "lang", "className", "draw", "render", "pressOn"]) {
    const [component] = readSpec({ components: [{ ...button, params: [button.params[0], { name, kind: "text" }], parts: { kind: "button", text: name } }] }, DECLARATION);
    assert.throws(() => plugin(0).write(component), new RegExp(`sampleButton: the plugin binding takes no parameter ${name}: every element has a member of that name`), name);
    assert.throws(() => plugin(1).write(component), new RegExp(`no parameter ${name}:`), name);
  }
  const [component] = readSpec({ components: [radio] }, DECLARATION);
  assert.doesNotThrow(() => plugin(0).write(component));
});

// The names come from the interfaces of the DOM of the TypeScript of the repository (lib.dom.d.ts: HTMLElement, Element, Node,
// EventTarget and their mixins), which follow the standard further than jsdom: jsdom has no popover, inert, showPopover or part.
test("the plugin binding refuses a parameter named as a member that the DOM of TypeScript declares and jsdom lacks", () => {
  for (const name of ["popover", "inert", "showPopover", "part", "ariaLabel", "onclick", "addEventListener"]) {
    const [component] = readSpec({ components: [{ ...button, params: [button.params[0], { name, kind: "text" }], parts: { kind: "button", text: name } }] }, DECLARATION);
    assert.throws(() => plugin(0).write(component), new RegExp(`no parameter ${name}: every element has a member of that name`), name);
  }
});

// The checker of the TypeScript of the repository gives the properties of the type HTMLElement with every property that it inherits, so no
// member of an unusual form in lib.dom.d.ts is left out, as a reading of its lines could leave one out.
test("the members of an element are the properties of HTMLElement that the checker of TypeScript gives", () => {
  assert.equal(typeof generator.elementMembers, "function", "the generator has no members of an element from the checker");
  const members = generator.elementMembers(REPOSITORY);
  assert.ok(members.size > 300, `HTMLElement has ${members.size} properties`);
  for (const name of ["popover", "inert", "part", "title", "hidden", "style", "addEventListener", "onclick", "ariaLabel", "textContent"]) {
    assert.ok(members.has(name), name);
  }
  for (const name of ["label", "checked", "state", "name"]) assert.ok(!members.has(name), name);
});

// The declarations type-check with the TypeScript of the repository (the tsc that builds packages/soksak), so a declaration that
// TypeScript refuses, and a use of an element that its declarations refuse, are findings of make check-generated-copies.
test("the declarations of the elements type-check with a use of their properties and events, and a wrong use is a finding", async () => {
  const { declarationFindings } = await import("../check-generated-copies.mjs");
  assert.equal(typeof declarationFindings, "function", "check-generated-copies.mjs has no type check of the declarations");
  const header = readFileSync(join(REPOSITORY, "packages/plugin-api/ui-elements.d.ts"), "utf8");
  assert.deepEqual(declarationFindings(REPOSITORY, { "ui-elements.d.ts": header }), []);
  const declarations = `${header}${readSpec({ components: [button, radio] }, DECLARATION).map(plugin(1).write).join("\n")}\n`;
  const use = (label) => [
    'import { defineElements } from "./ui-elements.js";',
    "defineElements(window);",
    'const button = document.createElement("sok-sample-button");',
    `button.label = ${label};`,
    "const name: string | null = button.name;",
    'button.addEventListener("press", (event) => { const detail: null = event.detail; void detail; });',
    'const radio = document.createElement("sok-sample-radio");',
    "radio.checked = !radio.checked;",
    "void name;",
  ].join("\n");
  assert.deepEqual(declarationFindings(REPOSITORY, { "ui-elements.d.ts": declarations, "use.ts": use('"열기"') }), []);
  const [finding, ...rest] = declarationFindings(REPOSITORY, { "ui-elements.d.ts": declarations, "use.ts": use("1") });
  assert.match(finding, /use\.ts\(4,1\): error TS2322: Type 'number' is not assignable to type 'string'/);
  assert.deepEqual(rest, []);
});

/** A dot of the family room filled by a tone: its attribute names one tone, and the dot keeps its default fill without one. */
const dot = {
  name: "sampleDot",
  family: "room",
  summary: "a sample state dot",
  element: null,
  role: null,
  params: [{ name: "state", kind: "tone", tones: { work: "rail", wait: "warn" }, default: "edge" }],
  parts: { kind: "dot" },
  look: { diameter: "u-3", fill: "state" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-dot" } },
};

test("the element of a dot takes its tone as an attribute of the names of the tones and draws the dot factory", () => {
  const [component] = readSpec({ components: [dot] }, DECLARATION);
  assert.equal(plugin(0).write(component), `/** <sok-sample-dot>: a sample state dot. */
ELEMENTS.set("sok-sample-dot", (Base) => class extends Base {
  static observedAttributes = ["state"];
  static required = [];
  get state() { return this.getAttribute("state"); }
  set state(value) { if (value === null) this.removeAttribute("state"); else this.setAttribute("state", value); }
  draw(doc) {
    return room.sampleDotElement(doc, { state: this.state });
  }
});`);
  const types = plugin(1).write(component);
  assert.ok(types.includes('  state: "work" | "wait" | null;\n'), types);
});

// A dot that is an element passes its element name, its label and its item to the dot factory by their names, in one object as the
// page factory takes them (F1987-6.8).
test("the element of a dot of an element draws the dot factory with every parameter by its name", () => {
  const mark = {
    ...dot,
    name: "sampleMark",
    element: "name",
    role: "image",
    params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "item", kind: "text" }],
    parts: { kind: "dot", label: "label", item: "item" },
    look: { diameter: "u-3", fill: "ok" },
    targets: { page: { class: "sample-mark" } },
  };
  const [component] = readSpec({ components: [mark] }, DECLARATION);
  const written = plugin(0).write(component);
  assert.ok(written.includes("    return room.sampleMarkElement(doc, { name: this.name, label: this.label, item: this.item });\n"), written);
});

// A press part of an optional element name keeps its name in named, which the binder takes only when the caller names the item, so
// gpuikit takes the id of the focus from named, or from the label alone for an item of no name, and never from a field name.
test("gpuikit takes the id of a radio of an optional element name from its named item", () => {
  const [component] = readSpec({ components: [radio] }, DECLARATION);
  const drawn = generator.TARGETS.find((entry) => entry.target === "gpuikit").write(component);
  assert.ok(!/self\.name\b/.test(drawn), drawn);
  assert.ok(drawn.includes('        let name = self.named.as_ref().map_or("", |(_, name)| name.as_ref());'), drawn);
  assert.ok(drawn.includes('        let id = ElementId::Name(format!("{name}/{}", self.label).into());'), drawn);
});

// A row holds its children in the slot of its element, so the children parameter is no attribute and no property, and its name, which
// every element has (Element.children), is no member that the binding would change (F1987-9.21).
test("the element of a row of children slots its children and takes no attribute of the children parameter", () => {
  const row = { name: "sampleToast", family: "controls", summary: "a sample toast", element: "name", role: "status",
    params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "children", kind: "children" }],
    parts: { kind: "row", children: "children", label: "text" }, look: { gap: "u-4", align: "center" }, states: [], behaviors: [],
    targets: { page: { class: "sample-toast" } } };
  const [component] = readSpec({ components: [row] }, DECLARATION);
  assert.equal(plugin(0).write(component), `/** <sok-sample-toast>: a sample toast. */
ELEMENTS.set("sok-sample-toast", (Base) => class extends Base {
  static observedAttributes = ["name", "text"];
  static required = ["name"];
  get name() { return this.getAttribute("name"); }
  set name(value) { if (value === null) this.removeAttribute("name"); else this.setAttribute("name", value); }
  // default: an element without its text attribute takes the declared default of the parameter.
  get text() { return this.getAttribute("text") ?? ""; }
  set text(value) { this.setAttribute("text", value); }
  draw(doc) {
    const root = shapes.sampleToastElement(doc, { text: this.text });
    root.append(doc.createElement("slot"));
    return root;
  }
});`);
  assert.ok(!plugin(1).write(component).includes("children"), "the declarations name no children property");
});
