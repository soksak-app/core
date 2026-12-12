// A breakpoint item of a row may name a slot of the row (F1987-71.49, docs/spec/host-parity.md#components-from-one-spec): below
// bp-row-stack a Choice sets its body over its Button, and the body stops growing and stands across the row. The page has no box for
// the slot of a row, so the item rule names the child that the caller sets in it, <class>__<key>; mygo and gpuikit draw the slot in a
// holder, and the item look applies to the holder. The test runs the writers only; it spawns nothing.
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

/** A row of a body slot and the rest, whose stack breakpoint stacks them and lays the body across the row. */
const choice = (items = { body: { fixed: true, alignSelf: "stretch" } }) => ({
  name: "sampleChoice", family: "controls", summary: "a sample choice", element: null, role: null,
  params: [{ name: "body", kind: "children" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: [{ kind: "slot", key: "body", look: { grow: true }, children: "body" }, { kind: "slot", children: "children" }] },
  look: { align: "center", gap: "set-row-gap", width: "fill", breakpoints: [
    { below: "bp-row-stack", look: { direction: "column", align: "start", gap: "u-4", items } }] },
  states: [], behaviors: [], targets: { page: { class: "sample-choice" } },
});

test("the reader takes a breakpoint item that names a slot of the row, and refuses an unknown one", () => {
  assert.doesNotThrow(() => one(choice()));
  assert.throws(() => one(choice({ nowhere: { fixed: true } })), /the look breakpoint bp-row-stack item nowhere is no nested row and no slot/);
  assert.throws(() => one(choice({ body: { alignSelf: "around" } })), /item body alignSelf around is not start, center, end or stretch/);
});

test("the page draws the item of a slot on the child that the caller sets in it", () => {
  const css = write("page", "css")(one(choice()));
  assert.ok(css.includes("@container (width < 320px){.sample-choice{flex-direction:column;align-items:flex-start;gap:var(--u-4)}"
    + ".sample-choice__body{flex:0 0 auto;align-self:stretch}}"), css);
});

test("mygo draws the slot of a key in a holder in the look of its range", () => {
  const go = write("mygo", "go")(one(choice()));
  assert.ok(go.includes("c *ui.Context, body, children func())"), go);
  assert.ok(go.includes('if width > 0 && width < s.step("bp-row-stack") {\n\t\t\tbodyRow = ui.Row(c).Grow(0).Shrink(0).AlignSelf(ui.Stretch)\n'), go);
  assert.ok(go.includes("} else {\n\t\t\tbodyRow = ui.Row(c).Grow(1).Basis(0).MinWidth(0)\n\t\t}\n\t\tbodyRow.Children(body)"), go);
});

test("gpuikit draws the slot of a key in a holder in the look of its range", () => {
  const rust = write("gpuikit", "rust")(one(choice())).replace(/\s+/g, " ").replace(/\( /g, "(").replace(/ \)/g, ")").replace(/, \)/g, ")").replace(/,\)/g, ")");
  assert.ok(rust.includes(".when(below == 1, |row| row.flex_none())"), rust);
  assert.ok(rust.includes(".when(below == 1, |row| row.self_stretch())"), rust);
  assert.ok(rust.includes(".children(self.body)"), rust);
});
