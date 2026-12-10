// A named mark (F1987-33.00, docs/spec/host-parity.md#components-from-one-spec): the mark of an entry of the notice center is no element,
// but the turning ring of a progress entry is the element core.notices.ring of the entry, which the check of the turning ring samples. A
// mark takes an optional element name, an item and the role image; while the caller gives the name, the mark is that element of the item.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A mark of the family notice that a caller names while it turns. */
const sampleMark = (change = {}) => ({
  name: "sampleMark",
  family: "notice",
  summary: "a sample mark of an entry",
  element: "name",
  role: "image",
  params: [{ name: "name", kind: "element", optional: true }, { name: "item", kind: "item" }, { name: "icon", kind: "icon" },
    { name: "kind", kind: "tone", tones: { error: "no" }, default: "rail" }, { name: "turning", kind: "flag" }],
  parts: { kind: "mark", icon: "icon", turn: "turning" },
  look: { size: "notice-glyph", stroke: "icon", color: "kind" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-mark" } },
  ...change,
});

test("a mark takes an optional element name and an item, which each writer exposes only while the name is given", () => {
  const [component] = readOne(sampleMark());
  const page = writerOf("page", 0)(component);
  assert.match(page, /export function sampleMarkElement\(doc, \{ name = null, item = "", icon, kind = null, turning = false \} = \{\}\)/);
  assert.match(page, /if \(name !== null\) \{\n {4}el\.dataset\.expose = name;\n {4}el\.setAttribute\("role", "img"\);\n {4}if \(item !== ""\) el\.dataset\.key = item;\n {2}\}/);
  const mygo = writerOf("mygo")(component);
  assert.match(mygo, /func \(s \*Shell\) sampleMark\(c \*ui\.Context, name, item, icon, kind string, turning bool\) ui\.Element \{/);
  assert.match(mygo, /\tat := c\n\tif name != "" \{\n\t\tat = s\.binder\.Name\(c, name, item\)\n\t\}/);
  assert.match(mygo, /ui\.Icon\(at, s\.declaredIcon\(icon, "icon"\)\)/);
  const gpuikit = writerOf("gpuikit")(component);
  assert.match(gpuikit, /named: Option<\(Rc<Binder>, SharedString\)>,/);
  assert.match(gpuikit, /pub fn named\(mut self, binder: &Rc<Binder>, name: impl Into<SharedString>\) -> Self \{/);
  // The div of the named mark takes the role img of the accessibility tree through accessible, as every part of an element and a role
  // does, and keeps no accessible name, as the page and mygo give it the role and no name.
  assert.ok(gpuikit.includes([
    "            Some((binder, name)) => {",
    '                let id = ElementId::Name(format!("{}/{}", name, self.item).into());',
    "                Bound::new(",
    "                    binder,",
    "                    name,",
    '                    crate::components::accessible(div().id(id), "img", "")',
    "                        .flex_none()",
    "                        .child(mark),",
    "                )",
    "                .item(self.item.clone())",
    '                .role("img")',
  ].join("\n")), gpuikit);
});

test("a mark of no element name still takes no item and no role", () => {
  const params = [{ name: "icon", kind: "icon" }, { name: "turning", kind: "flag" }];
  assert.throws(() => readOne(sampleMark({ element: null, role: null, params: [{ name: "item", kind: "item" }, ...params] })), /an item needs an element name/);
  assert.throws(() => readOne(sampleMark({ element: null, params })), /a mark has no role but image of a name/);
  assert.throws(() => readOne(sampleMark({ role: "button" })), /a mark has no role but image of a name/);
});
