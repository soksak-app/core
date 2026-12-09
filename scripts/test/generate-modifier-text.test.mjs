// The mono and the size of a modifier of a text part (F1987, docs/spec/host-parity.md#components-from-one-spec): the mono value of a row
// draws the font mono-system at a smaller text size step while its flag mono is set, over a look that names its font. The box of a
// modifier, its height, padding, width and square, stays on a button part.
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

/** A value whose flag mono draws it in the mono font at the control size. */
const value = (change = {}) => ({
  name: "sampleValue",
  family: "controls",
  summary: "a sample value",
  element: "name",
  role: null,
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, { name: "mono", kind: "flag" }],
  parts: { kind: "text", text: "text" },
  look: { font: "ui-font", size: "size-base", wrap: "ellipsis", color: "fg" },
  states: [],
  modifiers: [{ modifier: "mono", look: { mono: true, size: "size-control" } }],
  behaviors: [],
  // gpuikit draws a text in the UI font of the window and no chrome font; the mono of the modifier is a stack of the font catalog.
  targets: { page: { class: "sample-value" }, gpuikit: { inherits: ["font"], reason: "gpuikit draws the UI font of the window" } },
  ...change,
});

test("the reader takes mono and size in a modifier of a text part, mono over a look of a font, and no box", () => {
  assert.doesNotThrow(() => read(value()));
  for (const [component, refusal] of [
    [value({ look: { size: "size-base", wrap: "ellipsis", color: "fg" } }), /the modifier mono draws mono over a look that names no font and no mono/],
    [value({ modifiers: [{ modifier: "mono", look: { height: { text: "small", space: "u-2" } } }] }), /the modifier mono draws a box only on a button part/],
    [value({ modifiers: [{ modifier: "mono", look: { padding: ["u-2"] } }] }), /the modifier mono draws a box only on a button part/],
    [value({ modifiers: [{ modifier: "mono", look: { mono: "yes" } }] }), /the modifier mono mono is not true/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
});

test("the page draws the mono font and the size of a modifier of a text under its mark", () => {
  const [component] = read(value());
  const rules = writerOf("page", 1)(component);
  const rule = rules.split("\n").find((line) => line.startsWith(".sample-value.sample-value--mono{"));
  assert.ok(rule !== undefined, rules);
  assert.ok(rule.includes("font-family:var(--font-mono)"), rule);
  assert.ok(rule.includes("font-size:var(--size-control)"), rule);
});

test("mygo sets the font and the size of the label while the flag of the modifier is set", () => {
  const [component] = read(value());
  const go = writerOf("mygo")(component);
  assert.ok(/\tfont, size := s\.options\.Declared\.ChromeValue\("ui-font"\), /.test(go), go);
  assert.ok(/\tif mono \{\n\t\tfont, size = s\.fontStack\("mono-system"\), /.test(go), go);
  assert.ok(go.includes(".Font(font).FontSize(size)"), go);
});

test("gpuikit draws the mono font and the size of a modifier of a text in when", () => {
  const [component] = read(value());
  const rust = writerOf("gpuikit")(component);
  const at = rust.indexOf(".when(self.mono, |");
  assert.ok(at >= 0, rust);
  const when = rust.slice(at, rust.indexOf("\n            })", at));
  assert.ok(rust.includes('        let mono = FontStack::declared(declarations().font_stack("mono-system"));\n'), rust);
  assert.ok(when.includes(".stack_font(&mono)"), when);
  assert.ok(when.includes('.text_size(self.look.step("size-control"))'), when);
});
