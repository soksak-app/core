// The field of Text comes from the components spec (F1987, docs/spec/host-parity.md#components-from-one-spec): the spec file of controls
// holds controlsTextInput, whose kit factory formField the page writes in components-form.js, which ui-shapes.js copies. These tests draw
// the field of the spec in jsdom and hold it to what the hand-written formField drew: an input of the class set-input, or a textarea of its
// rows, with set-input--mono while mono is set. The hand field also carried set-input--multi on a textarea; the rule of the spec selects
// textarea.set-input instead, so the class is gone (F1987-7.74).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { ELEMENTS } from "../ui-elements.js";
import { TARGETS, repositorySpec } from "../../../scripts/generate-components.mjs";

const writer = (target, comment) => TARGETS.find((entry) => entry.target === target && entry.comment === comment).write;
const fieldOf = () => repositorySpec().find((component) => component.targets.page.kit === "formField");

/** The field that the hand-written formField drew before F1987-7.74, with no class set-input--multi. */
function handField(doc, { now = "", secret = false, rows = null, placeholder = null, maxLength = null, mono = false, label = null, disabled = false }) {
  const input = doc.createElement(rows === null ? "input" : "textarea");
  input.className = `set-input${mono ? " set-input--mono" : ""}`;
  if (rows !== null) input.rows = rows;
  else input.type = secret ? "password" : "text";
  input.value = now;
  input.spellcheck = false;
  input.autocomplete = "off";
  if (placeholder !== null) input.placeholder = placeholder;
  // The field holds its text to maxLength characters by cutAtLength, which the test stands in for by a mark (docs/spec/text-limits.md#unit).
  if (maxLength !== null) input.dataset.cut = String(maxLength);
  if (label !== null) input.setAttribute("aria-label", label);
  input.disabled = disabled;
  return input;
}

const facts = (el) => ({ tag: el.tagName, className: el.className, type: el.type, rows: el.rows ?? null, value: el.value, spellcheck: el.spellcheck,
  autocomplete: el.autocomplete, placeholder: el.placeholder, maxLength: el.dataset.cut, label: el.getAttribute("aria-label"), disabled: el.disabled });

test("the components spec holds the field of Text: set-input that fills its row, mono and invalid modifiers, the hover border and disabled", () => {
  const field = fieldOf();
  assert.ok(field !== undefined, "no component of the spec has the kit factory formField");
  assert.equal(field.name, "controlsTextInput");
  assert.equal(field.family, "controls");
  assert.equal(field.targets.page.class, "set-input");
  assert.equal(field.look.width, "fill");
  assert.equal(field.look.border, "edge");
  assert.deepEqual(field.modifiers.map((each) => each.modifier), ["mono", "invalid"]);
  assert.deepEqual(field.states.map((each) => each.state), ["hover", "disabled"]);
});

test("the kit factory of the spec draws the field that the hand-written formField drew", async () => {
  const field = fieldOf();
  assert.ok(field !== undefined, "no component of the spec has the kit factory formField");
  // The fit of a field of lines is of the block of the field (F1987-71.49); it observes the width of the field, which JSDOM does not lay
  // out, so the window takes an observer that records the field and never calls back.
  const source = `${writer("page", "js")(field)}\nfunction cutAtLength(el, n) { el.dataset.cut = String(n); }`;
  const { formField } = await import(`data:text/javascript,${encodeURIComponent(source)}`);
  const { window } = new JSDOM("<!doctype html><body></body>");
  const observed = [];
  window.ResizeObserver = class { observe(el) { observed.push(el); } };
  const { document } = window;
  for (const options of [{ now: "a" }, { now: "", secret: true, label: "토큰" }, { now: "x", mono: true, maxLength: 40, placeholder: "주소" },
    { now: "첫 줄\n둘째 줄", rows: 4, mono: true }, { now: "b", disabled: true }]) {
    assert.deepEqual(facts(formField(document, options)), facts(handField(document, options)));
  }
  assert.ok(formField(document, { invalid: true }).classList.contains("set-input--invalid"));
  assert.deepEqual(observed.map((el) => el.tagName), ["TEXTAREA"], "only the field of lines fits its content");
});

