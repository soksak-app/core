// The breakpoints of a row of no element name that change its padding, its least height, its alignment and its nested rows
// (F1987-31.09, docs/spec/host-parity.md#components-from-one-spec): below bp-row-narrow a settings row gives its label a share of the row
// and its control the rest, and below bp-row-stack it stacks them, as the narrow rules of the settings tab did by hand. The page draws
// each breakpoint in a container query of the holder, mygo draws the one range that the width of the row in the previous frame is in,
// and gpuikit the range of the count that its canvas measured. The test runs the writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A row of a label and a control, each a nested row, whose breakpoints change both. */
const line = (items = {}) => ({
  name: "sampleLine", family: "settings", summary: "a sample line", element: null, role: null,
  params: [{ name: "label", kind: "children" }, { name: "control", kind: "children" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: [
    { kind: "row", key: "label", look: { direction: "column", grow: true, gap: "u-2" }, children: [{ kind: "slot", children: "label" }] },
    { kind: "row", key: "control", look: { fixed: true, width: "set-control-w", align: "center", justify: "end", gap: "u-4" }, children: [{ kind: "slot", children: "control" }] },
    { kind: "slot", children: "children" }] },
  look: { align: "center", gap: "set-row-gap", width: "fill", breakpoints: [
    { below: "bp-row-narrow", look: { gap: "u-6", items: { label: { fixed: true, maxWidth: "set-row-label-max" }, control: { grow: true, justify: "start", minHeight: "field-h" }, ...items } } },
    { below: "bp-row-stack", look: { direction: "column", align: "stretch", gap: "u-2", items: { label: { maxWidth: "none" }, control: { fixed: true, width: "fill", minHeight: "u-0" } } } }] },
  states: [], behaviors: [], targets: { page: { class: "sample-line" } },
});

/** A column of padding whose breakpoints change its padding and its least height. */
const box = () => ({
  name: "sampleBox", family: "settings", summary: "a sample box", element: null, role: null,
  params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" },
  look: { direction: "column", width: "fill", padding: ["set-row-pad-y", "set-row-pad-x"], breakpoints: [
    { below: "bp-row-narrow", look: { padding: ["u-2", "u-6"], minHeight: "u-0" } }, { below: "bp-row-stack", look: { padding: ["u-4", "u-6"] } }] },
  states: [], behaviors: [], targets: { page: { class: "sample-box" } },
});

test("the reader takes breakpoints of a row of no element name that change its padding and its nested rows, and refuses others", () => {
  assert.doesNotThrow(() => one(line()));
  assert.doesNotThrow(() => one(box()));
  assert.throws(() => one(line({ value: { grow: true } })), /the look breakpoint bp-row-narrow item value is no nested row/);
  assert.throws(() => one(line({ label: { flex: 1 } })), /the look breakpoint bp-row-narrow item label has the unknown field flex/);
  assert.throws(() => one(line({ label: { grow: true, fixed: true } })), /item label both grows and is fixed/);
  assert.throws(() => one(line({ label: { maxWidth: "nowhere" } })), /item label maxWidth nowhere is no step of the scale and no chrome metric/);
});

test("the page draws each breakpoint of the row and of its nested rows in a container query of the holder", () => {
  const css = write("page", "css")(one(line()));
  assert.match(css, /^\.sample-line__control\{[^}]*justify-content:flex-end[^}]*\}$/m);
  assert.ok(css.includes(":has(> .sample-line){container-type:inline-size}"), css);
  assert.ok(css.includes("@container (width < 480px){.sample-line{gap:var(--u-6)}.sample-line__label{flex:0 0 auto;max-width:var(--set-row-label-max)}"
    + ".sample-line__control{justify-content:flex-start;flex:1 1 0;min-width:0;min-height:var(--field-h)}}"), css);
  assert.ok(css.includes("@container (width < 320px){.sample-line{flex-direction:column;align-items:stretch;gap:var(--u-2)}.sample-line__label{max-width:none}"
    + ".sample-line__control{flex:0 0 auto;width:var(--fill);min-height:0}}"), css);
  // The breakpoints follow the rules of the nested rows, which they override at the same specificity.
  assert.ok(css.indexOf("@container (width < 480px)") > css.indexOf(".sample-line__control{display:flex"), css);
  assert.ok(write("page", "css")(one(box())).includes("@container (width < 480px){.sample-box{padding:var(--u-2) var(--u-6);min-height:0}}"));
});

