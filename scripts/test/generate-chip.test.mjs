// The parts of the settings chip of the title bar (F1987-4.7, docs/spec/host-parity.md#structure-fields): a row that a flag state frames
// (the design .tgroup.on), a button of children that draws an icon before its label (.tchip with the gear) in a height of steps with a
// transparent edge, and a button of an icon in a square icon box with a chrome metric radius (.tchip-x).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec, repositorySpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A group of the title bar, framed by bg4 and a line2 border while its flag active is set. */
const group = (change = {}) => ({
  name: "sampleGroup",
  family: "menu",
  summary: "a sample group",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }, { name: "active", kind: "flag" }],
  parts: { kind: "row", children: "children" },
  look: { align: "center", fixed: true, radius: "r-2", frame: true },
  states: [{ state: "active", look: { background: "bg4", border: "line2" } }],
  behaviors: [],
  targets: { page: { class: "sample-group" } },
  ...change,
});

/** A chip of the title bar: the gear icon and the mono label in a row of steps with a transparent edge, in fg while active. */
const chip = (change = {}, look = {}) => ({
  name: "sampleChip",
  family: "menu",
  summary: "a sample chip",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "icon", kind: "icon" }, { name: "active", kind: "flag" }],
  parts: {
    kind: "button",
    text: "label",
    children: [{ kind: "icon", icon: "icon", look: { size: "act-icon", stroke: "act" } },
      { kind: "text", text: "label", look: { font: "ui-mono-font", size: "size-control", wrap: "none" } }],
  },
  look: { height: { text: "base", space: "u-1" }, padding: ["u-0", "u-6"], gap: "u-3", radius: "r-2", color: "fg2", edge: true, frame: true, ...look },
  states: [{ state: "active", look: { color: "fg" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-chip" } },
  ...change,
});

/** The close control of a chip: an icon in a square icon box of size-control and u-2, with the chrome radius set-r-in. */
const close = (change = {}, icon = {}) => ({
  name: "sampleClose",
  family: "menu",
  summary: "a sample close control",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "icon", kind: "icon" }],
  parts: { kind: "button", text: "label", icon: "icon" },
  look: { icon: { size: "set-menu-icon", stroke: "design", square: { text: "control", space: "u-2" }, ...icon }, radius: "set-r-in", color: "fg3", frame: true },
  states: [{ state: "hover", look: { color: "fg", background: "line2" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-close" } },
  ...change,
});

// ---- a row of a flag state --------------------------------------------------------------------------------------------------------------

test("a row takes a flag state that draws a background and a border, and refuses another look of it", () => {
  assert.equal(read(group()).name, "sampleGroup");
  assert.throws(() => read(group({ states: [{ state: "active", look: { color: "fg" } }] })), /the state active of a row draws only background and border/);
  assert.throws(() => read(group({ states: [{ state: "active", look: { background: "nope" } }] })), /color nope is no color parameter and no theme token/);
  assert.throws(() => read(group({ params: [{ name: "children", kind: "children" }] })), /the state active needs the flag parameter active/);
});

test("the page marks a row by its flag and draws its state with a line of bw on every side", () => {
  const component = read(group());
  assert.equal(writerOf("page")(component), [
    "/** Creates the div of a sample group in the document doc and returns it. */",
    "export function sampleGroupElement(doc, { active = false } = {}) {",
    '  return sampleGroupApply(doc.createElement("div"), { active });',
    "}",
    "",
    "/** Sets the class and the attributes of sampleGroup on root, an element that the caller holds, and returns root. */",
    "export function sampleGroupApply(root, { active = false } = {}) {",
    '  root.className = "sample-group";',
    '  root.toggleAttribute("data-active", active);',
    "  return root;",
    "}",
  ].join("\n"));
  const rules = writerOf("page", 1)(component).split("\n");
  assert.ok(rules.includes(".sample-group[data-active]{background:var(--bg4);border:var(--bw) solid var(--line2)}"), rules.join("\n"));
});

test("mygo takes the flag of a row after its children and draws the state on the row while the flag is set", () => {
  const drawn = writerOf("mygo")(read(group()));
  assert.ok(drawn.includes("func (s *Shell) sampleGroup(c *ui.Context, children func(), active bool) {\n"), drawn);
  assert.ok(drawn.includes("\trow := ui.Row(c).Shrink(0).AlignItems(ui.Center).Radius(s.frameLength(s.step(\"r-2\")))\n"), drawn);
  assert.ok(drawn.includes("\tif active {\n\t\trow.Background(s.palette.Bg4).Border(s.palette.BorderWidth, s.palette.Line2)\n\t}\n\trow.Children(children)\n"), drawn);
});

test("gpuikit keeps the flag of a row and draws the state by when", () => {
  const drawn = writerOf("gpuikit")(read(group()));
  assert.ok(drawn.includes("    active: bool,\n"), drawn);
  assert.ok(drawn.includes("    pub fn new(active: bool, look: FrameLook) -> Self {\n"), drawn);
  assert.ok(drawn.includes("            .when(self.active, |row| {\n                row.bg(p.bg4).border(p.bw).border_color(p.line2)\n            })\n"), drawn);
});

// ---- a button of an icon child ----------------------------------------------------------------------------------------------------------

test("a button of children takes an icon child, a height and an edge, and refuses their wrong values", () => {
  assert.deepEqual(read(chip()).parts.children.map((child) => child.kind), ["icon", "text"]);
  const [icon, label] = chip().parts.children;
  const withChildren = (children) => chip({ parts: { ...chip().parts, children } });
  assert.throws(() => read(withChildren([{ ...icon, icon: "label" }, label])), /its icon child draws label, which is no icon parameter/);
  assert.throws(() => read(withChildren([{ ...icon, look: { size: "act-icon", stroke: "1.5" } }, label])), /the icon child icon stroke 1.5 is no named stroke of iconStrokes/);
  assert.throws(() => read(withChildren([{ ...icon, look: { stroke: "act" } }, label])), /the icon child icon needs a size/);
  assert.throws(() => read(withChildren([{ ...icon, look: { ...icon.look, shade: "fg" } }, label])), /the icon child icon has the unknown field shade/);
  assert.throws(() => read(chip({}, { edge: false })), /the look edge is not true/);
  assert.throws(() => read(chip({}, { height: "u-4" })), /the look height u-4 is no chrome metric/);
  // gpuikit gives the icon its color when it renders; a pressed part reads the hover of its icon as a hovered flag of its own
  // (F1987-7.92), so the chip, which is pressed, takes a hover color of a modifier, and its flag active stays one state or one modifier.
  assert.equal(read(chip({ states: [...chip().states, { state: "hover", look: { color: "fg" } }] })).states.at(-1).look.color, "fg");
  assert.throws(() => read(chip({ modifiers: [{ modifier: "active", look: { color: "fg2" }, hover: { color: "fg" } }] })), /the flag parameter active is read by both a state and a modifier/);
});

test("the page draws the icon of a child into the button before its label and the height and the edge of the look", () => {
  const component = read(chip());
  const factory = writerOf("page")(component);
  assert.ok(factory.includes("export function sampleChipElement(doc, { name, label, icon, active = false } = {}) {\n"), factory);
  assert.ok(factory.includes('  el.insertAdjacentHTML("beforeend", designIcon(icon, "act"));\n  const labelEl = doc.createElement("span");\n'), factory);
  assert.ok(factory.includes("  el.append(labelEl);\n"), factory);
  const rules = writerOf("page", 1)(component).split("\n");
  for (const declaration of ["height:calc(var(--line-base) + var(--u-1) + var(--u-1))", "box-sizing:border-box", "border:var(--bw) solid transparent",
    "gap:var(--u-3)", "padding:0 var(--u-6)", "border-radius:var(--r-2)", "color:var(--fg2)"]) {
    assert.ok(rules[0].includes(declaration), `${declaration}\n${rules[0]}`);
  }
  assert.ok(rules.includes("button.sample-chip > svg{width:var(--act-icon);height:var(--act-icon);flex:none}"), rules.join("\n"));
  assert.ok(rules.includes(".sample-chip__label{font-family:var(--ui-mono-font);font-size:var(--size-control);font-weight:var(--weight-regular);line-height:var(--line-control);letter-spacing:var(--letter-spacing);flex:none;white-space:nowrap}"), rules.join("\n"));
  assert.ok(rules.includes("button.sample-chip[data-active]{color:var(--fg)}"), rules.join("\n"));
});

test("mygo draws the icon of a child in the color of the button and the height and the edge on the pressed element", () => {
  const drawn = writerOf("mygo")(read(chip()));
  assert.ok(drawn.includes("func (s *Shell) sampleChip(c *ui.Context, name, command, label, icon string, params any, active bool) ui.Element {\n"), drawn);
  assert.ok(drawn.includes('\tbutton.Height(s.frameLength(s.step("line-base") + 2*s.step("u-1")))\n'), drawn);
  assert.ok(drawn.includes("\tbutton.Border(s.palette.BorderWidth, edge)\n"), drawn);
  assert.ok(drawn.includes('\t\tui.Icon(c, s.declaredIcon(icon, "act")).Size(s.frameLength(s.metrics.actIcon), s.frameLength(s.metrics.actIcon)).TextColor(color)\n'), drawn);
  assert.ok(drawn.includes('\t\tui.Text(c, label).SingleLine().Font(s.options.Declared.ChromeValue("ui-mono-font")).FontSize(s.frameLength(s.step("size-control"))).FixedLineHeight(s.frameLength(s.step("line-control"))).FontWeight(s.weight("weight-regular")).LetterSpacing(s.frameLength(s.step("size-control")) * float32(s.options.Declared.ChromeNumber("letter-spacing", "em"))).TextColor(color)\n'), drawn);
});

test("gpuikit draws the icon of a child in the color of the states and the height and the edge of the look", () => {
  const drawn = writerOf("gpuikit")(read(chip()));
  for (const line of [
    "    icon: SharedString,",
    "        let mut color = self.look.palette.fg2;",
    "        if self.active {",
    "            color = self.look.palette.fg;",
    '            .h(self.look.step("line-base") + self.look.step("u-1") * 2.)',
    "            .border(self.look.palette.bw)",
    "            .border_color(crate::components::transparent())",
    "            .child(",
    '                crate::components::Icon::new(self.icon.clone(), self.look.length("act-icon"))',
    "                    .text_color(color)",
    '                    .drawn("act"),',
  ]) {
    assert.ok(drawn.includes(`${line}\n`), `${line}\n${drawn}`);
  }
});

test("gpuikit draws the activity icon with its accessible label and text size", () => {
  // spaceTab is read as the generator reads it, from every family, since a holder of a part of card.json may be of another family.
  const drawn = writerOf("gpuikit")(repositorySpec().find((component) => component.name === "spaceTab"));
  assert.ok(drawn.includes("declarations().activity_name(&activity).to_string()"), drawn);
  assert.ok(drawn.includes("                        size,\n                        crate::components::Look {"), drawn);
});

// ---- a square icon box and a chrome radius ---------------------------------------------------------------------------------------------

test("a button of an icon takes a square icon box and a chrome metric radius, and refuses their wrong values", () => {
  assert.deepEqual(read(close()).look.icon.square, { text: "control", space: "u-2" });
  assert.throws(() => read(close({}, { width: "act-w", height: "act-h" })), /the look icon has both a square and a width and a height/);
  assert.throws(() => read(close({}, { square: { text: "nope", space: "u-2" } })), /the look icon square text nope is no text step of the scale/);
  assert.throws(() => read(close({}, { square: { text: "control", space: "r-2" } })), /the look icon square r-2 is no step u- of the scale/);
  assert.throws(() => read(close({ look: { ...close().look, radius: "nope-r" } })), /look radius names nope-r, which is no chrome metric/);
});

test("the writers draw the square icon box from the steps and the chrome radius from its metric", () => {
  const component = read(close());
  const rules = writerOf("page", 1)(component);
  assert.ok(rules.includes("width:round(nearest, calc(var(--size-control) + var(--u-2) + var(--u-2)), var(--pixel));height:round(nearest, calc(var(--size-control) + var(--u-2) + var(--u-2)), var(--pixel))"), rules);
  assert.ok(rules.includes("border-radius:var(--set-r-in)"), rules);
  assert.ok(rules.includes("button.sample-close:hover{color:var(--fg);background:var(--line2)}"), rules);
  const drawn = writerOf("mygo")(component);
  const side = 's.frameLength(whole(s.step("size-control")+2*s.step("u-2")))';
  assert.ok(drawn.includes(`\tbutton.Size(${side}, ${side}).Shrink(0).Center().Radius(s.frameLength(s.metrics.setRIn))\n`), drawn);
  assert.ok(drawn.includes("\ts.partFocus(button, button.FocusVisible(), s.frameLength(s.metrics.setRIn))\n"), drawn);
  const rust = writerOf("gpuikit")(component);
  assert.ok(rust.includes('            .w((self.look.step("size-control") + self.look.step("u-2") * 2.).round())\n'), rust);
  assert.ok(rust.includes('            .h((self.look.step("size-control") + self.look.step("u-2") * 2.).round())\n'), rust);
  assert.ok(rust.includes('            .rounded(self.look.length("set-r-in"))\n'), rust);
});

// ---- the settings chip of the title bar --------------------------------------------------------------------------------------------------

const text = (path) => readFileSync(join(REPOSITORY, path), "utf8");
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
const menu = () => readSpec(menuWithHolders(text), DECLARATION);

// The design spaces the group by the gap of the bar that holds it (.tb gap, .tgroup has no margin), so the group has no margin of its own;
// the hosts agree on the padding u-6 of the chip, where the design draws 10px, and keep it.
test("the settings chip of the title bar is the group chromeSettingsChip of its open and close parts in the spec", () => {
  const parts = new Map(menu().map((component) => [component.name, component]));
  const group = parts.get("chromeSettingsChip");
  assert.ok(group, "menu.json declares no chromeSettingsChip");
  assert.deepEqual(group.states, [{ state: "active", look: { background: "bg4", border: "line2" }, design: "docs/design/settings-projects-plugins.html, .tgroup.on" }]);
  assert.equal(group.look.frame, true);
  assert.deepEqual(group.look.padding, ["u-0", "u-1", "u-0", "u-0"], "the close control stands u-1 before the end of the group");
  const open = parts.get("chromeSettingsChipOpen");
  assert.deepEqual(open.look.padding, ["u-0", "u-6"]);
  assert.deepEqual(open.parts.children.map((child) => child.kind), ["icon", "text"]);
  assert.equal(open.parts.children[1].look.font, "ui-mono-font");
  assert.deepEqual(open.states.map((state) => [state.state, state.look]), [["active", { color: "fg" }]]);
  const close = parts.get("chromeSettingsChipClose");
  assert.equal(close.look.radius, "set-r-in");
  assert.deepEqual(close.look.icon.square, { text: "control", space: "u-2" });
});

test("the three hosts draw the settings chip through the parts of the spec and keep no hand-written chip", () => {
  const page = text("packages/workbench/settings-chip.js");
  for (const factory of ["chromeSettingsChipApply(", "chromeSettingsChipOpenElement(", "chromeSettingsChipCloseElement("]) assert.ok(page.includes(factory), `settings-chip.js calls no ${factory}`);
  assert.ok(!/export function chip(Open|Close)\(/.test(text("packages/workbench/settings-components.js")), "settings-components.js keeps chipOpen or chipClose");
  assert.ok(!text("packages/workbench/home.css").includes(".settings-chip__"), "home.css keeps the rules of the chip parts");
  const mygo = text("packages/workbench-mygo/src/components_chrome.go");
  for (const call of ["s.chromeSettingsChip(c, ", "s.chromeSettingsChipOpen(c, ", "s.chromeSettingsChipClose(c, "]) assert.ok(mygo.includes(call), `mygo calls no ${call}`);
  assert.ok(!mygo.includes("func (s *Shell) settingsChipColor("), "mygo keeps settingsChipColor");
  const rust = text("packages/workbench-gpuikit/src/components_chrome.rs");
  for (const part of ["ChromeSettingsChip::new(", "ChromeSettingsChipOpen::new(", "ChromeSettingsChipClose::new("]) assert.ok(rust.includes(part), `gpuikit builds no ${part}`);
  assert.ok(!rust.includes(".ml(look.length(\"u-4\"))"), "gpuikit keeps the margin of the hand-written group");
});
