// The parts of the picker (F1987-6.31, docs/spec/host-parity.md#structure-fields): the heading of a group is a row of its map and its
// name whose start side grows by the indent for each level of its depth, as an item of the picker stands at the depth of its group.
// No test here reaches the plugin writer: the family menu has no element of the plugin binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
// A component that the reader refuses fails the test by an assertion, not by the error of the reader.
const readOk = (component) => {
  let out;
  assert.doesNotThrow(() => {
    out = read(component);
  });
  return out;
};
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A heading of a picker group: a row of the frame of no element name, indented by u-6 for each level of its depth. */
const heading = (change = {}) => ({
  name: "sampleHeading",
  family: "menu",
  summary: "a sample heading",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }, { name: "depth", kind: "depth" }],
  parts: { kind: "row", children: "children" },
  look: { align: "center", gap: "u-4", padding: ["u-3", "u-4", "u-2", "u-4"], indent: "u-6", frame: true },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-heading" } },
  ...change,
});

test("the reader takes an indent on a row of a depth parameter and refuses one without its padding or its depth", () => {
  assert.equal(readOk(heading()).look.indent, "u-6");
  assert.throws(() => read(heading({ look: { align: "center", indent: "u-6" } })), /the look indent needs a padding/);
  assert.throws(() => read(heading({ params: [{ name: "children", kind: "children" }] })), /the look indent needs a parameter of the kind depth/);
});

test("the page row of an indent takes its depth, sets --depth on its root and grows its start side", () => {
  const component = readOk(heading());
  const factory = writerOf("page")(component);
  assert.ok(factory.includes("export function sampleHeadingElement(root, { depth = 0 } = {}) {\n"), factory);
  assert.ok(factory.includes('  root.style.setProperty("--depth", String(depth));\n'), factory);
  const rules = writerOf("page", 1)(component);
  assert.ok(rules.includes("padding:var(--u-3) var(--u-4) var(--u-2) var(--u-4);padding-inline-start:calc(var(--u-4) + var(--depth) * var(--u-6))"), rules);
});

test("the mygo row of an indent takes its depth after its children and adds it to the left side at the frame factor", () => {
  const drawn = writerOf("mygo")(readOk(heading()));
  assert.ok(drawn.includes("func (s *Shell) sampleHeading(c *ui.Context, children func(), depth int) {"), drawn);
  assert.ok(drawn.includes('.Padding(s.frameLength(s.step("u-3")), s.frameLength(s.step("u-4")), s.frameLength(s.step("u-2")), '
    + 's.frameLength(s.step("u-4"))+float32(depth)*s.frameLength(s.step("u-6")))'), drawn);
});