test("the page rules of the spec draw .set-input as the settings drew it, and the textarea from its lines", () => {
  const field = fieldOf();
  assert.ok(field !== undefined, "no component of the spec has the kit factory formField");
  const rules = writer("page", "css")(field).split("\n");
  const own = rules.find((line) => line.startsWith(".set-input{")) ?? "";
  for (const declaration of ["width:var(--fill)", "min-width:0", "height:var(--field-h)", "border:var(--bw) solid var(--edge)", "border-radius:var(--set-r)"]) {
    assert.ok(own.includes(declaration), `${declaration}\n${rules.join("\n")}`);
  }
  assert.ok(rules.some((line) => line.startsWith("textarea.set-input{") && line.includes("overflow-wrap:anywhere")), rules.join("\n"));
  assert.ok(rules.some((line) => line.startsWith(".set-input:hover:not(:focus):not(.set-input--invalid):not(:disabled){")), rules.join("\n"));
  assert.ok(rules.includes(".set-input.set-input--mono{font-family:var(--ui-mono-font);font-size:var(--set-text-sm)}"), rules.join("\n"));
});

test("the plugin binding has the element of the field of the spec", () => {
  assert.ok(fieldOf() !== undefined, "no component of the spec has the kit factory formField");
  assert.ok(ELEMENTS.has("sok-controls-text-input"), "ui-elements.js defines no sok-controls-text-input");
  // The element draws the kit factory, which draws no element name, and sets the name of its attribute.
  const draw = writer("plugin", "js")(fieldOf());
  assert.ok(draw.includes("const el = shapes.formField(doc, { now: this.now,") && draw.includes("if (this.name !== null) el.dataset.expose = this.name;"), draw);
});

// The Text of the settings draws the generated field in mygo and in gpuikit: the hand look of settingsInput, PlainControls.field and
// field_frame leaves the Text, and the inventory names the generated blocks alone as the drawing of the field (F1987-7.77).
test("the native Text draws the generated field of the spec", async () => {
  const { readFileSync } = await import("node:fs");
  const root = new URL("../../../", import.meta.url);
  const read = (path) => readFileSync(new URL(path, root), "utf8");
  const body = (source, start) => source.slice(source.indexOf(start), source.indexOf("\n}\n", source.indexOf(start)));
  const mygo = body(read("packages/workbench-mygo/src/components_settings.go"), "func (s *Shell) drawTextControl(");
  // The field reads its invalid look from the value after the edit of the frame through the check of the spec (F1987-7.79).
  assert.ok(mygo.includes("s.controlsTextInput(c, control.Name, &value, control.Label, key, control.masked, control.mono, refused, false, 0, 0)"), mygo);
  assert.ok(!mygo.includes("invalid := "), mygo);
  assert.equal(fieldOf().parts.check, "invalid");
  assert.ok(!mygo.includes("settingsInput") && !mygo.includes(".field(c"), mygo);
  const gpuikit = body(read("packages/workbench-gpuikit/src/components_controls.rs"), "impl RenderOnce for Text {");
  assert.ok(gpuikit.includes("ControlsTextInput::new(") && gpuikit.includes(".key(self.key.clone())") && gpuikit.includes(".on_value(set_text("), gpuikit);
  assert.ok(!gpuikit.includes("field_frame"), gpuikit);
  const part = JSON.parse(read("docs/spec/component-inventory.json")).parts.find((entry) => entry.name === "controlsTextInput");
  assert.deepEqual([...part.mygo, ...part.gpuikit].map((place) => place.symbol), ["controlsTextInput", "ControlsTextInput"]);
});
