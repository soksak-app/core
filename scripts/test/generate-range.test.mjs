// Tests of the range of scripts/generate-components.mjs (F1987-6.10): a number between two bounds that the person drags on a track, as the
// Slider of the settings draws it (packages/workbench/settings.css .set-range, mygo drawSlider, gpuikit Slider of components_controls.rs).

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const FOCUS = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/cases/part-focus.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const refused = (component, pattern) => assert.throws(() => read(component), pattern);

// The range of the settings: a track of the height u-2 and the radius r-4 in edge, filled in rail up to the value, and a thumb of the
// diameter u-6 in rail inside a ring of u-1 in bg1 and a line of bw in rail; disabled, it draws the opacity alpha-4 and the cursor
// not-allowed, as the design .c-range:disabled draws them.
const range = (extra = {}) => ({
  name: "sampleRange",
  family: "settings",
  summary: "a sample range",
  element: "name",
  role: "slider",
  params: [{ name: "name", kind: "element" }, { name: "value", kind: "number" }, { name: "min", kind: "number" }, { name: "max", kind: "number" },
    { name: "step", kind: "number", default: 1 }, { name: "label", kind: "text" }, { name: "disabled", kind: "flag" }],
  parts: { kind: "range", value: "value", min: "min", max: "max", step: "step", label: "label" },
  look: { height: "u-2", radius: "r-4", minWidth: "w-action", cursor: "pointer", track: "edge", fill: "rail",
    thumb: { diameter: "u-6", ring: "u-1", color: "rail", ringColor: "bg1", edge: "rail" } },
  states: [{ state: "disabled", look: { opacity: "alpha-4", cursor: "not-allowed" } }],
  behaviors: [],
  targets: { page: { class: "sample-range" } },
  ...extra,
});

// The look of the Slider of the settings in its chrome metrics, on which the three hosts agree: the track set-range-h, set-range-r and
// set-range-min-w, the thumb set-range-thumb with the ring set-range-thumb-ring.
const METRIC_LOOK = { ...range().look, height: "set-range-h", radius: "set-range-r", minWidth: "set-range-min-w",
  thumb: { ...range().look.thumb, diameter: "set-range-thumb", ring: "set-range-thumb-ring" } };

test("the reader takes a range of number parameters with a label, the role slider and the look of a range", () => {
  assert.equal(read(range()).parts.kind, "range");
  const look = range().look;
  refused(range({ parts: { ...range().parts, value: "label" } }), /its range value label is no number parameter/);
  refused(range({ parts: { ...range().parts, step: "name" } }), /its range step name is no number parameter/);
  refused(range({ parts: { ...range().parts, label: "min" } }), /its range label min is no text parameter/);
  refused(range({ role: "heading", level: 2 }), /a range part needs the role slider/);
  refused({ ...range(), parts: { kind: "text", text: "label" }, look: { color: "fg" }, states: [], params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }] },
    /the role slider needs a range part/);
  refused(range({ params: [...range().params, { name: "extra", kind: "number" }] }), /the number parameter extra is read by no range/);
  refused(range({ params: [...range().params.slice(0, 4), { name: "step", kind: "number", default: "1" }, ...range().params.slice(5)] }),
    /the number parameter step defaults to 1, which is no number/);
  refused(range({ look: { ...look, height: "r-2" } }), /the look height r-2 is no step u- of the scale and no chrome metric/);
  refused(range({ look: { ...look, radius: "u-2" } }), /the look radius u-2 is no step r- of the scale and no chrome metric/);
  refused(range({ look: { ...look, minWidth: "w-nope" } }), /the look minWidth w-nope is no step w- of the scale and no chrome metric/);
  refused(range({ look: { ...look, minWidth: "set-range-nope" } }), /the look minWidth set-range-nope is no step w- of the scale and no chrome metric/);
  refused(range({ look: { ...look, cursor: "grab" } }), /the look cursor grab is not pointer/);
  refused(range({ look: { ...look, track: "nope" } }), /the look track color nope is no color parameter and no theme token/);
  refused(range({ look: { ...look, thumb: { ...look.thumb, diameter: "size-2" } } }), /the look thumb diameter size-2 is no step u- of the scale and no chrome metric/);
  refused(range({ look: { ...look, thumb: { ...look.thumb, ring: "nope" } } }), /the look thumb ring nope is no step u- of the scale and no chrome metric/);
  refused(range({ look: { ...look, thumb: { ...look.thumb, shadow: "rail" } } }), /the look thumb has the unknown field shadow/);
  refused(range({ look: { ...look, color: "fg" } }), /the look has the unknown field color/);
  refused(range({ states: [{ state: "hover", look: { opacity: "alpha-4" } }] }), /a range has no state hover/);
  refused(range({ states: [{ state: "disabled", look: { color: "muted" } }] }), /the state disabled of a range draws only opacity and cursor/);
  refused(range({ modifiers: [{ modifier: "disabled", look: { color: "muted" } }], states: [] }), /a range has no modifier/);
  // Each length may name a declared chrome metric, as the Slider of the settings keeps its set-range metrics (F1987-6.13).
  assert.equal(read(range({ look: METRIC_LOOK })).look.thumb.diameter, "set-range-thumb");
  // A range without a step and without a thumb edge is a range too.
  const { step: _step, ...parts } = range().parts;
  const { edge: _edge, ...thumb } = look.thumb;
  assert.equal(read(range({ parts, params: range().params.filter((param) => param.name !== "step"), look: { ...look, thumb } })).parts.step, undefined);
});

