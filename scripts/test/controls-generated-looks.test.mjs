// Looks of generated controls that the hosts must keep (F1987-30). The Folder holds the path and the Browse button; in a narrow column
// of mygo its row must not shrink below its content, so its look is fixed and every host draws it unshrinking.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const block = (text, name) => {
  const at = text.indexOf(`generated:begin ${name} `);
  assert.ok(at >= 0, `no generated block ${name}`);
  return text.slice(at, text.indexOf(`generated:end ${name}`, at));
};

test("the generated Folder does not shrink in a narrow column in mygo and gpuikit", () => {
  assert.match(block(read("packages/workbench-mygo/src/components_controls.go"), "controlsFolder"), /\.Shrink\(0\)/);
  assert.match(block(read("packages/workbench-gpuikit/src/components_controls.rs"), "controlsFolder"), /\.(?:flex_none|flex_shrink_0)\(\)/);
});

// The Badge is a text of children: its optional icon and its text in the color of its tone, on the tone at its mix (F1987-30.06). Each
// host draws it only in the generated block of controlsBadge, so no hand badge is left.
test("the Badge is drawn from the spec in every host", async () => {
  const { repositoryCoverage } = await import("../component-coverage.mjs");
  const badge = repositoryCoverage().find((state) => state.name === "controlsBadge");
  assert.ok(badge.fromSpec, `controlsBadge is drawn by hand: ${JSON.stringify(badge.hosts)}`);
  assert.match(block(read("packages/workbench-mygo/src/components_controls.go"), "controlsBadge"), /\.Row\(\)\.AlignItems\(ui\.Center\)/);
  assert.match(block(read("packages/workbench/settings.css"), "controlsBadge"), /\.set-badge > svg\{[^}]*flex:none\}/);
});

// The applied mark of a project override in the common scope is the warn badge whose press opens the project scope
// (docs/spec/settings.md#scope-of-a-control); each host draws it only in the generated block of controlsAppliedMark.
test("the applied mark is drawn from the spec in every host", async () => {
  const { repositoryCoverage } = await import("../component-coverage.mjs");
  const mark = repositoryCoverage().find((state) => state.name === "controlsAppliedMark");
  assert.ok(mark.fromSpec, `controlsAppliedMark is drawn by hand: ${JSON.stringify(mark.hosts)}`);
  assert.match(block(read("packages/workbench/settings.css"), "controlsAppliedMark"),
    /button\.set-applied\{[^}]*background:color-mix\(in srgb, var\(--warn\) var\(--set-badge-mix\), transparent\)[^}]*color:var\(--warn\)/);
  assert.match(read("packages/workbench/settings-components.js"), /controlsAppliedMarkElement\(document, \{ name: "core\.settings-tab\.applied", item: key, label: text \}\)/);
});

// A button of the page takes the font of the system unless its rule resets it; the segments and the overlay toggle reset it in their
// generated rules by the look reset font, so no hand rule of several selectors resets it (F1987-30.10).
test("the segments and the overlay toggle reset the font in their generated rules", () => {
  const css = read("packages/workbench/settings.css");
  assert.doesNotMatch(css, /^\.set-overlay-toggle,\n\.set-segmented__b \{/m);
  assert.match(block(css, "controlsSegmented"), /\.set-segmented__b\{font:inherit;letter-spacing:inherit;/);
  assert.match(block(css, "controlsOverlayToggle"), /button\.set-overlay-toggle\{font:inherit;letter-spacing:inherit;/);
});

// The range of a Slider runs the change that its parts name: the value at each move and once more, done, at the release (F1987-30.12).
// Each host draws the Slider from controlsSlider and controlsSliderRange, and gpuikit subscribes to no slider event by hand.
test("the Slider and its range are drawn from the spec in every host and run their change", async () => {
  const { repositoryCoverage } = await import("../component-coverage.mjs");
  for (const name of ["controlsSlider", "controlsSliderRange"]) {
    const state = repositoryCoverage().find((each) => each.name === name);
    assert.ok(state.fromSpec, `${name} is drawn by hand: ${JSON.stringify(state.hosts)}`);
  }
  const rust = read("packages/workbench-gpuikit/src/components_controls.rs");
  assert.match(block(rust, "controlsSliderRange"), /crate::components::range_change\(&self\.state, change, window, cx\)/);
  assert.doesNotMatch(rust.replace(block(rust, "controlsSliderRange"), ""), /SliderEvent::/);
  assert.match(block(read("packages/workbench-mygo/src/components_controls.go"), "controlsSliderRange"), /change func\(value float64, done bool\)/);
  assert.match(block(read("packages/workbench/components-form.js"), "controlsSliderRange"), /el\.addEventListener\("change", \(\) => change\(Number\(el\.value\), true\)\);/);
});

// A help line shows only by its flag shown: its reveal names no hover group, so no host draws a hover of a group that no holder has
// (F1987-30.14).
test("the help line reveals by its flag alone in every host", () => {
  const css = block(read("packages/workbench/settings.css"), "controlsHelpLine");
  assert.doesNotMatch(css, /:hover/);
  assert.match(css, /\.set-help\[data-shown="true"\]\{display:flex\}/);
  const go = block(read("packages/workbench-mygo/src/components_controls.go"), "controlsHelpLine");
  assert.doesNotMatch(go, /hovered/);
  assert.doesNotMatch(block(read("packages/workbench-gpuikit/src/components_controls.rs"), "controlsHelpLine"), /group_hover/);
});

test("the text box of no element name is the generated box in every host", () => {
  const rust = read("packages/workbench-gpuikit/src/components_controls.rs");
  assert.match(block(rust, "controlsTextBox"), /if self\.name\.is_empty\(\) \{\n\s+return row\.into_any_element\(\);/);
  assert.match(rust, /ControlsTextBox::new\(&self\.binder, "", "", self\.look\.unframed\(\)\)/);
  assert.match(block(read("packages/workbench-mygo/src/components_controls.go"), "controlsTextBox"), /at := c\n\tif name != "" \{/);
});
