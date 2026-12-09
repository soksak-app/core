// The select of the components spec (F1987-6.19, docs/spec/host-parity.md#components-from-one-spec): a box of the role combobox that
// shows the chosen choice of an options parameter and its chevron, and the list of the role listbox of an option per choice, as the
// Select of the settings and .c-select, .c-pop and .c-opt of the design (docs/design/settings-projects-plugins.html lines 204-216).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

/** The parts of a select of the values of the Select of the settings (.set-select, .set-pop, .set-opt of settings.css). */
const parts = (change = {}) => ({
  kind: "select",
  options: "options",
  now: "now",
  chevron: { icon: "settings-down", stroke: "select", size: "set-menu-icon", color: "muted" },
  list: {
    look: { padding: ["u-2"], border: "edge", radius: "set-pop-r", background: "card", maxHeight: "set-pop-max-h",
      shadow: "set-pop-shadow", gap: "set-pop-gap", edge: "set-pop-edge" },
  },
  item: {
    element: "option",
    look: { height: "field-h", padding: ["u-0", "set-input-pad", "u-0", "set-opt-pad-start"], gap: "set-btn-gap", radius: "set-r-chip", color: "fg" },
    check: { icon: "settings-check", stroke: "select", size: "set-menu-icon", color: "rail" },
    hint: { font: "ui-mono-font", size: "set-text-xs", color: "muted", gap: "set-opt-hint-gap" },
    states: [{ state: "highlighted", look: { background: "acc-soft" } }],
  },
  ...change,
});

/** A select of the settings: a box of the field height, the hover and the open list on its border, and a disabled opacity. */
const select = (change = {}, look = {}) => ({
  name: "sampleSelect",
  family: "controls",
  summary: "a sample select",
  element: "name",
  role: "combobox",
  params: [{ name: "name", kind: "element" }, { name: "option", kind: "element" }, { name: "label", kind: "text", optional: true },
    { name: "options", kind: "options" }, { name: "now", kind: "value", optional: true }, { name: "disabled", kind: "flag" }],
  parts: parts(),
  look: { height: "field-h", padding: ["u-0", "u-4", "u-0", "set-input-pad"], gap: "u-4", radius: "set-r", border: "edge", background: "bg",
    color: "fg", font: "ui-font", size: "set-text", ...look },
  states: [
    { state: "hover", look: { border: { mix: "set-hover-edge-mix", of: "fg", with: "edge" } } },
    { state: "expanded", look: { border: "rail", ring: { color: "acc-soft", width: "set-focus-ring" } } },
    { state: "disabled", look: { opacity: "set-input-disabled-opacity", cursor: "not-allowed" } },
  ],
  behaviors: ["press"],
  targets: { page: { class: "sample-select", list: "sample-pop", item: "sample-opt" } },
  ...change,
});

const read = (component) => readSpec({ components: [component] }, DECLARATION);
/** The count of components that the reader takes of component, an assertion when it refuses it. */
const taken = (component) => {
  let components = [];
  assert.doesNotThrow(() => {
    components = read(component);
  });
  return components.length;
};

test("the reader takes a select of a box, a chevron, a list and an option of chrome metrics and theme colors", () => {
  assert.equal(taken(select()), 1);
  // A choice of a select may hold a hint, a text that its option shows at its end.
  const params = select().params.map((param) => (param.name === "options" ? { ...param, default: [{ value: "a", text: "A", hint: "⌘1" }] } : param));
  assert.equal(taken(select({ params })), 1);
  // A select of no disabled state and no hover is a select too.
  assert.equal(taken(select({ params: select().params.slice(0, 5), states: [select().states[1]] })), 1);
});

// A mix of a chrome share is drawn on every host as a mix at the share of the metric, as the hovered box of a select takes fg at
// set-hover-edge-mix in the edge (F1987-6.20).
test("a mix of a chrome share is drawn as the share of the metric on every host", () => {
  const family = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/controls.json"), "utf8"));
  const value = family.components.find((each) => each.name === "controlsValue");
  const component = { ...value, look: { ...value.look, color: { mix: "set-hover-edge-mix", of: "fg", with: "edge" } } };
  assert.equal(taken(component), 1);
  const [read] = readSpec({ components: [component] }, DECLARATION);
  const write = (target, at = 0) => generator.TARGETS.filter((each) => each.target === target)[at].write(read);
  assert.ok(write("page", 1).includes("color:color-mix(in srgb, var(--fg) var(--set-hover-edge-mix), var(--edge))"), write("page", 1));
  assert.ok(write("mygo").includes('mixed(s.palette.Fg, s.palette.Edge, s.chromePercent("set-hover-edge-mix"))'), write("mygo"));
  assert.ok(write("gpuikit").includes('crate::components::mix(self.look.palette.fg, declarations().share("set-hover-edge-mix"), self.look.palette.edge)'), write("gpuikit"));
});

