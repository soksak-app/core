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
