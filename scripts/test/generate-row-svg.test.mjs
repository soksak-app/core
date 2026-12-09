// An svg child of a row draws its elements in a box of a width and a height of its own and in a color of its look, as the map of a
// heading of the picker (.picker__group svg, the plane map: u-12 wide, size-lead high, muted): the page states the width, the height and
// the color on the svg, mygo on the box and the icon, and gpuikit on the slot and the svg.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

const heading = {
  name: "sampleHeading",
  family: "menu",
  summary: "a sample heading of a map and a name",
  element: null,
  role: null,
  params: [{ name: "key", kind: "item" }, { name: "plane", kind: "svg" }, { name: "bounds", kind: "text", default: "0 0 16 10" },
    { name: "label", kind: "text" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: [
    { kind: "svg", svg: "plane", box: "bounds", name: "core.sample.map", look: { size: "size-lead", width: "u-12", stroke: "icon", color: "muted" } },
    { kind: "text", text: "label", name: "core.sample.name", look: { scale: "text-caption-at-base", wrap: "ellipsis", color: "muted" } },
    { kind: "slot", children: "children" },
  ] },
  look: { align: "center", gap: "u-4" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-heading" } },
};

const written = (target, index = 0) => {
  let [component] = [];
  assert.doesNotThrow(() => { [component] = readSpec({ components: [heading] }, DECLARATION); });
  return writerOf(target, index)(component);
};

test("the reader takes the width and the color of an svg child of a row", () => {
  assert.doesNotThrow(() => readSpec({ components: [heading] }, DECLARATION));
});

test("the page draws the svg child of a row at its width, its height and its color", () => {
  const css = written("page", 1) + written("page", 0);
  assert.equal(written("page", 0).match(/\.dataset\.key = key;/g)?.length, 2, "the named parts are not keyed by the item");
  // The item and the view box are options of the factory, the item empty and the box its default when the caller names none.
  assert.match(written("page", 0), /Element\(root, \{ key = "", plane, bounds = "0 0 16 10", label, children = \[\] \} = \{\}\)/);
  assert.match(css, /\.sample-heading > svg\{width:var\(--u-12\);height:var\(--size-lead\);[^}]*color:var\(--muted\)/);
});

test("mygo draws the svg child of a row in a box of its width and height, in its color", () => {
  const go = written("mygo");
  assert.match(go, /func \(s \*Shell\) sampleHeading\(c \*ui\.Context, [^)]*\bplane\b[^)]*\)/);
  assert.match(go, /ui\.Box\([^\n]*\)\.Size\(s\.step\("u-12"\), s\.step\("size-lead"\)\)/);
  assert.match(go, /ui\.Icon\(c, svg\)\.Size\(s\.step\("u-12"\), s\.step\("size-lead"\)\)\.TextColor\(s\.palette\.Muted\)/);
});

test("gpuikit draws the svg child of a row in a slot of its width and height, in its color", () => {
  const rust = written("gpuikit");
  // The named parts bind by the binder of the row and are keyed by its item, as mygo binds them Exposed{Name, Item}.
  assert.match(rust, /pub fn new\(\s*binder: &Rc<Binder>,/);
  assert.equal(rust.match(/\.item\(self\.key\.clone\(\)\)/g)?.length, 2, "the named parts are not keyed by the item");
  assert.match(rust, /\.w\([^\n]*"u-12"[^\n]*\)\s*\.h\([^\n]*"size-lead"[^\n]*\)/);
  assert.match(rust, /svg\(\)[\s\S]{0,400}\.text_color\(self\.look\.palette\.muted\)|svg\(\)[\s\S]{0,400}\.text_color\(look\.palette\.muted\)|svg\(\)[\s\S]{0,400}\.text_color\(muted\)/);
});
