// A row of nested parts (F1987-18.00): the parts list of a button child (text, icon, slot) in a row, a nested row of its own look,
// element name and role, recursively, and a trailing slot whose parts the caller adds as items of the row.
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

/** A named column of the family settings: a mono title, a nested head row of a kind text and its own slot, and the caller's parts. */
const sampleRows = (change = {}) => ({
  name: "sampleRows",
  family: "settings",
  summary: "a sample account",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "title", kind: "text" }, { name: "kind", kind: "text" },
    { name: "head", kind: "children" }, { name: "children", kind: "children" }],
  parts: {
    kind: "row",
    children: [
      { kind: "text", text: "title", look: { font: "ui-mono-font" } },
      { kind: "row", key: "head", name: "core.settings-tab.account", role: "group", label: "kind", look: { align: "center", gap: "u-2", wrap: true },
        children: [{ kind: "text", text: "kind", look: { color: "muted" } }, { kind: "slot", children: "head" }] },
      { kind: "slot", children: "children" },
    ],
  },
  look: { direction: "column", gap: "u-4" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-rows" } },
  ...change,
});

const withChildren = (children, params) => {
  const base = sampleRows();
  return sampleRows({ params: params ?? base.params, parts: { kind: "row", children } });
};

test("the reader takes a row of nested parts and refuses a list that leaves a part undrawn", () => {
  const [component] = readOne(sampleRows());
  assert.equal(component.parts.children.length, 3);
  const [, head, slot] = sampleRows().parts.children;
  // A slot is the last of its list.
  assert.throws(() => readOne(withChildren([slot, head])), /the slot child is the last child/);
  // Each children parameter is drawn by one slot at some depth.
  assert.throws(() => readOne(withChildren([head])), /the children parameter children is drawn by no part/);
  // A row holds the children of a button and nested rows, and no other part (F1987-18.04 takes the svg child).
  assert.throws(() => readOne(withChildren([{ kind: "dot" }, head, slot])), /a child of a row is a text, icon, svg, row or slot part/);
  // A nested row of a role group needs a label, and its look takes the row fields that every host draws alike.
  assert.throws(() => readOne(withChildren([{ ...head, label: undefined }, slot])), /the nested row head of the role group needs a label/);
  assert.throws(() => readOne(withChildren([{ ...head, look: { background: "card" } }, slot])), /the nested row head look has the field background/);
});

test("the page appends the nested parts to the row in the order of the spec, and its rules give each its look", () => {
  const [component] = readOne(sampleRows());
  const page = writerOf("page", 0)(component);
  assert.match(page, /export function sampleRowsApply\(root, \{ title, kind, head = \[\], children = \[\] \} = \{\}\)/);
  assert.match(page, /const doc = root\.ownerDocument;/);
  assert.match(page, /const titleEl = doc\.createElement\("span"\);\n {2}titleEl\.className = "sample-rows__title";\n {2}titleEl\.textContent = title;/);
  assert.match(page, /const headEl = doc\.createElement\("div"\);\n {2}headEl\.className = "sample-rows__head";/);
  assert.match(page, /headEl\.dataset\.expose = "core\.settings-tab\.account";/);
  assert.match(page, /headEl\.setAttribute\("role", "group"\);\n {2}headEl\.setAttribute\("aria-label", kind\);/);
  assert.match(page, /headEl\.append\(kindEl, \.\.\.head\);/);
  assert.match(page, /root\.append\(titleEl, headEl, \.\.\.children\);/);
  const css = writerOf("page", 1)(component);
  assert.match(css, /\.sample-rows__head\{display:flex;align-items:center;gap:var\(--u-2\);flex-wrap:wrap\}/);
  // A text of a row without a color of its own draws fg, as mygo and gpuikit draw it.
  assert.match(css, /\.sample-rows__title\{font-family:var\(--ui-mono-font\);font-size:var\(--size\);font-weight:var\(--weight-regular\);line-height:var\(--line-height\);letter-spacing:var\(--letter-spacing\);color:var\(--fg\)\}/);
  assert.match(css, /\.sample-rows__kind\{font-family:var\(--font\);font-size:var\(--size\);font-weight:var\(--weight-regular\);line-height:var\(--line-height\);letter-spacing:var\(--letter-spacing\);color:var\(--muted\)\}/);
});

test("mygo draws the nested parts in the row of the component, the slots of the caller in their rows", () => {
  const [component] = readOne(sampleRows());
  const mygo = writerOf("mygo")(component);
  assert.match(mygo, /func \(s \*Shell\) sampleRows\(c \*ui\.Context, name, title, kind string, head, children func\(\)\)/);
  assert.match(mygo, /\.Children\(func\(\) \{\n\t\tui\.Text\(c, title\)/);
  assert.match(mygo, /ui\.Row\(s\.binder\.Name\(c, "core\.settings-tab\.account", ""\)\)\.AlignItems\(ui\.Center\)\.Wrap\(\)\.AlignContent\(ui\.Stretch\)\.Gap\(s\.step\("u-2"\)\)\.Role\(ui\.RoleGroup\)\.Label\(kind\)\.Children\(func\(\) \{/);
  assert.match(mygo, /ui\.Text\(c, kind\)[^\n]*\.TextColor\(s\.palette\.Muted\)\n\t\t\thead\(\)\n\t\t\}\)\n\t\tchildren\(\)\n\t\}\)/);
});

