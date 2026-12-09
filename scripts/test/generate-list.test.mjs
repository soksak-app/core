// A row of the role listbox, a row of align end and a row of clip (F1987-6.61, docs/spec/host-parity.md#components-from-one-spec): the
// project list of the home is a list box whose label is its accessible name, the meta of a project row keeps its lines at their end, and
// the list cuts the backgrounds of its rows at its radius, in the page, mygo and gpuikit alike. The test reads the spec and runs the page,
// mygo and gpuikit writers only; it spawns nothing.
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
const refused = (component, pattern) => assert.throws(() => read(component), pattern);

/** A list box of an element name and a label, a column of a border, a radius and a clip. */
const list = (change = {}, look = {}) => ({
  name: "sampleList",
  family: "home",
  summary: "a sample list",
  element: "name",
  role: "listbox",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "rows", kind: "children" }],
  parts: { kind: "row", children: "rows", label: "label" },
  look: { direction: "column", border: { sides: ["top", "right", "bottom", "left"], color: "rule" }, radius: "home-list-r", background: "card", clip: true, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-list" } },
  ...change,
});

/** A column of no element name whose lines stand at its end. */
const column = (look = {}) => ({
  name: "sampleColumn",
  family: "home",
  summary: "a sample column",
  element: null,
  role: null,
  params: [{ name: "lines", kind: "children" }],
  parts: { kind: "row", children: "lines" },
  look: { direction: "column", align: "end", fixed: true, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-column" } },
});

test("the reader takes a row of the role listbox with its label, align end and clip", () => {
  assert.equal(read(list()).role, "listbox");
  assert.equal(read(column()).look.align, "end");
  refused(list({ parts: { kind: "row", children: "rows" } }), /a row of the role listbox needs a label/);
  // A named row of another role may be labelled too, its accessible name in place of its element name (F1987-6.45).
  assert.equal(read(list({ role: "group" })).parts.label, "label");
  refused(list({ parts: { kind: "row", children: "rows", label: "rows" } }), /its row is labelled by rows, which is no text parameter/);
  refused(list({ params: [{ name: "name", kind: "element" }, { name: "label", kind: "text", optional: true }, { name: "rows", kind: "children" }] }),
    /its label label is no text parameter that is always given/);
  refused(list({ params: [{ name: "name", kind: "element", optional: true }, { name: "label", kind: "text" }, { name: "rows", kind: "children" }] }),
    /the element of a listbox is not optional/);
  // A row of no element name has neither a label nor a role, and the reader refuses its label, which needs the role group or list.
  refused(list({ element: null }), /a row of a label needs the role group or list/);
  refused(list({}, { clip: 1 }), /the look clip is not true/);
  // A row may align at the start too (F1987-6.34), so only another word is refused.
  refused(column({ align: "middle" }), /the look align middle is not center, start, end or stretch/);
});

test("the page writes the list box with its role and label, and the rules of clip and align end", () => {
  const factory = writerOf("page")(read(list()));
  assert.ok(factory.includes("export function sampleListElement(root, { name, label } = {}) {"), factory);
  assert.ok(factory.includes("  root.dataset.expose = name;"), factory);
  assert.ok(factory.includes('  root.setAttribute("role", "listbox");'), factory);
  assert.ok(factory.includes('  root.setAttribute("aria-label", label);'), factory);
  const rules = writerOf("page", 1)(read(list()));
  assert.ok(rules.includes("overflow:hidden"), rules);
  assert.ok(rules.includes("border-radius:var(--home-list-r)"), rules);
  assert.ok(writerOf("page", 1)(read(column())).includes("align-items:flex-end"));
  assert.equal(writerOf("page")(read(column())).includes("role"), false, "a row of no element name has no role");
});

test("mygo writes the list box as RoleListBox labelled by its label, the clip and align end", () => {
  const drawn = writerOf("mygo")(read(list()));
  assert.ok(drawn.includes("func (s *Shell) sampleList(c *ui.Context, name, label string, rows func()) {"), drawn);
  assert.ok(drawn.includes(".Clip()"), drawn);
  assert.ok(drawn.includes(".Radius(s.metrics.homeListR)"), drawn);
  assert.ok(drawn.includes(".Role(ui.RoleListBox).Label(label)"), drawn);
  assert.ok(writerOf("mygo")(read(column())).includes(".AlignItems(ui.End)"));
});

test("gpuikit writes the list box with the role listbox and its label as the accessible name, the clip and align end", () => {
  const drawn = writerOf("gpuikit")(read(list()));
  assert.ok(drawn.includes("    label: SharedString,"), drawn);
  assert.ok(drawn.includes('crate::components::accessible(div().id(id), "listbox", self.label.clone())'), drawn);
  // The element records the label as its text, the accessible name that the page and mygo give it (F1987-6.45).
  assert.ok(drawn.includes('Bound::new(self.binder, self.name, row)\n            .role("listbox")\n            .text(self.label)'), drawn);
  assert.ok(drawn.includes(".overflow_hidden()"), drawn);
  assert.ok(drawn.includes('.rounded(self.look.length("home-list-r"))'), drawn);
  assert.ok(writerOf("gpuikit")(read(column())).includes(".items_end()"));
  const components = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components.rs"), "utf8");
  assert.ok(components.includes('"listbox" => Role::ListBox,'), "the accessible role of a listbox is ListBox");
});
