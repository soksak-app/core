// An icon button of an item (F1987-6.73, docs/spec/host-parity.md#components-from-one-spec): the buttons of an icon that stand once per row
// under one element name, as the pin and remove buttons of the project rows, are told apart by an item parameter, which mygo binds the
// element with and gpuikit keys the element and its hover by; the page tells them apart by their params. The test reads the spec and runs
// the page, mygo and gpuikit writers only; it spawns nothing.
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
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A button of an icon once per row: the icon of icon at act-icon in a box of act-w by act-h, told apart by item, pressed while on. */
const rowButton = () => ({
  name: "sampleRowAct",
  family: "home",
  summary: "a sample icon button of a row",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "icon", kind: "icon" }, { name: "item", kind: "item" },
    { name: "pressed", kind: "flag" }],
  parts: { kind: "button", text: "label", icon: "icon" },
  look: { icon: { size: "act-icon", stroke: "act", width: "act-w", height: "act-h" }, radius: "r-2", color: "fg2" },
  states: [{ state: "pressed", look: { color: "warn" } }, { state: "hover", look: { color: "fg", background: "inset" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-row-act" } },
});

test("the reader takes an item of a button of an icon", () => {
  assert.equal(read(rowButton()).params.find((param) => param.kind === "item").name, "item");
});

// The page keys the button by its item as mygo and gpuikit do, only while the item is not empty (F2117, F1987-7.125).
test("the page keys the button by its item while the item is not empty", () => {
  const factory = writerOf("page")(read(rowButton()));
  assert.ok(factory.includes('export function sampleRowActElement(doc, { name, label, icon, item = "", pressed = false } = {}) {'), factory);
  assert.ok(factory.includes('  if (item !== "") el.dataset.key = item;'), factory);
});

test("mygo binds the pressed element with its item", () => {
  const drawn = writerOf("mygo")(read(rowButton()));
  assert.ok(drawn.includes("func (s *Shell) sampleRowAct(c *ui.Context, name, command, label, icon, item string, params any, pressed bool) ui.Element {"), drawn);
  assert.ok(drawn.includes("button := s.binder.Press(c, name, command, item, params)"), drawn);
});

test("gpuikit keys the element and its hover by its item", () => {
  const drawn = writerOf("gpuikit")(read(rowButton()));
  assert.ok(drawn.includes("    item: SharedString,"), drawn);
  assert.ok(drawn.includes('let id = ElementId::Name(format!("{}/{}", self.name, self.item).into());'), drawn);
  assert.ok(drawn.includes('ElementId::Name(format!("{}/{}/hover", self.name, self.item).into()),'), drawn);
});

test("a state of a flag of a button of an icon draws its icon color in every host, and the hover draws over it", () => {
  const component = read(rowButton());
  const rules = writerOf("page", 1)(component);
  assert.ok(rules.includes('button.sample-row-act[aria-pressed="true"]{color:var(--warn)}'), rules);
  assert.ok(rules.indexOf('[aria-pressed="true"]{') < rules.indexOf(":hover{"), rules);
  const go = writerOf("mygo")(component);
  assert.ok(go.indexOf("\tif pressed {\n\t\tcolor = s.palette.Warn\n\t}") !== -1 && go.indexOf("\tif pressed {") < go.indexOf("\tif button.Hovered() {"), go);
  const rust = writerOf("gpuikit")(component);
  assert.ok(rust.includes("        } else if self.pressed {\n            self.look.palette.warn\n        } else {"), rust);
});
