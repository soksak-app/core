// The roles row and tablist of a named row, the least height of a row, and the label of a group on the page (F1987-8.46,
// docs/spec/host-parity.md#components-from-one-spec): a file of the debug list is a row of cells and the strip of the tabs of a set a
// tablist, each named in the page, mygo and gpuikit alike; a group of a label carries its label on the page as on mygo and gpuikit.
// The test reads the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A named row of the role role and a label, with look over its own. */
const row = (role, look = {}) => ({
  name: "sampleRoleRow",
  family: "debug",
  summary: "a sample named row",
  element: "name",
  role,
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "items", kind: "children" }],
  parts: { kind: "row", children: "items", label: "label" },
  look: { gap: "dbg-row-gap", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-role-row" } },
});

test("the reader takes the roles row and tablist on a named row only", () => {
  assert.equal(read(row("row")).role, "row");
  assert.equal(read(row("tablist")).role, "tablist");
  assert.throws(() => read({ ...row("row"), element: null, params: [{ name: "items", kind: "children" }], parts: { kind: "row", children: "items" } }),
    /a row without an element has no role|the role row needs a row of an element name/);
});

test("every host names the role: the attribute on the page, the Role in mygo, the accessible role in gpuikit", () => {
  for (const [role, go] of [["row", "Row"], ["tablist", "TabList"]]) {
    assert.ok(writerOf("page")(read(row(role))).includes(`root.setAttribute("role", "${role}");`), role);
    assert.ok(writerOf("mygo")(read(row(role))).includes(`.Role(ui.Role${go}).Label(label)`), role);
    assert.match(writerOf("gpuikit")(read(row(role))), new RegExp(`accessible\\([^;]*"${role}"`), role);
  }
  const components = readFileSync(join(REPOSITORY, "packages/workbench-gpuikit/src/components.rs"), "utf8");
  assert.ok(components.includes('"row" => Role::Row,') && components.includes('"tablist" => Role::TabList,'));
});

test("a row keeps the least height of its chrome metric in every host, and the reader refuses another value", () => {
  const sample = read(row("row", { minHeight: "dbg-row-h" }));
  assert.ok(writerOf("page", 1)(sample).includes("min-height:var(--dbg-row-h)"));
  assert.ok(writerOf("mygo")(sample).includes(".MinHeight(s.metrics.dbgRowH)"));
  assert.ok(writerOf("gpuikit")(sample).includes('.min_h(self.look.length("dbg-row-h"))'));
  assert.throws(() => read(row("row", { minHeight: "nowhere" })), /minHeight/);
});

test("a group of a label takes its element name and its label on the page, as mygo and gpuikit name it", () => {
  const page = writerOf("page")(read(row("group")));
  assert.ok(page.includes('export function sampleRoleRowElement(root, { name, label = "" } = {})'), page);
  assert.ok(page.includes("if (name !== undefined) root.dataset.expose = name;"), page);
  assert.ok(page.includes('root.setAttribute("role", "group");') && page.includes('root.setAttribute("aria-label", label);'), page);
  const debug = readFileSync(join(REPOSITORY, "packages/workbench/components-debug.js"), "utf8");
  assert.ok(debug.includes('["core.debug.state.differences", "차이"], ["core.debug.state.tree", "상태"], ["core.debug.timeline.rows", "타임라인"]'));
});

test("a row of a border keeps its padding and its width in mygo, as the page and gpuikit draw them", () => {
  const look = { padding: ["u-0", "set-card-head-pad-end", "u-0", "set-card-head-pad-start"], width: "fill", border: { sides: ["bottom"], color: "edge" } };
  const go = writerOf("mygo")(read({ ...row("group", look), element: null, role: null, params: [{ name: "items", kind: "children" }], parts: { kind: "row", children: "items" } }));
  assert.ok(go.includes(".Padding(0, s.metrics.setCardHeadPadEnd, 0, s.metrics.setCardHeadPadStart).FillWidth()"), go);
  assert.ok(go.includes(".BorderWidth(0, 0, s.palette.BorderWidth, 0)"), go);
});