test("the page draws a range as an input of the type range with its bounds, its step, its value, its label and its fill", () => {
  assert.equal(write("page", "js")(read(range())), [
    "/** Creates a sample range in the document doc, showing value from min to max, exposed as the element name. */",
    "export function sampleRangeElement(doc, { name, value, min, max, step = 1, label, disabled = false } = {}) {",
    '  const el = doc.createElement("input");',
    '  el.className = "sample-range";',
    '  el.type = "range";',
    "  el.disabled = disabled;",
    "  el.dataset.expose = name;",
    '  el.setAttribute("aria-label", label);',
    "  Object.assign(el, { min: String(min), max: String(max), step: String(step), value: String(value) });",
    "  // The fill runs to the share of the value in the range, at each input too.",
    '  const fill = () => el.style.setProperty("--fill-to", `${((Number(el.value) - min) / (max - min)) * 100}%`);',
    "  fill();",
    '  el.addEventListener("input", fill);',
    "  return el;",
    "}",
  ].join("\n"));
});

test("the page draws the track, the fill and the thumb of a range, its disabled state and the focus of a part by the keys", () => {
  assert.deepEqual(write("page", "css")(read(range())).split("\n"), [
    "input.sample-range{flex:1 1 auto;min-width:var(--w-action);height:var(--u-2);margin:0;border-radius:var(--r-4);background-color:var(--edge);"
      + "background-image:linear-gradient(var(--rail), var(--rail));background-repeat:no-repeat;background-size:var(--fill-to) var(--fill);cursor:pointer;appearance:none}",
    "input.sample-range::-webkit-slider-thumb{width:var(--u-6);height:var(--u-6);border:var(--u-1) solid var(--bg1);border-radius:var(--circle);"
      + "background:var(--rail);box-shadow:0 0 0 var(--bw) var(--rail);-webkit-appearance:none}",
    "input.sample-range:disabled{opacity:var(--alpha-4);cursor:not-allowed}",
    `input.sample-range:focus-visible{outline:var(--${FOCUS.edgeWidth}) solid var(--${FOCUS.edge});outline-offset:0;`
      + `box-shadow:0 0 0 calc(var(--${FOCUS.edgeWidth}) + var(--${FOCUS.width})) var(--${FOCUS.ring})}`,
  ]);
});

