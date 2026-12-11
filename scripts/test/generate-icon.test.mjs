// The icon button of the components spec (F1987-6.9, docs/spec/host-parity.md#components-from-one-spec): a button part that draws the
// declared icon of an icon parameter at a size and a named stroke of iconStrokes, in a box of chrome metrics, with its text as its name and
// its tooltip, as the switches of the title bar.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

/** A switch of the title bar: the icon of icon at act-icon and the stroke act in a box of act-w by act-h, pressed while on. */
const iconButton = (change = {}, look = {}) => ({
  name: "sampleAct",
  family: "menu",
  summary: "a sample icon switch",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "icon", kind: "icon" }, { name: "pressed", kind: "flag" }],
  parts: { kind: "button", text: "label", icon: "icon" },
  look: { icon: { size: "act-icon", stroke: "act", width: "act-w", height: "act-h" }, radius: "r-2", color: "fg2", frame: true, ...look },
  states: [{ state: "pressed", look: {} }, { state: "hover", look: { color: "fg", background: "inset" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-act" } },
  ...change,
});

/**
 * The components of menu.json with their holders of other families: planeGutter of card.json, which holds pickerLayer (F1987-60.08), and
 * cardFrame, which zooms surfaceModuleHost, with sidebarCard and the parts it holds, which its sidebars name (F1987-62.01).
 */
const menuWithHolders = (read) => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const card = JSON.parse(read("docs/spec/components/card.json")).components.filter((each) => ["planeGutter", "cardFrame"].includes(each.name));
  const sidebar = JSON.parse(read("docs/spec/components/sidebar.json")).components.filter((each) => ["sidebarCard", "sidebarSet", "sidebarStatus"].includes(each.name));
  return { ...menu, components: [...menu.components, ...card, ...sidebar] };
};

