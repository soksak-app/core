// The toggle of a setting is a part of the spec: a button of the role switch, its track and its knob, which the page, mygo and gpuikit
// draw from controlsToggle of docs/spec/components/controls.json (docs/spec/host-parity.md#components-from-one-spec).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the spec names controlsToggle as a switch with a knob part", () => {
  const toggle = JSON.parse(read("docs/spec/components/controls.json")).components.find((each) => each.name === "controlsToggle");
  assert.ok(toggle, "controlsToggle exists");
  assert.equal(toggle.role, "switch");
  assert.equal(toggle.parts.kind, "toggle");
});

test("the page writes the track and the knob of controlsToggle in its block", () => {
  const css = read("packages/workbench/settings.css");
  const block = css.slice(css.indexOf("generated:begin controlsToggle "), css.indexOf("generated:end controlsToggle"));
  assert.match(block, /button\.set-toggle\{/);
  assert.match(block, /\.set-toggle__knob\{/);
  assert.match(block, /\.set-toggle\[aria-checked="true"\]/);
  const factory = read("packages/workbench/components-form.js");
  assert.match(factory, /generated:begin controlsToggle /);
  assert.match(factory, /export function controlsToggleElement\(/);
});

test("mygo and gpuikit draw controlsToggle from the spec", () => {
  assert.match(read("packages/workbench-mygo/src/components_controls.go"), /func \(s \*Shell\) controlsToggle\(/);
  assert.match(read("packages/workbench-gpuikit/src/components_controls.rs"), /pub struct ControlsToggle\b/);
});

test("the disabled state of controlsToggle is read from the spec in each host", () => {
  const go = read("packages/workbench-mygo/src/components_controls.go");
  assert.match(go, /func \(s \*Shell\) controlsToggle\(c \*ui\.Context, name, label string, on, disabled bool\) ui\.Element \{/);
  assert.match(go, /if disabled \{\n\t\tbody\.DimDisabled\(false\)\.Opacity\(/);
  const settings = read("packages/workbench-mygo/src/components_settings.go");
  const draw = settings.slice(settings.indexOf("func (s *Shell) drawSwitch("), settings.indexOf("// toggleLook") > 0 ? settings.length : settings.length);
  assert.doesNotMatch(draw.slice(0, draw.indexOf("\n}\n")), /DimDisabled|Opacity\(/);
  assert.match(read("packages/workbench-gpuikit/src/components_controls.rs"), /pub fn disabled\(mut self, disabled: bool\) -> Self/);
});

// A disabled toggle draws its opacity, a chrome ratio, and its cursor when it names one. An empty disabled part names neither, so the
// page writer had emitted opacity:var(--undefined) and cursor:undefined; the spec must name the opacity, and no output may hold an undefined.
test("a disabled toggle of the spec names its opacity, and no output holds an undefined variable", async () => {
  const generator = await import("../generate-components.mjs");
  const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
  const toggle = JSON.parse(read("docs/spec/components/controls.json")).components.find((each) => each.name === "controlsToggle");
  assert.throws(
    () => generator.readSpec({ components: [{ ...toggle, parts: { ...toggle.parts, disabled: {} } }] }, DECLARATION),
    /a disabled toggle names its opacity/,
  );
  for (const each of generator.TARGETS) {
    const [component] = generator.readSpec({ components: [toggle] }, DECLARATION);
    assert.doesNotMatch(String(each.write(component)), /var\(--undefined\)|:undefined|undefined;/, `${each.target} output of controlsToggle`);
  }
});
