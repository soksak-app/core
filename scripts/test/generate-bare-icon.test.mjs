// The bare icon of the view component kit is controlsIcon of the spec (F1987-60.06): the page factory returns the svg of its markup with
// the class set-icon, the generated rules give its box and its stroke, and no hand rule of settings.css draws it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("the bare icon of the kit is the generated controlsIcon on every host", () => {
  const icon = JSON.parse(read("docs/spec/components/controls.json")).components.find((each) => each.name === "controlsIcon");
  assert.equal(icon?.parts.bare, true);
  assert.match(read("packages/workbench/components-form.js"), /export function formIcon\(doc, markup\) \{\n  return controlsIconElement\(doc, \{ icon: markup \}\);/);
  assert.match(read("packages/plugin-api/ui-shapes.js"), /return controlsIconElement\(doc, \{ icon: markup \}\);/);
  assert.match(read("packages/workbench-mygo/src/components_controls.go"), /func \(s \*Shell\) controlsIcon\(c \*ui\.Context, icon string\) ui\.Element/);
  assert.match(read("packages/workbench-gpuikit/src/components_controls.rs"), /pub struct ControlsIcon \{/);
});

test("the generated rules give the bare icon its box and the stroke of its look, and no hand rule does", () => {
  const css = read("packages/workbench/settings.css");
  const begin = css.indexOf("/* generated:begin controlsIcon");
  const block = css.slice(begin, css.indexOf("/* generated:end controlsIcon */"));
  assert.match(block, /\.set-icon\{flex:none;width:var\(--set-menu-icon\);height:var\(--set-menu-icon\)\}/);
  assert.match(block, /\.set-icon:not\(\[stroke-width\]\)\{fill:none;stroke:currentColor;stroke-width:var\(--icon-stroke-icon\)/);
  assert.doesNotMatch(css.replace(block, ""), /^\.set-icon/m);
});
