// The icon of an item of radios (F1987-51.01, docs/spec/host-parity.md#components-from-one-spec): a choice of an icon draws it before its
// text at the side the item look names in icon, a chrome length, and the icon keeps its size in a narrow item. The page writes the svg of
// the item at that side, mygo and gpuikit draw the icon at the same metric. The test reads the spec and runs the writers only.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const CONTROLS = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/controls.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const segmented = (icon) => {
  const raw = structuredClone(CONTROLS.components.find((each) => each.name === "controlsSegmented"));
  if (icon === undefined) delete raw.parts.item.look.icon;
  else raw.parts.item.look.icon = icon;
  return raw;
};
const read = (raw) => readSpec({ components: [raw] }, DECLARATION)[0];

test("the reader takes the icon of an item of radios as a chrome length and refuses another value", () => {
  assert.doesNotThrow(() => read(segmented("set-menu-icon")));
  assert.throws(() => read(segmented("nothing")), /the item look icon nothing is no chrome length/);
});

test("the segmented choice of the spec draws its icons at set-menu-icon", () => {
  assert.equal(CONTROLS.components.find((each) => each.name === "controlsSegmented").parts.item.look.icon, "set-menu-icon");
});

test("the page draws the svg of the item at the icon side and keeps its size", () => {
  const css = write("page", "css")(read(segmented("set-menu-icon")));
  assert.ok(css.split("\n").includes(".set-segmented__b svg{flex:none;width:var(--set-menu-icon);height:var(--set-menu-icon)}"), css);
  assert.ok(!write("page", "css")(read(segmented(undefined))).includes("__b svg{"));
});

test("mygo and gpuikit draw the icon of the item at the metric of its look", () => {
  const go = write("mygo", "go")(read(segmented("set-menu-icon")));
  assert.ok(go.includes("ui.Icon(c, s.designIcon(option.Icon)).Size(float32(s.options.Declared.ChromeNumber(\"set-menu-icon\", \"px\")), float32(s.options.Declared.ChromeNumber(\"set-menu-icon\", \"px\"))).Shrink(0)")
    || /ui\.Icon\(c, s\.designIcon\(option\.Icon\)\)\.Size\(s\.metrics\.setMenuIcon, s\.metrics\.setMenuIcon\)\.Shrink\(0\)/.test(go), go);
  const rust = write("gpuikit", "rust")(read(segmented("set-menu-icon")));
  assert.ok(rust.includes('radio.child(Icon::new(icon, d.length("set-menu-icon")).text_color(ink))'), rust);
});
