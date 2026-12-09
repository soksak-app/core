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

// The rule of a modifier of a text is its mark alone, as .set-value--mono of the settings, after the rule of the text, whose selector
// is its class alone; a button part keeps the class in the rule of its mark, as its own rule names the tag button.
test("the page draws the mono font and the size of a modifier of a text under its mark", () => {
  const [component] = read(value());
  const rules = writerOf("page", 1)(component);
  const rule = rules.split("\n").find((line) => line.startsWith(".sample-value--mono{"));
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
  assert.ok(rust.includes('        let mono_stack = crate::components::FontStack::declared(declarations().font_stack("mono-system"));\n'), rust);
  assert.ok(when.includes(".stack_font(&mono_stack)"), when);
  assert.ok(when.includes('.text_size(self.look.step("size-control"))'), when);
});

/** The value of the settings: the UI font at set-text, and the UI mono font at set-text-sm while mono is set, chrome lengths that stay at
 * every text size setting. */
const settingsValue = () => value({
  look: { font: "ui-font", size: "set-text", wrap: "ellipsis", color: "fg" },
  modifiers: [{ modifier: "mono", look: { font: "ui-mono-font", size: "set-text-sm" } }],
  targets: { page: { class: "sample-value" } },
});

test("the page draws the chrome font and size of a modifier as the look draws them", () => {
  const [component] = read(settingsValue());
  const rules = writerOf("page", 1)(component).split("\n");
  const base = rules.find((line) => line.startsWith(".sample-value{"));
  assert.ok(base.includes("font-family:var(--ui-font)") && base.includes("font-size:var(--set-text)"), base);
  const mono = rules.find((line) => line.startsWith(".sample-value--mono{"));
  assert.ok(mono.includes("font-family:var(--ui-mono-font)") && mono.includes("font-size:var(--set-text-sm)"), mono);
});

test("mygo sets the chrome font and size of the label while the flag of the modifier is set", () => {
  const [component] = read(settingsValue());
  const go = writerOf("mygo")(component);
  assert.ok(go.includes('\tfont, size := s.options.Declared.ChromeValue("ui-font"), s.metrics.setText\n'), go);
  assert.ok(go.includes('\tif mono {\n\t\tfont, size = s.options.Declared.ChromeValue("ui-mono-font"), s.metrics.setTextSm\n'), go);
  assert.ok(go.includes(".Font(font).FontSize(size)"), go);
});

test("gpuikit draws the chrome font of the look and of a modifier as the declared stack, at the chrome size", () => {
  const [component] = read(settingsValue());
  let rust = "";
  assert.doesNotThrow(() => { rust = writerOf("gpuikit")(component); });
  assert.ok(rust.includes('declarations().token("ui-font")'), rust);
  assert.ok(rust.includes('.text_size(declarations().length("set-text"))'), rust);
  assert.ok(rust.includes('        let mono_stack = crate::components::FontStack::declared(declarations().token("ui-mono-font"));\n'), rust);
  const at = rust.indexOf(".when(self.mono, |");
  const when = rust.slice(at, rust.indexOf("\n            })", at));
  assert.ok(when.includes(".stack_font(&mono_stack)"), when);
  assert.ok(when.includes('.text_size(declarations().length("set-text-sm"))'), when);
});
