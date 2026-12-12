// Tests of the assembly of a stepper and of the value box of a slider from the kinds of scripts/generate-components.mjs (F1987-6.12), as
// the Stepper and the Slider of the settings draw them (packages/workbench/settings.css .set-stepper and .set-num-w). The assembly spec
// itself belongs to the controls spec; these pieces only show that the kinds can draw it in the three hosts.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const css = (component) => write("page", "css")(component).split("\n");
const go = (component) => write("mygo", "go")(component);
const rust = (component) => write("gpuikit", "rust")(component);

const part = (name, kind, extra) => ({ name, family: "settings", summary: `a sample ${kind}`, behaviors: [], states: [],
  targets: { page: { class: name.replace(/[A-Z]/g, (ch) => `-${ch.toLowerCase()}`) } }, ...extra });
const ELEMENT = { name: "name", kind: "element" };
const ALL = ["top", "right", "bottom", "left"];
// The box of a value: a row of a border, a radius, a background and a height that draws the focus of a part while its field holds it.
const box = (name, look) => part(name, "row", { element: "name", role: "group", params: [ELEMENT, { name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { height: { text: "base", space: "u-2" }, border: { sides: ALL, color: "edge" }, radius: "r-2", background: "bg", focusWithin: true, ...look } });
// The number of a box: a field of no border whose text keeps to the end of its line in the mono font.
const number = part("sampleNumber", "field", { element: "name", role: "textbox",
  params: [ELEMENT, { name: "value", kind: "text" }, { name: "disabled", kind: "flag" }], parts: { kind: "field", value: "value", type: "number" },
  look: { mono: true, size: "size-control", color: "fg", padding: ["u-0", "u-1"], align: "end" }, states: [{ state: "disabled", look: { opacity: "alpha-5" } }] });
// The unit after the number.
const unit = part("sampleUnit", "text", { element: null, role: null, params: [{ name: "text", kind: "text" }], parts: { kind: "text", text: "text" },
  look: { wrap: "none", size: "size-small", color: "muted", padding: ["u-0", "u-4", "u-0", "u-1"] } });
// A step button of a stepper: its hover and its disabled state of the design (.c-step).
const step = part("sampleStep", "button", { element: "name", role: "button", behaviors: ["press"],
  params: [ELEMENT, { name: "label", kind: "text" }, { name: "disabled", kind: "flag" }], parts: { kind: "button", text: "label" },
  look: { wrap: "none", size: "size-lead", color: "fg2", padding: ["u-0", "u-6"] },
  states: [{ state: "hover", look: { color: "fg", background: "bg4" } }, { state: "disabled", look: { opacity: "alpha-4", cursor: "not-allowed" } }] });
// The sides around the number and the unit of a stepper (.set-num border-left and .set-unit-in border-right).
const sides = part("sampleSides", "row", { element: null, role: null, params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" },
  look: { border: { sides: ["left", "right"], color: "rule" } } });
const range = part("sampleRange", "range", { element: "name", role: "slider",
  params: [ELEMENT, { name: "value", kind: "number" }, { name: "min", kind: "number" }, { name: "max", kind: "number" }, { name: "label", kind: "text" }],
  parts: { kind: "range", value: "value", min: "min", max: "max", label: "label" },
  look: { height: "u-2", radius: "r-4", cursor: "pointer", track: "edge", fill: "rail", thumb: { diameter: "u-6", ring: "u-1", color: "rail", ringColor: "bg1", edge: "rail" } } });
const slider = part("sampleSlider", "row", { element: null, role: null, params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" },
  look: { align: "center", gap: "u-6" } });

const read = () => Object.fromEntries(readSpec({ components: [box("sampleBox", { width: "w-action" }), box("sampleStepper", {}), number, unit, step, sides, range, slider] },
  DECLARATION).map((component) => [component.name, component]));

test("the kinds hold the pieces of a stepper and of the box of a slider", () => {
  assert.deepEqual(Object.keys(read()), ["sampleBox", "sampleStepper", "sampleNumber", "sampleUnit", "sampleStep", "sampleSides", "sampleRange", "sampleSlider"]);
});

test("the page draws the number of a box at the end of its line, bare in its row, which draws the focus", () => {
  const pieces = read();
  const rules = css(pieces.sampleNumber);
  assert.ok(rules[0].startsWith("input.sample-number{box-sizing:border-box;font:inherit;letter-spacing:inherit;font-family:var(--font-mono);font-size:var(--size-control);padding:0 var(--u-1);")
    && rules[0].includes(";text-align:right;border:0;background:none;color:var(--fg)}"), rules.join("\n"));
  assert.ok(rules.includes("input.sample-number:focus{outline:none}") && !rules.some((rule) => rule.includes("box-shadow")), rules.join("\n"));
  assert.ok(css(pieces.sampleBox).some((rule) => rule.startsWith(".sample-box:focus-within{")), css(pieces.sampleBox).join("\n"));
  assert.ok(css(pieces.sampleSides).includes(".sample-sides{display:flex;border-right:var(--bw) solid var(--rule);border-left:var(--bw) solid var(--rule)}"),
    css(pieces.sampleSides).join("\n"));
  assert.ok(css(pieces.sampleStep).includes("button.sample-step:disabled{opacity:var(--alpha-4);cursor:not-allowed}"), css(pieces.sampleStep).join("\n"));
});

test("mygo draws the number of a box at the end of its line with no focus of its own", () => {
  const drawn = go(read().sampleNumber);
  assert.ok(drawn.includes(".TextAlign(ui.End)") && drawn.includes(".FocusRing(false)"), drawn);
  assert.ok(!drawn.includes("s.partFocus(field"), drawn);
  assert.ok(go(read().sampleBox).includes("partFocus"), go(read().sampleBox));
});

test("gpuikit draws the number of a box at the end of its line with no focus of its own", () => {
  const drawn = rust(read().sampleNumber);
  assert.ok(drawn.split("\n").includes("            state.set_text_align(gpui_kit::TextAlign::Right, cx);"), drawn);
  assert.ok(!drawn.includes("shadow(ring)") && !drawn.includes("part_focus(") && !drawn.includes("let focused"), drawn);
  // A bare field of no hover reads nothing of the window, so the render names it unused.
  assert.ok(drawn.includes("    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {"), drawn);
});

// The field of a text of the settings (.set-input): the height field-h and the radius set-r of the chrome, as the box of a select
// (F1987-7.70).
const input = part("sampleInput", "field", { element: "name", role: "textbox",
  params: [ELEMENT, { name: "now", kind: "text" }, { name: "placeholder", kind: "text", optional: true }], parts: { kind: "field", value: "now", type: "text", placeholder: "placeholder" },
  look: { font: "ui-font", size: "set-text", color: "fg", height: "field-h", padding: ["u-0", "set-input-pad"], border: "edge", background: "bg", radius: "set-r", placeholder: "muted" } });

test("a field takes a chrome metric for its height and its radius, which each host draws", () => {
  const [field] = readSpec({ components: [input] }, DECLARATION);
  assert.ok(css(field).some((line) => line.includes("height:var(--field-h)") && line.includes("border-radius:var(--set-r)")), css(field).join("\n"));
  assert.ok(go(field).includes(".Height(s.metrics.fieldH)") && go(field).includes(".Radius(s.metrics.setR)"), go(field));
  assert.ok(go(field).includes("s.edgeFocus(field, field.Focused(), s.metrics.setR, ring)"), go(field));
  const drawn = rust(field).split("\n").map((line) => line.trim());
  assert.ok(drawn.includes('.h(declarations().length("field-h"))') && drawn.includes('.rounded(declarations().length("set-r"))'), rust(field));
});

// The field of a text of the settings focused and invalid (.c-input:focus, .c-input.invalid:focus of the design): the focus draws its line
// as the border of the field and its ring outside it, and an invalid field keeps the border no and rings in no at set-err-ring-mix
// (F1987-6.38).
const invalid = { ...input, name: "sampleInvalid", targets: { page: { class: "sample-invalid" } },
  params: [...input.params, { name: "invalid", kind: "flag" }],
  modifiers: [{ modifier: "invalid", look: { border: "no", ring: { alpha: "set-err-ring-mix", of: "no" } } }],
  states: [{ state: "hover", look: { border: { mix: "set-hover-edge-mix", of: "fg", with: "edge" } } }] };

test("a field draws the line of its focus as its border, and a modifier keeps its border and colors the ring", () => {
  const [field] = readSpec({ components: [invalid] }, DECLARATION);
  const rules = css(field);
  const focus = rules.indexOf("input.sample-invalid:focus{outline:none;border-color:var(--rail);box-shadow:0 0 0 var(--set-focus-ring) var(--acc-soft)}");
  const modifier = rules.findIndex((line) => line.startsWith("input.sample-invalid.sample-invalid--invalid{"));
  assert.ok(focus >= 0 && modifier > focus, rules.join("\n"));
  assert.ok(rules.includes("input.sample-invalid.sample-invalid--invalid:focus{box-shadow:0 0 0 var(--set-focus-ring) color-mix(in srgb, var(--no) var(--set-err-ring-mix), transparent)}"), rules.join("\n"));
  const drawn = go(field);
  const focused = drawn.indexOf("\tif field.Focused() {\n\t\tedge = s.palette.Rail\n\t}");
  assert.ok(focused >= 0 && drawn.indexOf("\tif invalid {") > focused, drawn);
  assert.ok(drawn.includes("s.edgeFocus(field, field.Focused(), s.metrics.setR, ring)"), drawn);
  const lines = rust(field).split("\n").map((line) => line.trim());
  assert.ok(lines.includes('let ring = crate::components::edge_ring(ring, declarations().length("set-focus-ring"));'), rust(field));
  assert.ok(lines.includes(".when(focused, |field| field.border_color(self.look.palette.rail))") || rust(field).includes("border_color(self.look.palette.rail)"), rust(field));
});

// The field of the view component kit (formField of components-form.js): one line or several lines of rows, a secret that masks one line,
// a maximum length and an accessible name, with no spell check and no autocomplete of the browser (F1987-6.39).
const kitField = { ...input, name: "sampleKitField", targets: { page: { class: "sample-kit-field", kit: "sampleKit" } }, family: "controls",
  params: [ELEMENT, { name: "now", kind: "text" }, { name: "secret", kind: "flag" }, { name: "rows", kind: "number", optional: true },
    { name: "placeholder", kind: "text", optional: true }, { name: "maxLength", kind: "number", optional: true }, { name: "label", kind: "text", optional: true }],
  parts: { kind: "field", value: "now", type: "text", placeholder: "placeholder", secret: "secret", lines: { rows: "rows", padding: "u-2" }, maxLength: "maxLength", label: "label" } };

test("a field of the kit takes a secret, lines, a maximum length and a label in each host", () => {
  const [field] = readSpec({ components: [kitField] }, DECLARATION);
  const page = write("page", "js")(field);
  for (const line of ['export function sampleKit(doc, { now = "", secret = false, rows = null, placeholder = null, maxLength = null, label = null } = {}) {',
    '  const el = doc.createElement(rows === null ? "input" : "textarea");', "    el.rows = rows;", "    sampleKitFieldFit(doc, el);",
    '  } else el.type = secret ? "password" : "text";', "  el.spellcheck = false;", '  el.autocomplete = "off";',
    "  if (maxLength !== null) cutAtLength(el, maxLength);", '  if (label !== null) el.setAttribute("aria-label", label);']) {
    assert.ok(page.split("\n").includes(line), `${line}\n${page}`);
  }
  assert.ok(!page.includes("dataset.expose"), page);
  const rules = css(field);
  assert.ok(rules.some((line) => line.startsWith(".sample-kit-field{")), rules.join("\n"));
  assert.ok(rules.includes("textarea.sample-kit-field{display:block;height:auto;padding-top:var(--u-2);padding-bottom:var(--u-2);line-height:var(--line-height);white-space:pre-wrap;overflow-wrap:anywhere;overflow:hidden;resize:vertical}"), rules.join("\n"));
  const drawn = go(field);
  assert.ok(drawn.includes("secret bool, rows, maxLength int"), drawn);
  assert.ok(drawn.includes("\tbase := ui.TextInputBase\n\tif rows >= 1 {\n\t\tbase = ui.TextAreaBase\n\t}\n\tfield := s.binder.Bound(base(c, now), name)\n\tif rows >= 1 {\n\t\tfield.Lines(rows, max(rows, rows))\n\t}"), drawn);
  assert.ok(drawn.includes("\tif secret {\n\t\tfield.Password()\n\t}") && drawn.includes("\tif maxLength > 0 {\n\t\tfield.MaxLength(maxLength)\n\t}") && drawn.includes("\tif label != \"\" {\n\t\tfield.Label(label)\n\t}"), drawn);
  const native = rust(field);
  assert.ok(native.includes("state.set_masked(true, window, cx)") && native.includes("secret: bool,"), native);
});

// The field of Text fills the width of its container (.c-input of the design: width 100%), and an input in a row of the page keeps its own
// width unless its minimum width is 0. The hover draws its border under the modifiers that draw a border and under each state of a flag; a
// modifier of the font alone keeps the hover, as a mono field of the settings shows it (F1987-7.73).
const filled = { ...invalid, name: "sampleFilled", targets: { page: { class: "sample-filled" } },
  params: [...invalid.params, { name: "mono", kind: "flag" }, { name: "disabled", kind: "flag" }],
  look: { ...invalid.look, width: "fill" },
  modifiers: [{ modifier: "mono", look: { font: "ui-mono-font", size: "set-text-sm" } }, ...invalid.modifiers],
  states: [...invalid.states, { state: "disabled", look: { opacity: "alpha-5", cursor: "not-allowed" } }] };

test("a field fills its container, and a modifier of the font alone keeps its hover", () => {
  const [field] = readSpec({ components: [filled] }, DECLARATION);
  const rules = css(field);
  const own = rules.find((line) => line.startsWith("input.sample-filled{")) ?? "";
  assert.ok(own.includes("width:var(--fill)") && own.includes("min-width:0"), rules.join("\n"));
  assert.ok(rules.some((line) => line.startsWith("input.sample-filled:hover:not(:focus):not(.sample-filled--invalid):not(:disabled){")), rules.join("\n"));
  const drawn = go(field);
  assert.ok(drawn.includes("\tif field.Hovered() && !field.Focused() && !invalid && !disabled {"), drawn);
  assert.ok(drawn.includes(".FillWidth()"), drawn);
  const native = rust(field);
  assert.ok(native.includes("let hover = hovered && !focused && !self.invalid && !self.disabled;"), native);
  assert.ok(native.includes(".w_full()"), native);
});

// The formatter of Rust breaks a call wider than its line at the arguments of the call that it holds, one a line, so the block of a field of
// a mixed ring and a mixed hover border passes rustfmt --check as written (F1987-7.74).
test("gpuikit writes the mixed ring and the mixed hover border of a field as the formatter breaks them", () => {
  const [field] = readSpec({ components: [filled] }, DECLARATION);
  const native = rust(field);
  assert.ok(native.includes(["            ring = crate::components::mix(", "                p.no,", '                declarations().share("set-err-ring-mix"),',
    "                crate::components::transparent(),", "            );"].join("\n")), native);
  assert.ok(native.includes(["                field.border_color(crate::components::mix(", "                    p.fg,",
    '                    declarations().share("set-hover-edge-mix"),', "                    p.edge,", "                ))"].join("\n")), native);
});

// An input of the page does not take the font of its place unless a rule says so, so the rule of a field starts with font:inherit and
// letter-spacing:inherit before its own font, as the hand group of the controls of settings.css did (F1987-7.75).
test("the page rule of a field takes the font of its place before its own font", () => {
  const [field] = readSpec({ components: [filled] }, DECLARATION);
  const own = css(field).find((line) => line.startsWith("input.sample-filled{")) ?? "";
  assert.ok(own.startsWith("input.sample-filled{box-sizing:border-box;font:inherit;letter-spacing:inherit;"), own);
  assert.ok(own.indexOf("font:inherit") < own.indexOf("font-family:"), own);
});

// A field of gpuikit takes the key of its item, so two fields of one element name in a list keep their own hover, mask and events, and
// a value hook, which the binder runs when a command sets the value of the element, as the Text of the settings takes it (F1987-7.76).
test("a gpuikit field takes the key of its item and a value hook", () => {
  const [field] = readSpec({ components: [kitField] }, DECLARATION);
  const native = rust(field);
  for (const line of ["    key: SharedString,", "    value: Option<crate::binder::Value>,", "    pub fn key(mut self, key: impl Into<SharedString>) -> Self {",
    "    pub fn on_value(mut self, value: crate::binder::Value) -> Self {",
    '                gpui_kit::ElementId::Name(format!("{}/{}/masked", self.name, self.key).into()),']) {
    assert.ok(native.split("\n").includes(line), `${line}\n${native}`);
  }
  const [filledField] = readSpec({ components: [filled] }, DECLARATION);
  const hovered = rust(filledField);
  assert.ok(hovered.includes('gpui_kit::ElementId::Name(format!("{}/{}/hover", self.name, self.key).into())'), hovered);
  assert.ok(hovered.includes("        match self.value {\n            Some(value) if !disabled => bound.on_value(value),\n            _ => bound,\n        }"), hovered);
});

// Every item of a window snapshot states whether its element is disabled (docs/spec/exposure.md#window-snapshot): a gpuikit field without
// a disabled flag always takes its text and states false, and a field with the flag states the flag.
test("a gpuikit field states its disabled state with or without a disabled flag", () => {
  const [plain] = readSpec({ components: [kitField] }, DECLARATION);
  assert.ok(rust(plain).includes("            .focus(&focus)\n            .disabled(false);\n        match self.value {"), rust(plain));
  const [flagged] = readSpec({ components: [filled] }, DECLARATION);
  assert.ok(rust(flagged).includes("            .focus(&focus)\n            .disabled(self.disabled);\n        match self.value {"), rust(flagged));
});

// A field of gpuikit that fills its container keeps a minimum width of 0, as the page rule of the field does, so a long text does not
// widen its row (F1987-7.78).
test("a gpuikit field that fills its container has a minimum width of 0", () => {
  const [field] = readSpec({ components: [filled] }, DECLARATION);
  const native = rust(field).split("\n").map((line) => line.trim());
  const at = native.indexOf(".w_full()");
  assert.ok(at >= 0 && native.includes(".min_w_0()"), native.join("\n"));
});

// A flag of a field that checks the value (parts check) is read in mygo from the value after the edit of the frame, so the field draws the
// look of a refused value in the frame of the key that typed it, never a frame late (F1987-7.79).
const checked = { ...filled, name: "sampleChecked", targets: { page: { class: "sample-checked" } }, parts: { ...filled.parts, check: "invalid" } };

test("a mygo field reads its checked flag from the value after the edit", () => {
  const [field] = readSpec({ components: [checked] }, DECLARATION);
  const drawn = go(field);
  assert.ok(drawn.includes("placeholder string, invalidOf func(string) bool, mono, disabled bool"), drawn);
  const base = drawn.indexOf("\tfield := s.binder.Bound(");
  const read = drawn.indexOf("\tinvalid := invalidOf != nil && invalidOf(*now)");
  assert.ok(base >= 0 && read > base && read < drawn.indexOf("\tif field.Hovered()"), drawn);
  assert.throws(() => readSpec({ components: [{ ...checked, parts: { ...checked.parts, check: "value" } }] }, DECLARATION), /check/);
});

// A framed row of the focus of a field (focusWithin "field") draws the focus of a field while an item holds it: its border in the edge of
// the focus and the ring outside it, as .c-stepper:focus-within of the design (docs/design/settings-projects-plugins.html:226) (F1987-7.80).
test("a framed row draws the focus of a field while an item holds the focus", () => {
  const [row] = readSpec({ components: [box("sampleFramed", { focusWithin: "field", radius: "set-r" })] }, DECLARATION);
  assert.ok(css(row).includes(".sample-framed:focus-within{outline:none;border-color:var(--rail);box-shadow:0 0 0 var(--set-focus-ring) var(--acc-soft)}"),
    css(row).join("\n"));
  const drawn = go(row);
  assert.ok(drawn.includes("\tif row.FocusWithin() {\n\t\trow.BorderColor(s.palette.Rail)\n\t}") && drawn.includes("s.edgeFocus(row, row.FocusWithin(), s.metrics.setR, s.palette.AccSoft)")
    && !drawn.includes("partFocus"), drawn);
  const native = rust(row);
  assert.ok(native.includes("row.border_color(p.rail)") && native.includes('.shadow(crate::components::edge_ring(\n                        p.acc_soft,\n                        self.look.length("set-focus-ring"),\n                    ))')
    && !native.includes("part_focus(&self.look)"), native);
  assert.throws(() => readSpec({ components: [box("sampleBad", { focusWithin: "ring" })] }, DECLARATION), /focusWithin/);
});

// The box of a stepper (.c-stepper of docs/design/settings-projects-plugins.html:225 and :231): a framed row of the field height that
// keeps its size, clips its items to its radius and dims at an alpha step while its flag disabled is set (F1987-7.81).
const stepperBox = () => part("sampleStepperBox", "row", { element: "name", role: "group",
  params: [ELEMENT, { name: "children", kind: "children" }, { name: "disabled", kind: "flag" }], parts: { kind: "row", children: "children" },
  look: { height: "field-h", fixed: true, clip: true, border: { sides: ALL, color: "edge" }, radius: "set-r", background: "bg", focusWithin: "field" },
  states: [{ state: "disabled", look: { opacity: "alpha-5" } }] });

test("a row of a stepper box draws its height, its clip and its disabled opacity in each host", () => {
  const [row] = readSpec({ components: [stepperBox()] }, DECLARATION);
  const rules = css(row);
  assert.ok(rules[0].includes("height:var(--field-h)") && rules[0].includes("overflow:hidden"), rules.join("\n"));
  assert.ok(rules.includes('.sample-stepper-box[aria-disabled="true"]{opacity:var(--alpha-5)}'), rules.join("\n"));
  const factory = write("page", "js")(row);
  assert.ok(factory.includes('root.setAttribute("aria-disabled", String(disabled));'), factory);
  const drawn = go(row);
  assert.ok(drawn.includes(".Height(s.metrics.fieldH)") && drawn.includes(".Clip()") && drawn.includes('\tif disabled {\n\t\trow.Opacity(s.step("alpha-5"))\n\t}'), drawn);
  const native = rust(row);
  assert.ok(native.includes('.h(self.look.length("field-h"))') && native.includes(".overflow_hidden()")
    && native.includes('.when(self.disabled, |row| {\n                row.opacity(self.look.opacity("alpha-5"))\n            })'), native);
  assert.throws(() => readSpec({ components: [{ ...stepperBox(), states: [{ state: "disabled", look: { color: "fg" } }] }] }, DECLARATION), /disabled/);
});

test("the plugin binding of a row takes its children as the children of its element, not as an attribute", () => {
  const [row] = readSpec({ components: [{ ...stepperBox(), family: "controls" }] }, DECLARATION);
  const element = TARGETS.find((each) => each.target === "plugin" && each.file("controls").endsWith("ui-elements.js")).write(row);
  assert.ok(element.includes('static observedAttributes = ["name", "disabled"];'), element);
});

// A step of the Stepper (.c-step of docs/design/settings-projects-plugins.html:227) centers its glyph in its width and in the height of
// its box: a button part of no box takes align center (F1987-7.81).
test("a button part of no box centers its label in each host", () => {
  const [button] = readSpec({ components: [{ ...step, look: { ...step.look, padding: undefined, width: "w-step", align: "center" } }] }, DECLARATION);
  assert.ok(css(button)[0].includes("text-align:center") && css(button)[0].includes("width:var(--w-step)"), css(button).join("\n"));
  assert.ok(go(button).includes(`.Cursor(ui.CursorPointer).Width(s.step("w-step")).AlignItems(ui.Center).Justify(ui.Center)`) && !go(button).includes("ui.Text(c, label).Width"), go(button));
  const native = rust(button);
  assert.ok(native.includes(".items_center()\n") && native.includes(".justify_center()\n"), native);
  assert.throws(() => readSpec({ components: [{ ...unit, look: { ...unit.look, align: "center" } }] }, DECLARATION), /needs a box/);
});

// The number of a Stepper is a spin button (docs/spec/hosts.md, Number): its role is spinbutton and the keys Up and Down step it in each
// host, as the arrows step an input of the type number on the page (F1987-7.83).
test("a field of the role spinbutton steps on Up and Down in each host", () => {
  const spin = { ...number, name: "sampleSpin", role: "spinbutton" };
  const [field] = readSpec({ components: [spin] }, DECLARATION);
  const drawn = go(field);
  assert.ok(drawn.includes("bool) (ui.Element, int) {") && drawn.includes("\tfield.Role(ui.RoleStepper)")
    && drawn.includes("\tif field.Shortcut(0, ui.KeyUp) {\n\t\tstep = 1\n\t}") && drawn.includes("\tif field.Shortcut(0, ui.KeyDown) {\n\t\tstep = -1\n\t}")
    && drawn.includes("\treturn field, step"), drawn);
  const native = rust(field);
  assert.ok(native.includes('.role("spinbutton")') && !native.includes('.role("textbox")') && native.includes("gpui_kit::base::NumberInput::new(&self.state)")
    && native.includes(".stepper(false)") && native.includes("    pub fn on_step(mut self, step: crate::components::Step) -> Self {")
    // Step is a type of the component set that runs its hook, so the component file exports no alias of a GPUI type (F1987-37.06).
    && native.includes("number.on_step(move |action, window, cx| step.run(action, window, cx))"), native);
  assert.ok(!go(readSpec({ components: [number] }, DECLARATION)[0]).includes("RoleStepper"));
  assert.throws(() => readSpec({ components: [{ ...spin, parts: { ...spin.parts, type: "text" } }] }, DECLARATION), /spinbutton/);
});

// The box of a Stepper is a group labelled by the label of its setting, not by its element name (F1987-7.83).
test("a row of a label is labelled by it in each host", () => {
  const labelled = { ...stepperBox(), params: [...stepperBox().params, { name: "label", kind: "text" }], parts: { kind: "row", children: "children", label: "label" } };
  const [row] = readSpec({ components: [labelled] }, DECLARATION);
  assert.ok(go(row).includes(".Role(ui.RoleGroup).Label(label)") && go(row).includes("label string"), go(row));
  const native = rust(row);
  assert.ok(native.includes('.role("group")\n            .text(self.label)') || native.includes('.role("group").text(self.label)'), native);
  const factory = write("page", "js")(row);
  assert.ok(factory.includes('root.setAttribute("role", "group");') && factory.includes('root.setAttribute("aria-label", label);'), factory);
  assert.ok(go(readSpec({ components: [stepperBox()] }, DECLARATION)[0]).includes(".Role(ui.RoleGroup).Label(name)"));
  assert.throws(() => readSpec({ components: [{ ...labelled, params: stepperBox().params }] }, DECLARATION), /label/);
});

// The value box of a Slider (.c-num-w of docs/design/settings-projects-plugins.html:222 around a .c-input) draws the hover of a field on
// its frame: its border in fg mixed with the edge while the pointer is over it, not while it is disabled, and under the focus of a field,
// which draws over it (F1987-7.84).
test("a framed row draws the hover of a field under its focus in each host", () => {
  const hover = { state: "hover", look: { border: { mix: "set-hover-edge-mix", of: "fg", with: "edge" } } };
  const hovered = { ...stepperBox(), params: [...stepperBox().params, { name: "item", kind: "item" }], states: [hover, ...stepperBox().states] };
  const [row] = readSpec({ components: [hovered] }, DECLARATION);
  const rules = css(row);
  const at = rules.indexOf('.sample-stepper-box:hover:not([aria-disabled="true"]){border-color:color-mix(in srgb, var(--fg) var(--set-hover-edge-mix), var(--edge))}');
  assert.ok(at > 0 && at < rules.findIndex((rule) => rule.startsWith(".sample-stepper-box:focus-within")), rules.join("\n"));
  const drawn = go(row);
  const over = drawn.indexOf('\tif row.Hovered() && !disabled {\n\t\trow.BorderColor(mixed(s.palette.Fg, s.palette.Edge, s.chromePercent("set-hover-edge-mix")))\n\t}');
  assert.ok(over > 0 && over < drawn.indexOf("\tif row.FocusWithin() {"), drawn);
  const native = rust(row);
  assert.ok(native.includes('ElementId::Name(format!("{}/{}/hover", self.name, self.item).into())') && native.includes("let hover = hovered && !self.disabled;")
    && native.includes(".on_hover(on_hover)") && native.indexOf(".when(hover, |row|") > 0 && native.indexOf(".when(hover, |row|") < native.indexOf(".when(within, |row|"), native);
  assert.throws(() => readSpec({ components: [{ ...hovered, states: [{ state: "hover", look: { color: "fg" } }] }] }, DECLARATION), /hover/);
  assert.throws(() => readSpec({ components: [{ ...hovered, look: { ...hovered.look, border: undefined, focusWithin: undefined } }] }, DECLARATION), /hover/);
});