test("gpuikit keeps a slot of each children parameter and draws the nested parts as children of the row", () => {
  const [component] = readOne(sampleRows());
  const gpuikit = writerOf("gpuikit")(component);
  assert.match(gpuikit, /head: Vec<gpui_kit::AnyElement>,/);
  assert.match(gpuikit, /pub fn head\(mut self, part: impl IntoElement\) -> Self \{\n {8}self\.head\.push\(part\.into_any_element\(\)\);/);
  assert.match(gpuikit, /\.child\(self\.title\.clone\(\)\)/);
  assert.match(gpuikit, /Bound::new\(\n?\s*self\.binder\.clone\(\),\n?\s*"core\.settings-tab\.account",/);
  assert.match(gpuikit, /\.role\("group"\)/);
  assert.match(gpuikit, /\.children\(self\.head\)/);
  assert.match(gpuikit, /\.children\(self\.children\)/);
});

// A named nested row is accessible of an id of its own in gpuikit, as a named row is; a row of nested parts ends in the slot of its
// children parameter, which the row of each host fills with the parts of its caller; it may lay a grid and lines between its items, and
// hold an svg child as a button does (F1987-18.04).
test("gpuikit gives a named nested row the accessible id of its name under the row, with its role and its label", () => {
  const [component] = readOne(sampleRows());
  const gpuikit = writerOf("gpuikit")(component);
  assert.match(gpuikit, /let head_id = ElementId::Name\(format!\("\{\}\/\{\}", self\.name, "head"\)\.into\(\)\);/);
  assert.match(gpuikit, /crate::components::accessible\(div\(\)\.id\(head_id\), "group", self\.kind\.clone\(\)\)/);
});

test("a row of nested parts ends in the slot of its children parameter, so no host drops the parts of its caller", () => {
  const [title, head] = sampleRows().parts.children;
  const params = sampleRows().params.filter((param) => param.name !== "children");
  assert.throws(() => readOne(withChildren([title, head], params)), /a row of nested parts ends in the slot of its children parameter children/);
});

test("a row of nested parts lays a grid and lines between its items, which gpuikit adds to the list of its items", () => {
  for (const look of [{ columns: ["fr", "auto"] }, { direction: "column", between: "rule" }]) {
    const [component] = readOne(sampleRows({ look }));
    const gpuikit = writerOf("gpuikit")(component);
    assert.match(gpuikit, /let mut items: Vec<gpui_kit::AnyElement> = Vec::new\(\);/);
    assert.match(gpuikit, /items\.extend\(self\.children\);/);
    // A grid takes the items as they are, its tracks from grid_template_cols; lines between the items wrap each in a cell.
    if (look.columns !== undefined) assert.match(gpuikit, /\.grid_template_cols\(cols\)\n\s*\.children\(items\);/);
    else assert.match(gpuikit, /\.children\(items\.into_iter\(\)\.enumerate\(\)\.map\(\|\(at, child\)\| \{/);
    assert.doesNotMatch(gpuikit, /self\.children\.into_iter\(\)/);
  }
});

test("a row holds an svg child as a button does, in the color fg", () => {
  const [title, head, slot] = sampleRows().parts.children;
  const glyph = { kind: "svg", svg: "glyph", look: { size: "size-lead", stroke: "icon" } };
  const [component] = readOne(withChildren([glyph, title, head, slot], [...sampleRows().params, { name: "glyph", kind: "svg" }]));
  const page = writerOf("page", 0)(component);
  assert.match(page, /const glyphEl = doc\.createElementNS\("http:\/\/www\.w3\.org\/2000\/svg", "svg"\);/);
  assert.match(page, /glyphEl\.innerHTML = glyph;/);
  assert.match(writerOf("page", 1)(component), /\.sample-rows > svg\{[^}]*stroke:currentColor;[^}]*color:var\(--fg\)\}/);
  const mygo = writerOf("mygo")(component);
  assert.match(mygo, /if svg := s\.svgIcon\(glyph, "0 0 16 16", "icon"\); svg != nil \{\n\t+ui\.Icon\(c, svg\)\.Size\([^\n]*\.TextColor\(s\.palette\.Fg\)/);
  const gpuikit = writerOf("gpuikit")(component);
  assert.match(gpuikit, /glyph: Option<SharedString>,/);
  assert.match(gpuikit, /\.when_some\(self\.glyph\.clone\(\), \|slot, path\| \{?\s*slot\.child\(/);
});
