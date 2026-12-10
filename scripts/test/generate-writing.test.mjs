// A row of writing vertical (F1987-42.20, docs/design/settings-projects-plugins.html line 80: .edge.l and .edge.r set writing-mode vertical-rl):
// a modifier of a side with the look writing vertical stacks the characters of the label of the row one per line and lays its items in a
// column, on the page, in mygo and in gpuikit alike. The test reads the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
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
const read = (component) => readSpec({ components: [component] }, DECLARATION).at(-1);
const refused = (component, pattern) => assert.throws(() => read(component), pattern);

/** A pressed row of a label stacked by the side of the edge: a flag-free row with a choice side, and a text child label. */
const edge = (writing = "vertical", modifiers = undefined) => ({
  name: "sampleEdge",
  family: "sidebar",
  summary: "a sample edge button that stacks its label on a left or right side",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "side", kind: "choice", values: ["left", "right", "top", "bottom"], default: "top" }],
  parts: { kind: "button", text: "label", children: [{ kind: "text", text: "label", look: { wrap: "none" } }] },
  look: { gap: "u-2", color: "fg3" },
  states: [],
  behaviors: ["press"],
  modifiers: modifiers ?? ["left", "right"].map((value) => ({ modifier: "side", value, look: { writing } })),
  targets: { page: { class: "sample-edge" } },
});

test("the reader takes a writing vertical of a side, and refuses a writing it does not draw", () => {
  assert.deepEqual(read(edge()).modifiers.map((modifier) => modifier.look), [{ writing: "vertical" }, { writing: "vertical" }]);
  refused(edge("horizontal"), /writing horizontal is not vertical/);
  refused({ ...edge(), behaviors: [] }, /a button or a link needs press/);
});

test("the page stacks the label of a left or right side by writing-mode vertical-rl", () => {
  const rules = writerOf("page", 1)(read(edge()));
  assert.ok(rules.includes('.sample-edge[data-side="left"]{writing-mode:vertical-rl}'), rules);
  assert.ok(rules.includes('.sample-edge[data-side="right"]{writing-mode:vertical-rl}'), rules);
  assert.doesNotMatch(rules, /data-side="top"\]\{writing-mode/);
});

test("mygo lays the items of a writing vertical row in a column and stacks the label one character per line", () => {
  const drawn = writerOf("mygo")(read(edge()));
  assert.ok(drawn.includes('\tvertical := false\n\tif side == "left" {\n\t\tvertical = true\n\t}'), drawn);
  assert.ok(drawn.includes('\tif vertical {\n\t\tbutton.Column()\n\t}'), drawn);
  assert.ok(drawn.includes("\t\tfor _, r := range label {"), drawn);
  assert.ok(drawn.includes("\t\t\tui.Text(c, string(r))"), drawn);
});

test("gpuikit lays the items of a writing vertical row in a column and stacks the label one character per line", () => {
  const rust = writerOf("gpuikit")(read(edge())).replace(/\s+/g, "");
  assert.ok(rust.includes('.when(&*self.side=="left",|row|row.flex_col())'), rust);
  assert.ok(rust.includes('.when(&*self.side=="right",|row|row.flex_col())'), rust);
  assert.ok(rust.includes('.when(&*self.side=="left",|text|{text.children(self.label.chars().map(|c|div().child(c.to_string())))})'), rust);
  assert.ok(rust.includes('.when(!(&*self.side=="left"||&*self.side=="right"),|text|{text.child(self.label.clone())})'), rust);
});