test("the reader refuses a select whose parts, looks or states are not those of a select", () => {
  const params = select().params;
  const part = (change) => select({ parts: parts(change) });
  const item = (change) => part({ item: { ...parts().item, ...change } });
  const list = (change) => part({ list: { look: { ...parts().list.look, ...change } } });
  const state = (at, look) => select({ states: select().states.map((each, index) => (index === at ? { ...each, look } : each)) });
  for (const [component, refusal] of [
    [part({ options: "label" }), /its select shows label, which is no options parameter/],
    [part({ now: "label" }), /its select chooses label, which is no value parameter/],
    [select({ params: params.map((param) => (param.name === "options" ? { ...param, default: [{ value: "a", text: "A" }] } : param.name === "now" ? { ...param, default: "b" } : param)) }), /now b is no value of the options/],
    [select({ params: params.map((param) => (param.name === "options" ? { ...param, default: [{ value: "a", text: "A", hint: 1 }] } : param)) }), /the options hold the hint 1 of a, which is no text/],
    [part({ size: "u-2" }), /the part has the unknown field size/],
    [part({ item: undefined }), /its select has no item/],
    [item({ element: "name" }), /the element name of its item is no other parameter of the kind element/],
    [item({ element: "label" }), /the element label of its item is no other parameter of the kind element/],
    [select({ role: "button" }), /a select needs the role combobox/],
    [part({ chevron: undefined }), /its select has no chevron/],
    [part({ chevron: { ...parts().chevron, icon: "no-such-icon" } }), /the chevron icon no-such-icon is no declared icon/],
    [part({ chevron: { ...parts().chevron, stroke: "1.1" } }), /the chevron stroke 1.1 is no named stroke of iconStrokes/],
    [part({ chevron: { ...parts().chevron, size: "no-such-metric" } }), /no-such-metric, which is no chrome metric/],
    [part({ chevron: { ...parts().chevron, color: "nocolor" } }), /the chevron color nocolor is no color parameter and no theme token/],
    [part({ chevron: { ...parts().chevron, box: "0 0 24 24" } }), /the chevron has the unknown field box/],
    [part({ list: undefined }), /its select has no list/],
    [list({ width: "w-control" }), /the list look has the unknown field width/],
    [list({ maxHeight: "260px" }), /the list look maxHeight 260px is no step u- of the scale and no chrome metric/],
    [list({ edge: undefined }), /the list look needs padding, border, radius, background, maxHeight, shadow, gap and edge/],
    [list({ shadow: { y: "set-pop-shadow-y", blur: "set-pop-shadow-blur", color: "fg" } }), /the list look shadow is no name of a declared shadow/],
    [list({ shadow: "set-pop-gap" }), /the list look shadow set-pop-gap names no declared shadow of the chrome metrics set-pop-gap-y, set-pop-gap-blur and set-pop-gap-opacity/],
    [state(0, { border: { mix: "set-pop-gap", of: "fg", with: "edge" } }), /the state hover border color mix set-pop-gap is no step mix- of the scale and no chrome share/],
    [list({ background: "nocolor" }), /the list look background color nocolor is no color parameter and no theme token/],
    [item({ look: { ...parts().item.look, weight: "weight-strong" } }), /the item look has the unknown field weight/],
    [item({ check: undefined }), /its select item has no check/],
    [item({ check: { ...parts().item.check, icon: "no-such-icon" } }), /the item check icon no-such-icon is no declared icon/],
    [item({ hint: { ...parts().item.hint, gap: "16px" } }), /the item hint gap 16px is no step u- of the scale and no chrome metric/],
    [item({ states: [{ state: "hover", look: { background: "acc-soft" } }] }), /the item of a select has the state hover/],
    [item({ states: [{ state: "highlighted", look: { color: "fg" } }] }), /the item state highlighted has the unknown field color/],
    [select({}, { underline: true }), /the look has the unknown field underline/],
    [state(0, { color: "fg" }), /the state hover of a select draws only border/],
    [state(1, { border: "rail" }), /the state expanded of a select draws a border and a ring/],
    [state(1, { border: "rail", ring: { color: "acc-soft", width: "3px" } }), /the state expanded ring width 3px is no step u- of the scale and no chrome metric/],
    [state(2, { opacity: "set-input-pad", cursor: "not-allowed" }), /the state disabled opacity set-input-pad is no step alpha- of the scale and no chrome ratio/],
    [state(2, { opacity: "alpha-3", cursor: "pointer" }), /the state disabled cursor pointer is not not-allowed/],
    [select({ states: [...select().states, { state: "checked", look: {} }] }), /a select has the state checked/],
    [select({ params: params.slice(0, 5) }), /the state disabled needs the flag parameter disabled/],
    [select({ modifiers: [{ modifier: "disabled", look: { color: "fg" } }] }), /a select has no modifier/],
    [select({ targets: { page: { class: "sample-select", list: "sample-pop" } } }), /a select names the classes of its list and its option on the page, list and item/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
  // The role combobox is the role of a select only.
  const button = { ...select(), params: params.slice(0, 3).map((param) => (param.name === "label" ? { name: "label", kind: "text" } : param)),
    parts: { kind: "button", text: "label" }, look: {}, states: [] };
  assert.throws(() => read(button), /the role combobox needs the part select/);
});

/** The text that the writer of target at index writes for the sample select, an assertion when it refuses it. */
const writtenBy = (target, index = 0) => {
  let text = "";
  assert.doesNotThrow(() => {
    text = generator.TARGETS.filter((each) => each.target === target)[index].write(read(select())[0]);
  });
  return text;
};

// mygo draws a select on ui.SelectBase of its fork (ui/base.go): the box of the role combobox, the list placed by the library with the gap
// as its top margin and the edge as AttachEdgeMargin, the round move of the arrows by Highlight, Tab, and the command on Changed
// (F1987-6.22).
test("mygo writes a select on ui.SelectBase with the look, the keys and the placement of the spec, reporting and never panicking", () => {
  const go = writtenBy("mygo");
  for (const part of [
    "func (s *Shell) sampleSelect(c *ui.Context, name string, option string, label string, item string, options []RadioChoice, now *string, disabled bool, command string, press func(value string) map[string]any) ui.Element {",
    's.partError("sampleSelect: the options are empty")',
    's.partError("sampleSelect: now " + *now + " is no value of the options")',
    "run := s.binder.Control(c, name, command, item)",
    "selector := ui.SelectBase(c, &value)",
    "trigger := s.binder.Bound(selector.Trigger, name).Role(ui.RoleComboBox)",
    'edge = mixed(s.palette.Fg, s.palette.Edge, s.chromePercent("set-hover-edge-mix"))',
    "edge = s.palette.Rail",
    's.selectFocus(trigger, open, trigger.FocusVisible(), s.metrics.setR, s.palette.AccSoft, s.metrics.setFocusRing)',
    'trigger.Disabled(true).DimDisabled(false).Opacity(float32(s.options.Declared.ChromeNumber("set-input-disabled-opacity", ""))).Cursor(ui.CursorNotAllowed)',
    "selector.Highlight(options[(*at+1)%len(options)].Value)",
    "selector.Highlight(options[(*at+len(options)-1)%len(options)].Value)",
    "selector.SetOpen(false)",
    'Shadow(0, s.metrics.setPopShadowY, s.metrics.setPopShadowBlur, 0, ui.RGBA(0, 0, 0, float32(s.options.Declared.ChromeNumber("set-pop-shadow-opacity", ""))))',
    ".AttachEdgeMargin(s.metrics.setPopEdge).Margin(s.metrics.setPopGap, 0, 0, 0)",
    "row.Background(s.palette.AccSoft)",
    'ui.Icon(c, s.declaredIcon("settings-check", "select")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).TextColor(s.palette.Rail)',
    'ui.Icon(c, s.declaredIcon("settings-down", "select")).Size(s.metrics.setMenuIcon, s.metrics.setMenuIcon).Shrink(0).TextColor(s.palette.Muted)',
    'ui.Text(c, choice.Hint).Margin(0, 0, 0, s.metrics.setOptHintGap).Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.metrics.setTextXs).TextColor(s.palette.Muted)',
    "if trigger.Changed() && !off {",
    "run(press(value))",
  ]) assert.ok(go.includes(part), `the mygo writer does not write ${part}\n${go}`);
  assert.doesNotMatch(go, /panic\(/);
});