test("mygo draws a range as a slider of the value that the caller keeps, painted as the track, the fill and the thumb", () => {
  assert.equal(write("mygo", "go")(read(range())), [
    "// sampleRange draws a sample range, a range of value from min to max on a track in edge filled in rail up to the value, with a thumb in",
    "// rail. It is the element name; the caller keeps value and reads the range that it returns.",
    "func (s *Shell) sampleRange(c *ui.Context, name string, value *float64, min, max, step float64, label string, disabled bool) ui.Element {",
    '\theight, radius, thumb, ring := s.step("u-2"), s.step("r-4"), s.step("u-6"), s.step("u-1")',
    "\t// The range is as tall as its track, and takes the pointer over the thumb that stands out of it.",
    "\treach := (thumb - height) / 2",
    '\tslider := s.binder.Bound(ui.SliderBase(c, value, min, max), name).Step(step).Label(label).Grow(1).MinWidth(s.step("w-action")).Height(height).'
      + "HitOutset(reach).PaddingX(thumb / 2).Cursor(ui.CursorPointer).Disabled(disabled).DimDisabled(false)",
    "\tshare := float32((*value - min) / (max - min))",
    "\tslider.Draw(func(p *ui.Painter, r ui.Rect) {",
    "\t\t// The track, and its part up to the value.",
    "\t\tp.Fill(r, s.palette.Edge, radius)",
    "\t\tp.Fill(ui.Rect{X: r.X, Y: r.Y, W: r.W * share, H: r.H}, s.palette.Rail, radius)",
    "\t\t// The thumb moves inside the track: its center runs from half its diameter after the start to half its diameter before the end.",
    "\t\tcx, cy := r.X+(r.W-thumb)*share+thumb/2, r.Y+r.H/2",
    "\t\tcircle := func(d float32, color ui.Color) {",
    "\t\t\tp.Fill(ui.Rect{X: cx - d/2, Y: cy - d/2, W: d, H: d}, color, d/2)",
    "\t\t}",
    "\t\tcircle(thumb+2*s.palette.BorderWidth, s.palette.Rail)",
    "\t\tcircle(thumb, s.palette.Bg1)",
    "\t\tcircle(thumb-2*ring, s.palette.Rail)",
    "\t})",
    "\tif disabled {",
    '\t\tslider.Opacity(s.step("alpha-4")).Cursor(ui.CursorNotAllowed)',
    "\t}",
    "\ts.partFocus(slider, slider.FocusVisible(), radius)",
    "\treturn slider",
    "}",
  ].join("\n"));
});

test("gpuikit draws a range as the slider of the state that the caller keeps, with a track, a fill and a thumb", () => {
  const drawn = write("gpuikit", "rust")(read(range())).split("\n");
  for (const line of [
    "pub struct SampleRange {",
    "    state: gpui_kit::Entity<gpui_kit::base::slider::SliderState>,",
    "        state: &gpui_kit::Entity<gpui_kit::base::slider::SliderState>,",
    "            state: state.clone(),",
    "        let id = gpui_kit::ElementId::Name(self.name.clone());",
    "        let focus = crate::components::part_focus_handle(id, !self.disabled, window, cx);",
    "        let ringed = focus.is_focused(window) && window.last_input_was_keyboard();",
    "        let ring = crate::components::part_focus(&self.look);",
    "        let share = self.state.read(cx).percentage().end;",
    '        let height = self.look.step("u-2");',
    '        let radius = self.look.step("r-4");',
    '        let thumb = self.look.step("u-6");',
    "        let range = gpui_kit::base::slider::Slider::new(&self.state)",
    "            .disabled(self.disabled)",
    "            .when(!self.disabled, |range| range.track_focus(&focus))",
    "            .accessibility_label(self.label.clone())",
    "            .flex_1()",
    '            .min_w(self.look.step("w-action"))',
    "            .h(height)",
    "            .rounded(radius)",
    "            .cursor_pointer()",
    "            .when(self.disabled, |range| {",
    '                    .opacity(self.look.opacity("alpha-4"))',
    "                    .cursor_not_allowed()",
    "            .when(ringed, |range| range.shadow(ring))",
    "                gpui_kit::base::slider::SliderTrack::new(&self.state)",
    "                    .px(thumb / 2.)",
    "                    .bg(self.look.palette.edge)",
    "                            .w(gpui_kit::relative(share))",
    "                            .bg(self.look.palette.rail),",
    "                                    .left(gpui_kit::relative(share))",
    "                                    .ml(-thumb / 2.)",
    "                                    .top((height - thumb) / 2.)",
    "                                    .size(thumb)",
    "                                    .rounded_full()",
    '                                    .border(self.look.step("u-1"))',
    "                                    .border_color(self.look.palette.bg1)",
    "                                    .bg(self.look.palette.rail)",
    "                                    .shadow(crate::components::edge_ring(",
    "        Bound::new(self.binder, self.name, range)",
    '            .role("slider")',
    "            .focus(&focus)",
    "            .disabled(self.disabled)",
  ]) assert.ok(drawn.includes(line), `${line}\n---\n${drawn.join("\n")}`);
});

