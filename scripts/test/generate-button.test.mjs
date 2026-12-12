// The workbench button of a card (F2071, docs/spec/host-parity.md#components-from-one-spec): a button of children whose label is the text of
// the control at the size setting with the line of line-height, which may give a title that is absent, an accessible name of its own in
// place of its label, a disabled state of an opacity and the cursor not-allowed, and a modifier of the width fill that centers its label.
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
const read = (component) => readSpec({ components: [component] }, DECLARATION);

/** A button of a label at the control text, with an optional title, an optional accessible name, a disabled flag and a fill flag. */
const button = (change = {}) => ({
  name: "sampleButton",
  family: "card",
  summary: "a sample button",
  element: "name",
  role: "button",
  params: [
    { name: "name", kind: "element" },
    { name: "label", kind: "text" },
    { name: "item", kind: "item" },
    { name: "title", kind: "text", optional: true, into: ["title"] },
    { name: "accessible", kind: "text", optional: true, into: ["label"] },
    { name: "disabled", kind: "flag" },
    { name: "fill", kind: "flag" },
  ],
  parts: { kind: "button", text: "label", children: [{ kind: "text", text: "label", look: { scale: "text-control-at-base", line: "line-height", wrap: "none" } }] },
  look: { padding: ["field-pad-y", "u-6"], radius: "r-2", color: "fg", background: "bg", border: "edge", edge: true },
  states: [
    { state: "hover", look: { border: "rail" } },
    { state: "disabled", look: { opacity: "alpha-4", cursor: "not-allowed" } },
  ],
  modifiers: [{ modifier: "fill", look: { width: "fill" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-button" } },
  ...change,
});

test("the reader takes the control scale with a line, an optional title and label, and the opacity of a button of children", () => {
  assert.doesNotThrow(() => read(button()));
  const text = { name: "sampleText", family: "card", summary: "a sample text", element: "name", role: null, states: [], behaviors: [],
    params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "spoken", kind: "text", optional: true, into: ["label"] }],
    parts: { kind: "text", text: "text" }, look: { color: "fg" }, targets: { page: { class: "sample-text" } } };
  for (const [component, refusal] of [
    [button({ params: [...button().params.slice(0, 3), { name: "title", kind: "text", optional: true, into: ["href"] }, ...button().params.slice(4)] }),
      /the optional parameter title goes into no place but title and label/],
    [text, /a parameter into label needs a button part of an element name and a press/],
    [button({ parts: { kind: "button", text: "label", children: [{ kind: "text", text: "label", look: { line: "line-height" } }] } }), /line needs a size or a scale/],
    [button({ parts: { kind: "button", text: "label", children: [{ kind: "text", text: "label", look: { scale: "text-base", wrap: "none" } }] } }), /scale text-base is not/],
    // A button takes a chrome ratio as its opacity (F1987-7.96), and a chrome length is none.
    [button({ states: [{ state: "hover", look: { border: "rail" } }, { state: "disabled", look: { opacity: "field-h" } }] }),
      /opacity field-h is no step alpha- of the scale/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
});

test("the page sets an optional title and aria-label only while they are given, and centers the label of a fill", () => {
  const [component] = read(button());
  const factory = writerOf("page")(component);
  assert.ok(factory.includes("title = null, accessible = null, disabled = false, fill = false"), factory);
  assert.ok(factory.includes("  if (title !== null) el.title = title;"), factory);
  assert.ok(factory.includes('  if (accessible !== null) el.setAttribute("aria-label", accessible);'), factory);
  const rules = writerOf("page", 1)(component);
  const rule = rules.split("\n").find((line) => line.startsWith("button.sample-button{"));
  assert.ok(rule.includes("justify-content:center"), rule);
  assert.ok(rules.includes(".sample-button__label{font-family:var(--font);font-size:var(--text-control);font-weight:var(--weight-regular);line-height:var(--line-height);letter-spacing:var(--letter-spacing);flex:none;white-space:nowrap"), rules);
  assert.ok(rules.includes("button.sample-button:disabled{opacity:var(--alpha-4);cursor:not-allowed}"), rules);
  assert.ok(rules.includes("button.sample-button:focus-visible{"), rules);
});

test("mygo names the button by its accessible name while it is given and shows an optional title", () => {
  const [component] = read(button());
  const go = writerOf("mygo")(component);
  assert.ok(go.includes("\tspoken := label\n\tif accessible != \"\" {\n\t\tspoken = accessible\n\t}"), go);
  assert.ok(go.includes(".Role(ui.RoleButton).Label(spoken).Cursor(ui.CursorPointer)"), go);
  assert.ok(go.includes("\tif title != \"\" {\n\t\tbutton.Tooltip(title)\n\t}"), go);
  assert.ok(go.includes(".FontSize(s.textControl()).FixedLineHeight(lineBox(s.textControl(), s.metrics.lineHeight))"), go);
  assert.ok(go.includes("\tif disabled {\n\t\tbutton.Opacity(s.step(\"alpha-4\")).Cursor(ui.CursorNotAllowed)\n\t}"), go);
  assert.ok(go.includes(".Justify(ui.Center)"), go);
  assert.ok(go.includes("s.partFocus(button, button.FocusVisible(), s.step(\"r-2\"))"), go);
  assert.ok(go.includes(") ui.Element {\n"), go);
  assert.ok(go.includes("\treturn button\n}"), go);
});

test("gpuikit focuses the button by the keys, names it by its accessible name and shows an optional title", () => {
  const [component] = read(button());
  const rust = writerOf("gpuikit")(component);
  assert.ok(rust.includes("let focus = crate::components::part_focus_handle(id.clone(), !self.disabled, window, cx);"), rust);
  assert.ok(rust.includes("        let spoken = if self.accessible.is_empty() {\n            self.label.clone()\n        } else {\n            self.accessible.clone()\n        };"), rust);
  assert.ok(rust.includes('crate::components::accessible(div().id(id), "button", spoken)'), rust);
  assert.ok(rust.includes(".when(!self.title.is_empty(), |button| {\n                button.tipped(self.title.clone(), self.look.look())\n            })"), rust);
  assert.ok(rust.includes('.line_height(self.look.line(self.look.text("text-control-at-base")))'), rust);
  assert.ok(rust.includes(".focus_visible(move |style| style.shadow(ring))"), rust);
  assert.ok(rust.includes(".focus(&focus)"), rust);
  assert.ok(rust.includes(".justify_center()"), rust);
  // new takes the nine arguments of the binder, the parameters and the look, which clippy allows by name.
  assert.ok(rust.includes("    #[allow(clippy::too_many_arguments)]\n    pub fn new(\n"), rust);
});