test("the reader takes a button of an icon parameter in a box of chrome metrics at a named stroke, and refuses the rest", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(read(iconButton()).length, 1);
  assert.equal(read(iconButton({}, { icon: { size: "size-lead", stroke: "icon" }, radius: undefined, frame: undefined })).length, 1, "a text step and no box");
  assert.equal(read(iconButton({ params: [...iconButton().params.slice(0, 2), { name: "icon", kind: "icon", default: "settings" }, iconButton().params[3]] })).length, 1);
  const params = iconButton().params;
  for (const [component, refusal] of [
    [iconButton({ parts: { kind: "button", text: "label", icon: "label" } }), /its part draws the icon label, which is no icon parameter/],
    [iconButton({ parts: { kind: "button", text: "label" }, look: { color: "fg2" } }), /the icon parameter icon is drawn by no part/],
    [iconButton({ parts: { kind: "button", text: "label" } }), /the look icon needs a button of an icon/],
    [iconButton({ params: [...params.slice(0, 2), { name: "icon", kind: "icon", default: "no-such-icon" }, params[3]] }), /the icon parameter icon defaults to no-such-icon, which is no declared icon/],
    [iconButton({}, { icon: undefined }), /a button of an icon needs the look icon/],
    [iconButton({}, { icon: { stroke: "act" } }), /the look icon needs a size/],
    [iconButton({}, { icon: { size: "act-icon", stroke: "1.5" } }), /the look icon stroke 1.5 is no named stroke of iconStrokes/],
    [iconButton({}, { icon: { size: "act-icon", stroke: "act", width: "act-w" } }), /the look icon needs both a width and a height or neither/],
    [iconButton({}, { icon: { size: "act-icon", stroke: "act", width: "act-wide", height: "act-h" } }), /look width names act-wide, which is no chrome metric/],
    [iconButton({}, { icon: { size: "act-icon", stroke: "act", box: "0 0 24 24" } }), /the look icon has the unknown field box/],
    [iconButton({}, { radius: "r-xl" }), /the look radius r-xl is no step r- of the scale/],
    // The small radius of the chrome is the step r-2 (docs/spec/host-parity.md), so the scale holds no r-xs.
    [iconButton({}, { radius: "r-xs" }), /the look radius r-xs is no step r- of the scale/],
    [iconButton({}, { frame: false }), /the look frame is not true/],
    [iconButton({}, { size: "size-lead" }), /the look has the unknown field size/],
    [iconButton({ states: [{ state: "hover", look: { color: "fg", background: "insets" } }] }), /color insets is no color parameter and no theme token/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
  // A button of a text takes the same small radius r-2, and no r-xs either.
  const text = { ...iconButton(), params: params.slice(0, 2), parts: { kind: "button", text: "label" }, look: { color: "fg2", radius: "r-2" }, states: [] };
  assert.doesNotThrow(() => read(text));
  assert.throws(() => read({ ...text, look: { color: "fg2", radius: "r-xs" } }), /the look radius r-xs is no step r- of the scale/);
});

// A switch of the title bar is pressed while it is on: aria-pressed on the page, Checked in mygo, as the design .tb-tg[aria-pressed].
test("the reader takes the state pressed of a flag on a button part only", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(read(iconButton()).length, 1);
  assert.throws(() => read(iconButton({ params: iconButton().params.slice(0, 3) })), /the state pressed needs the flag parameter pressed/);
});

const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const written = (component = iconButton()) => readSpec({ components: [component] }, DECLARATION)[0];

// The page draws the declared icon at its named stroke (designIcon) in a button whose title and aria-label are its text, and the rules
// of its class give the box of the chrome metrics, the icon size and the colors of the ghost button of the design.
test("a button of an icon on the page draws the declared icon at its stroke in a box of its chrome metrics", () => {
  assert.equal(writerOf("page", 0)(written()), [
    "/** Creates a sample icon switch in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */",
    "export function sampleActElement(doc, { name, label, icon, pressed = false } = {}) {",
    '  const el = doc.createElement("button");',
    '  el.className = "sample-act";',
    '  el.type = "button";',
    '  el.setAttribute("aria-pressed", String(pressed));',
    "  el.dataset.expose = name;",
    "  el.title = label;",
    '  el.setAttribute("aria-label", label);',
    '  el.innerHTML = designIcon(icon, "act");',
    "  return el;",
    "}",
  ].join("\n"));
  assert.equal(writerOf("page", 1)(written()), [
    "button.sample-act{display:inline-flex;align-items:center;justify-content:center;flex:none;width:var(--act-w);height:var(--act-h);padding:0;border:0;"
      + "border-radius:var(--r-2);background:none;color:var(--fg2);cursor:pointer}",
    "button.sample-act > svg{width:var(--act-icon);height:var(--act-icon)}",
    "button.sample-act:hover{color:var(--fg);background:var(--inset)}",
    "button.sample-act:focus-visible{outline:var(--bw) solid var(--rail);outline-offset:0;box-shadow:0 0 0 calc(var(--bw) + var(--set-focus-ring)) var(--acc-soft)}",
    // A button of the frame that no zoomed row holds zooms by the frame text factor (F1987-46.4).
    ":root[data-frame-text] button.sample-act{zoom:var(--frame-text)}",
  ].join("\n"));
});

// mygo presses the command with its params, reports the pressed state by Checked and draws the declared icon at the frame factor.
test("a button of an icon in mygo presses its command with params and draws the declared icon at its stroke at the frame factor", () => {
  assert.equal(writerOf("mygo")(written()), [
    "// sampleAct draws a sample icon switch: the declared icon icon at the named stroke act in the color fg2, and label is its name and its",
    "// tooltip. It presses the command command with params under the element name name.",
    "func (s *Shell) sampleAct(c *ui.Context, name, command, label, icon string, params any, pressed bool) ui.Element {",
    '\tbutton := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(label).Tooltip(label).Cursor(ui.CursorPointer).Checked(pressed)',
    "\ts.partFocus(button, button.FocusVisible(), s.frameLength(s.step(\"r-2\")))",
    "\tbutton.Size(s.frameLength(s.metrics.actW), s.frameLength(s.metrics.actH)).Shrink(0).Center().Radius(s.frameLength(s.step(\"r-2\")))",
    "\tcolor := s.palette.Fg2",
    "\t// The hover draws the icon in the token fg and the background in inset.",
    "\tif button.Hovered() {",
    "\t\tcolor = s.palette.Fg",
    "\t\tbutton.Background(faded(s.palette.Fg, s.metrics.insetMix))",
    "\t}",
    "\tbutton.Children(func() {",
    "\t\tsize := s.frameLength(s.metrics.actIcon)",
    '\t\tui.Icon(c, s.declaredIcon(icon, "act")).Size(size, size).TextColor(color)',
    "\t})",
    "\treturn button",
    "}",
  ].join("\n"));
});

// Every press part of mygo runs its command with params, as the page binds a command with its params and gpuikit's Press holds them.
test("every press part of mygo takes the params of its command", () => {
  const status = readSpec(JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/status.json"), "utf8")), DECLARATION)
    .find((component) => component.name === "statusButton");
  const method = writerOf("mygo")(status);
  assert.ok(method.includes("func (s *Shell) statusButton(c *ui.Context, name, command, label string, params any, color ui.Color) ui.Element {"), method);
  assert.ok(method.includes('s.binder.Press(c, name, command, "", params)'), method);
});

// gpuikit draws the Icon of the declared icon at its stroke in a div of the chrome lengths at the frame factor, hovered by the hovered
// helper, as the act of the title bar, and records the pressed state as checked and the text as its name and tooltip.
test("a button of an icon in gpuikit draws the declared icon at its stroke in a div of its chrome lengths", () => {
  const component = writerOf("gpuikit")(written());
  for (const line of [
    "pub struct SampleAct {",
    "    icon: SharedString,",
    "    pressed: bool,",
    "        pressed: bool,",
    "        let (hover, on_hover) = crate::components::hovered(",
    "            .w(self.look.length(\"act-w\"))",
    "            .h(self.look.length(\"act-h\"))",
    "            .rounded(self.look.step(\"r-2\"))",
    "            .tipped(self.label.clone(), self.look.look())",
    "        let icon = crate::components::Icon::new(self.icon, size)",
    "            .text_color(color)",
    "            .drawn(\"act\");",
    "            .child(icon);",
    "            .checked(self.pressed)",
    "            .text(self.label)",
  ]) {
    assert.ok(component.includes(`${line}\n`), `${line}\n${component}`);
  }
  assert.ok(component.includes("declarations().share(\"inset-mix\")"), component);
  assert.ok(component.includes("self.look.palette.fg2"), component);
});

// The title bar draws its icon buttons from the spec in the three hosts: chromeSwitch, the four side switches, pressed while their sidebar
// shows (.tb-tg[aria-pressed] of the design), and chromeAct, the settings button, a plain button of the design (UI.button ghost sm icon)
// that is no toggle.
// A button of an icon is a press part: it shows the pointer in each host, as the page draws cursor:pointer, and while a disabled state holds
// it draws no hover, as the design draws a hover by :hover:not(:disabled); mygo reads Hovered after Disabled, which answers false for a
// disabled element (ui/input.go:1528 of the mygo fork) (F1987-6.17).
test("a button of an icon shows the pointer in each host and draws no hover while it is disabled", () => {
  const [disabled] = readSpec({ components: [iconButton({ params: [...iconButton().params, { name: "disabled", kind: "flag" }],
    states: [...iconButton().states, { state: "disabled", look: {} }] })] }, DECLARATION);
  const write = (target, at = 0) => generator.TARGETS.filter((each) => each.target === target)[at].write;
  const rules = write("page", 1)(disabled).split("\n");
  assert.ok(rules[0].includes("cursor:pointer"), rules.join("\n"));
  assert.ok(rules.includes("button.sample-act:hover:not(:disabled){color:var(--fg);background:var(--inset)}"), rules.join("\n"));
  // A disabled state that gives neither an opacity nor a cursor draws no rule of the disabled state, as mygo and gpuikit draw neither.
  assert.ok(!rules.some((rule) => rule.includes(":disabled{")), rules.join("\n"));
  const go = write("mygo")(disabled);
  assert.ok(go.includes(".Tooltip(label).Cursor(ui.CursorPointer).Checked(pressed).Disabled(disabled).DimDisabled(false)"), go);
  assert.ok(go.indexOf(".Disabled(disabled)") < go.indexOf("button.Hovered()"), go);
  const rust = write("gpuikit")(disabled).split("\n");
  assert.equal(rust[rust.indexOf("            .track_focus(&focus)") + 1], "            .cursor_pointer()", rust.join("\n"));
  assert.ok(rust.includes("        let hover = hovered && !self.disabled;"), rust.join("\n"));
});

// A disabled button of an icon takes no press and is no stop of the keys, as every disabled press part: the page disables its button,
// mygo marks the pressed element Disabled, and gpuikit gives its focus handle no stop and its click and the press of Bound only while the
// flag is not set (F1987-6.18).
test("a button of an icon of a disabled state takes no press and no focus in each host", () => {
  const [disabled] = readSpec({ components: [iconButton({ params: [...iconButton().params, { name: "disabled", kind: "flag" }],
    states: [...iconButton().states, { state: "disabled", look: {} }] })] }, DECLARATION);
  const write = (target, at = 0) => generator.TARGETS.filter((each) => each.target === target)[at].write;
  assert.ok(write("page")(disabled).includes("  el.disabled = disabled;"), write("page")(disabled));
  assert.ok(write("mygo")(disabled).includes(".Disabled(disabled)"), write("mygo")(disabled));
  const rust = write("gpuikit")(disabled);
  for (const line of [
    "        let focus = crate::components::part_focus_handle(id.clone(), !self.disabled, window, cx);",
    "                self.press.clone().filter(|_| !self.disabled),",
    "            .disabled(self.disabled || self.press.is_none());",
    "            Some(press) if !self.disabled => bound.on_press(press),",
  ]) {
    assert.ok(rust.includes(`${line}\n`), `${line}\n${rust}`);
  }
  // A button of an icon of no disabled state keeps its stop and its press.
  const plain = write("gpuikit")(readSpec({ components: [iconButton()] }, DECLARATION)[0]);
  assert.ok(plain.includes("part_focus_handle(id.clone(), true, window, cx);"), plain);
  assert.ok(plain.includes("            Some(press) => bound.on_press(press),\n"), plain);
});

test("the switches and the settings button of the title bar are the buttons of an icon chromeSwitch and chromeAct of the spec", () => {
  const menu = readSpec(menuWithHolders((path) => readFileSync(join(REPOSITORY, path), "utf8")), DECLARATION);
  const look = { icon: { size: "act-icon", stroke: "act", width: "act-w", height: "act-h" }, radius: "r-2", color: "fg2", frame: true };
  // The hover fills bg4 of .c-btn.ghost:hover (docs/spec/host-parity.md#structure-fields).
  const hover = ["hover", { color: "fg", background: "bg4" }];
  for (const [name, page, states, flags] of [["chromeSwitch", "tb-tg", [["pressed", {}], hover], ["pressed"]], ["chromeAct", "chrome-act", [hover], []]]) {
    const component = menu.find((each) => each.name === name);
    assert.ok(component !== undefined, `menu.json declares ${name}`);
    assert.deepEqual(component.parts, { kind: "button", text: "label", icon: "icon" });
    assert.deepEqual(component.look, look);
    assert.deepEqual(component.states.map((state) => [state.state, state.look]), states);
    assert.deepEqual(component.params.filter((param) => param.kind === "flag").map((param) => param.name), flags);
    assert.equal(component.targets.page.class, page);
  }
});

// Icon parts (F1987-7.87, F1987-12): an icon part draws a declared icon and names nothing. Its icon is fixed by its look, or chosen from
// a table of the spec by the value of a choice parameter, as the mark of a notice draws notice-<kind>. The table is the same on every
// host, so each host reads it from the spec; a modifier of the choice colors the icon.
const KINDS = ["success", "info", "warning", "error", "progress"];

/** A mark whose icon is chosen by its kind from the table notice-<kind>, in the rail and in the token of its kind. */
const mark = (change = {}) => ({
  name: "sampleMark",
  family: "debug",
  summary: "a sample mark",
  element: null,
  role: null,
  params: [{ name: "kind", kind: "choice", values: KINDS, default: "info" }],
  parts: { kind: "icon", icon: "kind", icons: Object.fromEntries(KINDS.map((kind) => [kind, `notice-${kind}`])) },
  look: { stroke: "icon", size: "notice-glyph", color: "rail" },
  states: [],
  modifiers: [
    { modifier: "kind", value: "success", look: { color: "ok" } },
    { modifier: "kind", value: "warning", look: { color: "warn" } },
    { modifier: "kind", value: "error", look: { color: "no" } },
  ],
  behaviors: [],
  targets: { page: { class: "sample-mark" } },
  ...change,
});

const read = (component = mark()) => readSpec({ components: [component] }, DECLARATION)[0];

test("the reader takes a table of a choice and refuses a value without an icon or an undeclared icon", () => {
  assert.doesNotThrow(() => read());
  const icons = (table) => mark({ parts: { kind: "icon", icon: "kind", icons: table } });
  const some = Object.fromEntries(KINDS.slice(1).map((kind) => [kind, `notice-${kind}`]));
  assert.throws(() => read(icons(some)), /the icon table has no icon for the value success of kind/);
  assert.throws(() => read(icons({ ...some, success: "nothing" })), /the icon table names nothing for success, which is no declared icon/);
  assert.throws(() => read(mark({ parts: { kind: "icon", icon: "tone", icons: {} } })), /its icon table reads tone, which is no choice parameter/);
  assert.throws(() => read(mark({ look: { icon: "notice-info", stroke: "icon", size: "notice-glyph", color: "rail" } })),
    /an icon of a table has no look icon/);
  assert.throws(() => read(mark({ modifiers: [{ modifier: "kind", value: "error", look: { weight: "weight-strong" } }] })),
    /a modifier of an icon draws only its color/);
});

test("the page chooses the icon of the kind from the table and marks the kind", () => {
  const component = read();
  const factory = writerOf("page", 0)(component);
  assert.ok(factory.includes("export function sampleMarkElement(doc, { kind, iconOf })"), factory);
  assert.ok(factory.includes('"success":"notice-success"') || factory.includes('"success": "notice-success"'), factory);
  assert.ok(factory.includes('iconOf(icon, "icon")'), factory);
  assert.ok(factory.includes("el.dataset.kind = kind;"), factory);
  const rules = writerOf("page", 1)(component);
  assert.ok(rules.includes(".sample-mark{display:inline-flex;flex:none;width:var(--notice-glyph);height:var(--notice-glyph);color:var(--rail)}"), rules);
  assert.ok(rules.includes('.sample-mark[data-kind="error"]{color:var(--no)}'), rules);
});

test("mygo draws the icon of the kind from the same table in the color of the kind", () => {
  const go = writerOf("mygo")(read());
  assert.ok(go.includes("func (s *Shell) sampleMark(c *ui.Context, kind string) ui.Element {"), go);
  assert.ok(go.includes('case "warning":\n\t\ticon = "notice-warning"'), go);
  assert.ok(go.includes('if kind == "error" {\n\t\tcolor = s.palette.No\n\t}'), go);
  assert.ok(go.includes('s.declaredIcon(icon, "icon")'), go);
});

test("gpuikit draws the icon of the kind from the same table in the color of the kind", () => {
  const rust = writerOf("gpuikit")(read());
  assert.ok(rust.includes("pub fn new(look: FrameLook, kind: impl Into<SharedString>) -> Self {"), rust);
  assert.ok(rust.includes('"warning" => "notice-warning",'), rust);
  assert.ok(rust.includes('if &*self.kind == "error" {'), rust);
  assert.ok(rust.includes("crate::components::Icon::new(icon, size).text_color(color)"), rust);
});

test("an icon of its look keeps its one icon and takes no parameter", () => {
  const fixed = mark({ params: [], parts: { kind: "icon" }, modifiers: [], look: { icon: "notice-info", stroke: "icon", size: "notice-glyph", color: "rail" } });
  assert.doesNotThrow(() => read(fixed));
  assert.ok(writerOf("page", 0)(read(fixed)).includes("export function sampleMarkElement(doc, { icon })"));
});

/** The mark of a notice whose icon turns while its kind is progress, once in each spinner-turn. */
const turning = (turn = { value: "progress", period: "spinner-turn" }) => mark({ parts: { ...mark().parts, turn } });

test("the reader takes a turn of a value of the choice over a chrome metric of seconds", () => {
  assert.doesNotThrow(() => read(turning()));
  assert.throws(() => read(turning({ value: "done", period: "spinner-turn" })), /the turn value done is no value of kind/);
  assert.throws(() => read(turning({ value: "progress", period: "notice-glyph" })), /the turn period notice-glyph is no chrome metric of seconds/);
  assert.throws(() => read(mark({ params: [], parts: { kind: "icon", turn: { value: "progress", period: "spinner-turn" } }, modifiers: [],
    look: { icon: "notice-info", stroke: "icon", size: "notice-glyph", color: "rail" } })), /a turn needs the choice of an icon table/);
});

test("the page turns the icon of the value in the period and stands it still for reduced motion", () => {
  const rules = writerOf("page", 1)(read(turning()));
  const turns = '.sample-mark[data-kind="progress"] > svg';
  assert.ok(rules.includes("@keyframes sample-mark-turn{to{transform:rotate(360deg)}}"), rules);
  assert.ok(rules.includes(`${turns}{animation:sample-mark-turn var(--spinner-turn) linear infinite}`), rules);
  assert.ok(rules.includes(`@media (prefers-reduced-motion: reduce){:root:not([data-reduce-motion]) ${turns}{animation:none}}`), rules);
  assert.ok(rules.includes(`:root[data-reduce-motion="true"] ${turns}{animation:none}`), rules);
});

test("mygo turns the icon of the value in the period unless the motion is reduced", () => {
  const go = writerOf("mygo")(read(turning()));
  assert.ok(go.includes('if kind == "progress" && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {'), go);
  assert.ok(go.includes('drawn.Rotate(drawn.Loop("sampleMark", s.metrics.spinnerTurn, ui.Linear) * 360)'), go);
});

test("gpuikit turns the icon of the value in the period unless the motion is reduced", () => {
  const rust = writerOf("gpuikit")(read(turning()));
  assert.ok(rust.includes("pub fn new(look: FrameLook, kind: impl Into<SharedString>, reduce_motion: bool, id: impl Into<SharedString>) -> Self {")
    || rust.includes("        reduce_motion: bool,\n        id: impl Into<SharedString>,\n    ) -> Self {"), rust);
  assert.ok(rust.includes('if &*self.kind == "progress" && !self.reduce_motion {'), rust);
  assert.ok(rust.includes('declarations().unit("spinner-turn", "s")'), rust);
  assert.ok(rust.includes('format!("sampleMark:{}", self.id)'), rust);
});
