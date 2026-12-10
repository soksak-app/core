// A holder rule of the sibling before a part (F1987-46.2, docs/spec/host-parity.md#components-from-one-spec): a row drawn directly after
// another part draws over its look, as `.chrome__overlays:not([hidden]) + .chrome__acts {margin-left:0}` keeps the card tools from taking
// the free room of the head that the overlay toggles before them took already. The spec names the sibling with after: true on the holder
// entry of the part. The page writes the rule after the shown sibling, `.<sibling>:not([hidden]) + .<part>`, because a hidden part is
// drawn by no host; mygo and gpuikit take the flag after<sibling>, which the caller sets while it draws the sibling directly before.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

/** A row of no element name that takes the free room of its line before it. */
const row = (name, cls, extra = {}) => ({
  name,
  family: "debug",
  summary: `a ${name}`,
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { gap: "u-1", push: "end" },
  states: [],
  behaviors: [],
  targets: { page: { class: cls } },
  ...extra,
});

const AFTER = [{ holder: "sampleOverlays", after: true, look: { margin: ["u-0"] } }];
const read = (holders) => readSpec({ components: [row("sampleOverlays", "sample-overlays"), row("sampleTools", "sample-tools", { holders })] }, DECLARATION)[1];

test("the reader takes a holder entry after a sibling and refuses after with direct or a flag", () => {
  assert.doesNotThrow(() => read(AFTER));
  assert.throws(() => read([{ ...AFTER[0], after: false }]), /the holder sampleOverlays after is not true/);
  assert.throws(() => read([{ ...AFTER[0], direct: true }]), /the holder sampleOverlays after takes no direct and no flag/);
  assert.throws(() => read([{ ...AFTER[0], flag: "hover" }]), /the holder sampleOverlays after takes no direct and no flag/);
});

test("the page draws the look of the part after its shown sibling, and the factory takes no flag of it", () => {
  const css = write("page", "css")(read(AFTER)).split("\n");
  assert.ok(css.includes(".sample-overlays:not([hidden]) + .sample-tools{margin:0}"), css.join("\n"));
  assert.ok(!/aftersampleoverlays\s*=/.test(write("page", "js")(read(AFTER))));
});

test("mygo takes the flag after the sibling and draws the margin over the push while it is set", () => {
  const go = write("mygo", "go")(read(AFTER));
  assert.match(go, /aftersampleoverlays bool/);
  assert.match(go, /row := ui\.Row\(c\)\.Margin\(0, 0, 0, ui\.Auto\)[^\n]*\n\tif aftersampleoverlays \{\n\t\trow\.Margin\(0, 0, 0, 0\)\n\t\}/);
});

test("gpuikit takes the flag after the sibling and draws the start margin 0 over the push in when", () => {
  const rust = write("gpuikit", "rust")(read(AFTER));
  assert.ok(rust.includes("aftersampleoverlays: bool"), rust);
  assert.match(rust, /\.ml_auto\(\)[\s\S]*\.when\(self\.aftersampleoverlays, \|row\| row\.ml\(gpui_kit::px\(0\.\)\)\)/);
});