test("the gpuikit row of an indent keeps its depth and adds it to pl", () => {
  const drawn = writerOf("gpuikit")(readOk(heading()));
  assert.ok(drawn.includes("    depth: u32,\n"), drawn);
  assert.ok(/pub fn new\(depth: u32, look: FrameLook\) -> Self \{/.test(drawn), drawn);
  assert.ok(drawn.includes('.pl(self.look.step("u-4") + self.look.step("u-6") * self.depth as f32)'), drawn);
});

/** The heading of a picker as the layer draws it: it fills the layer and carries the frame factor of the layer, which the page does not zoom. */
const carried = (change = {}) => heading({
  look: { ...heading().look, width: "fill", text: { size: "size-small", color: "muted" } },
  targets: { page: { class: "sample-heading", frame: "carried" } },
  ...change,
});

test("the reader takes the width fill of a row and a carried frame of a part of the frame only", () => {
  assert.equal(readOk(carried()).look.width, "fill");
  assert.equal(readOk(carried()).targets.page.frame, "carried");
  assert.throws(() => read(carried({ look: { ...carried().look, frame: undefined } })), /frame carried of a part that is not of the frame/);
  assert.throws(() => read(carried({ targets: { page: { class: "sample-heading", frame: "zoomed" } } })), /the page frame zoomed is not carried/);
  assert.throws(() => read(carried({ targets: { page: { class: "sample-heading", frame: "carried", inherits: ["frame"], reason: "r" } } })),
    /both inherits frame and carries it/);
});

test("the page multiplies each length of a carried part by --frame-text once and writes no zoom", () => {
  const rules = writerOf("page", 1)(readOk(carried()));
  assert.ok(!rules.includes("zoom"), rules);
  assert.ok(rules.includes("gap:calc(var(--u-4) * var(--frame-text))"), rules);
  assert.ok(rules.includes("padding:calc(var(--u-3) * var(--frame-text)) calc(var(--u-4) * var(--frame-text)) calc(var(--u-2) * var(--frame-text)) "
    + "calc(var(--u-4) * var(--frame-text))"), rules);
  assert.ok(rules.includes("padding-inline-start:calc((var(--u-4) + var(--depth) * var(--u-6)) * var(--frame-text))"), rules);
  assert.ok(rules.includes("width:var(--fill)"), rules);
  assert.ok(rules.includes("font-size:calc(var(--size-small) * var(--frame-text))"), rules);
  assert.ok(rules.includes("color:var(--muted)"), rules);
});

test("mygo and gpuikit fill the width of a row of the width fill", () => {
  assert.ok(writerOf("mygo")(readOk(carried())).includes(".FillWidth()"));
  assert.ok(writerOf("gpuikit")(readOk(carried())).includes(".w_full()"));
});

test("the spec of the menu declares the heading of a picker group, which fills the layer and carries its frame", () => {
  const spec = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/menu.json"), "utf8"));
  const group = readSpec({ components: spec.components.filter((each) => each.name === "pickerGroup") }, DECLARATION)[0];
  assert.ok(group !== undefined, "menu.json has no pickerGroup");
  assert.deepEqual(group.params, [{ name: "children", kind: "children" }, { name: "depth", kind: "depth" }]);
  assert.deepEqual(group.look, { align: "center", gap: "u-4", padding: ["u-3", "u-4", "u-2", "u-4"], indent: "u-6", frame: true, width: "fill",
    text: { size: "size-small", color: "muted" } });
  assert.deepEqual(group.targets, { page: { class: "picker__group", frame: "carried" } });
});

/**
 * An item of a picker: a button of children of an item key, an icon of the SVG elements of a plugin in its box, a name and a mark at the
 * end; the icon slot and the name are elements of their own names (F1987-6.35, docs/spec/host-parity.md#structure-fields).
 */
const item = (change = {}) => ({
  name: "sampleItem",
  family: "menu",
  summary: "a sample item",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "key", kind: "item" }, { name: "label", kind: "text" }, { name: "icon", kind: "svg" },
    { name: "bounds", kind: "text", default: "0 0 16 16" }, { name: "mark", kind: "text" }],
  parts: {
    kind: "button",
    text: "label",
    children: [
      { kind: "svg", svg: "icon", box: "bounds", name: "core.sample.icon", look: { size: "size-lead", stroke: "icon" } },
      { kind: "text", text: "label", name: "core.sample.name", look: { wrap: "ellipsis" } },
      { kind: "text", text: "mark", place: "end", look: { color: "muted" } },
    ],
  },
  look: { gap: "u-4", padding: ["u-3", "u-4"], radius: "r-2", color: "fg", width: "fill" },
  states: [{ state: "hover", look: { background: "bg4" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-item" } },
  ...change,
});
const children = (edit) => {
  const out = item();
  out.parts = { ...out.parts, children: out.parts.children.map((child, at) => edit(child, at) ?? child) };
  return out;
};

test("the reader takes an svg child in its box and named children, and refuses an svg child of another kind or a name of no element", () => {
  readOk(item());
  assert.throws(() => read(children((child) => (child.kind === "svg" ? { ...child, svg: "label" } : undefined))), /no svg parameter/);
  assert.throws(() => read(children((child) => (child.kind === "svg" ? { ...child, box: "key" } : undefined))), /box key/);
  assert.throws(() => read(children((child) => (child.kind === "svg" ? { ...child, look: { size: "size-lead", stroke: "thin" } } : undefined))), /stroke thin/);
  assert.throws(() => read(children((child) => (child.text === "label" ? { ...child, name: "Name" } : undefined))), /name Name is no element name/);
  // An svg parameter is drawn by a child.
  assert.throws(() => read(children((child) => (child.kind === "svg" ? { kind: "text", text: "label", look: {} } : undefined))), /svg parameter icon is drawn by no part/);
});

test("the page draws the svg child in its box and marks each named child", () => {
  const factory = writerOf("page")(readOk(item()));
  assert.ok(factory.includes("export function sampleItemElement(doc, { name, key, label, icon, bounds = \"0 0 16 16\", mark } = {}) {"), factory);
  for (const line of [
    '  const iconEl = doc.createElementNS("http://www.w3.org/2000/svg", "svg");',
    '  iconEl.setAttribute("viewBox", bounds);',
    '  iconEl.setAttribute("aria-hidden", "true");',
    '  iconEl.dataset.expose = "core.sample.icon";',
    "  iconEl.innerHTML = icon;",
    '  labelEl.dataset.expose = "core.sample.name";',
    "  el.dataset.key = key;",
    "  el.append(iconEl, labelEl, markEl);",
  ]) assert.ok(factory.includes(line), `${line}\n${factory}`);
  const rules = writerOf("page", 1)(readOk(item()));
  assert.ok(rules.includes("button.sample-item > svg{width:var(--size-lead);height:var(--size-lead);flex:none;fill:none;stroke:currentColor;"
    + "stroke-width:var(--icon-stroke-icon);stroke-linecap:round;stroke-linejoin:round}"), rules);
});

test("mygo lays the press over the row of a button of named children and binds each named child by the item", () => {
  const method = writerOf("mygo")(readOk(item()));
  for (const line of [
    "func (s *Shell) sampleItem(c *ui.Context, name, command, key, label, icon, bounds, mark string, params any) {",
    "\tui.Box(c).FillWidth().Children(func() {",
    "\t\trow := ui.Row(c).FillWidth().AlignItems(ui.Center).Gap(s.step(\"u-4\"))",
    "\t\tbutton := s.binder.Press(c, name, command, key, params).Role(ui.RoleButton).Label(label).Cursor(ui.CursorPointer)",
    "\t\tbutton.Absolute().Left(0).Top(0).Right(0).Bottom(0)",
    "\t\trow.Children(func() {",
    "\t\t\tui.Box(s.binder.Name(c, \"core.sample.icon\", key)).Size(s.step(\"size-lead\"), s.step(\"size-lead\")).Role(ui.RoleGroup).Label(label).Center().Children(func() {",
    "\t\t\t\tif svg := s.svgIcon(icon, bounds, \"icon\"); svg != nil {",
    "\t\t\t\t\tui.Icon(c, svg).Size(s.step(\"size-lead\"), s.step(\"size-lead\")).TextColor(s.palette.Fg)",
    "\t\t\tui.Text(s.binder.Name(c, \"core.sample.name\", key), label)",
  ]) assert.ok(method.includes(line), `${JSON.stringify(line)}\n${method}`);
  // The row draws the states, which read the pressed element.
  assert.ok(method.includes("\t\trow.Background(background)"), method);
  assert.ok(!method.includes("button.Children("), method);
});

test("gpuikit binds each named child inside the button and draws the svg child of its asset path", () => {
  const component = writerOf("gpuikit")(readOk(item()));
  for (const line of [
    "    icon: Option<SharedString>,",
    "        icon: Option<SharedString>,",
    "            .child(Bound::new(",
    '                "core.sample.icon",',
    "                    .when_some(self.icon.clone(), |slot, path| {",
    "                                .path(path)",
    '                    "core.sample.name",',
    "                .text(self.label.clone()),",
  ]) assert.ok(component.includes(line), `${JSON.stringify(line)}\n${component}`);
});