// The custom element of a range takes its numbers as attributes, a number as Number of its attribute and its default without one.
test("the custom element of a range draws the page factory of the range with its numbers", () => {
  const component = read(range({ family: "controls" }));
  const drawn = write("plugin", "js")(component);
  for (const part of [
    '  get step() { const value = this.getAttribute("step"); return value === null ? 1 : Number(value); }',
    '  set step(value) { this.setAttribute("step", String(value)); }',
    '  get min() { const value = this.getAttribute("min"); return value === null ? 0 : Number(value); }',
    "    return shapes.sampleRangeElement(doc, { name: this.name, value: this.value, min: this.min, max: this.max, step: this.step, label: this.label, disabled: this.disabled });",
  ]) assert.ok(drawn.includes(part), `${part}\n---\n${drawn}`);
  const typed = TARGETS.filter((each) => each.target === "plugin")[1].write(component);
  assert.ok(typed.includes("  value: number;") && typed.includes("  disabled: boolean;"), typed);
});

// A range of chrome metrics draws them in each host as the Slider of the settings reads them: the page through var(), mygo from the
// metrics that readMetrics of its shell reads, and gpuikit through length of the frame look, at the frame factor as a step (F1987-6.13).
test("each host draws the chrome metrics of a range: the page by var, mygo from the metrics of its shell, gpuikit by length", () => {
  const component = read(range({ look: METRIC_LOOK }));
  const css = write("page", "css")(component);
  for (const name of ["set-range-h", "set-range-r", "set-range-min-w", "set-range-thumb", "set-range-thumb-ring"]) assert.ok(css.includes(`var(--${name})`), css);
  const go = write("mygo", "go")(component);
  for (const line of [
    "\theight, radius, thumb, ring := s.metrics.setRangeH, s.metrics.setRangeR, s.metrics.setRangeThumb, s.metrics.setRangeThumbRing",
    ".MinWidth(s.metrics.setRangeMinW)",
  ]) assert.ok(go.includes(line), `${line}\n---\n${go}`);
  const shell = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/shell.go"), "utf8");
  for (const [name, field] of [["set-range-h", "setRangeH"], ["set-range-r", "setRangeR"], ["set-range-min-w", "setRangeMinW"], ["set-range-thumb", "setRangeThumb"],
    ["set-range-thumb-ring", "setRangeThumbRing"]]) assert.ok(shell.includes(`\tread("${name}", &m.${field})\n`), `shell.go reads no ${name} into ${field}`);
  const rust = write("gpuikit", "rust")(component).split("\n");
  for (const line of [
    '        let height = self.look.length("set-range-h");',
    '        let radius = self.look.length("set-range-r");',
    '        let thumb = self.look.length("set-range-thumb");',
    '            .min_w(self.look.length("set-range-min-w"))',
    '                                    .border(self.look.length("set-range-thumb-ring"))',
  ]) assert.ok(rust.includes(line), `${line}\n---\n${rust.join("\n")}`);
});

// A value that the commands set runs the change of a range only while the range is not disabled, as a disabled field takes no value
// hook: a disabled control takes no press, so a disabled Slider takes no value from an element request (docs/spec/settings.md#controls,
// F1987-58.02).
test("gpuikit gives a disabled range no value hook", () => {
  const drawn = write("gpuikit", "rust")(read(range({ parts: { ...range().parts, change: "change" } })));
  assert.ok(drawn.includes("        match self.change {\n            Some(change) if !self.disabled => bound.on_value(Rc::new("), drawn);
  assert.ok(drawn.includes("            _ => bound,\n        }"), drawn);
});