test("mygo draws the one range that the width is in, narrowest first, on the row and on its nested rows", () => {
  const go = write("mygo", "go")(one(line()));
  assert.match(go, /width := row\.LayoutBounds\(\)\.W/);
  assert.ok(go.includes('\tif width > 0 && width < s.step("bp-row-stack") {\n\t\trow.Column().AlignItems(ui.Stretch).Gap(s.step("u-2"))\n\t} else if width > 0 && width < s.step("bp-row-narrow") {\n\t\trow.Gap(s.step("u-6"))\n\t}'), go);
  // A nested row is made in the look of its range: a fixed label takes no growth, and a control of the width fill fills the row.
  assert.ok(go.includes("\t\tvar labelRow ui.Element\n"), go);
  assert.ok(go.includes('} else if width > 0 && width < s.step("bp-row-narrow") {\n\t\t\tlabelRow = ui.Column(c).Shrink(0).Gap(s.step("u-2")).MaxWidthPercent(float32(s.options.Declared.ChromeNumber("set-row-label-max", "%")))\n'), go);
  assert.ok(go.includes("} else {\n\t\t\tlabelRow = ui.Column(c).Grow(1).Basis(0).MinWidth(0).MinHeight(0).Gap(s.step(\"u-2\"))\n\t\t}\n\t\tlabelRow.Children(func() {"), go);
  assert.ok(go.includes("controlRow = ui.Row(c).FillWidth().Shrink(0).AlignItems(ui.Center).Justify(ui.Start).Gap(s.step(\"u-4\")).MinHeight(0)"), go);
  assert.ok(go.includes(".Grow(1).Basis(0).MinWidth(0).MinHeight(0).AlignItems(ui.Center).Justify(ui.Start).Gap(s.step(\"u-4\")).MinHeight(s.metrics.fieldH)"), go);
  const padded = write("mygo", "go")(one(box()));
  assert.ok(padded.includes('row.Padding(s.step("u-4"), s.step("u-6"), s.step("u-4"), s.step("u-6")).MinHeight(0)'), padded);
});

test("gpuikit keys the measured count of a row of no element name by its component and draws each range on the row and its nested rows", () => {
  const rust = write("gpuikit", "rust")(one(line())).replace(/\s+/g, " ").replace(/\( /g, "(").replace(/ \)/g, ")").replace(/, \)/g, ")").replace(/,\)/g, ")");
  // Two sibling rows of no element name are two places, so each keeps its own measured width (F1987-31.10).
  assert.ok(rust.includes('ElementId::Name(format!("sampleLine.below.{}", self.place).into())'), rust);
  assert.ok(rust.includes("pub fn new(place: impl Into<SharedString>, look: FrameLook)"), rust);
  assert.ok(rust.includes(".when(below == 2, |row| row.flex_col())"), rust);
  assert.ok(rust.includes(".when(below == 1, |row| row.gap(self.look.step(\"u-6\")))"), rust);
  assert.ok(rust.includes('.when(below == 1, |row| { row.max_w(gpui_kit::relative(declarations().share("set-row-label-max"))) })'), rust);
  assert.ok(rust.includes(".when(below == 2, |row| row.w_full())"), rust);
  assert.ok(rust.includes(".when(below == 1, |row| row.flex_grow(1.))"), rust);
  assert.ok(rust.includes(".justify_end()"), rust);
});
