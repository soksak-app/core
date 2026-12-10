// A row that a press runs (F1987-42.02, docs/spec/notifications.md#notice-center): an entry of the notice center is one press target, a
// row of the role button that takes the focus, shows the pointer cursor and runs its steps in order, as a press of an entry reads it and
// then focuses the card of a card entry. A flag of scrollInto scrolls the row into the view that holds it, as the shown entry does. The
// test reads the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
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
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A pressed grid row of an element name, an item and a label, shown on bg while shown is set and scrolled into view while reveal is. */
const entry = (change = {}) => ({
  name: "sampleEntry",
  family: "notice",
  summary: "a sample entry",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "item", kind: "item" }, { name: "label", kind: "text" }, { name: "children", kind: "children" },
    { name: "shown", kind: "flag" }, { name: "reveal", kind: "flag" }],
  parts: { kind: "row", children: "children", label: "label" },
  look: { columns: ["notice-item-grid", "fr", "auto"], gap: "toast-gap", scrollInto: "reveal" },
  states: [],
  modifiers: [{ modifier: "shown", look: { background: "bg" } }],
  behaviors: ["press"],
  targets: { page: { class: "sample-entry" } },
  ...change,
});

test("a pressed row is a focusable button of the pointer cursor on the page", () => {
  const component = read(entry());
  const js = writerOf("page")(component);
  assert.match(js, /root\.setAttribute\("role", "button"\);/);
  assert.match(js, /root\.tabIndex = 0;/);
  assert.match(js, /if \(item !== ""\) root\.dataset\.key = item;/);
  const css = writerOf("page", 1)(component);
  assert.match(css, /\.sample-entry\{[^}]*cursor:pointer/);
  assert.match(css, /\.sample-entry:focus-visible\{/);
});

test("a row of scrollInto scrolls into view on the page after its caller places it", () => {
  const js = writerOf("page")(read(entry()));
  assert.match(js, /if \(reveal\) queueMicrotask\(\(\) => root\.scrollIntoView\(\{ block: "nearest" \}\)\);/);
});

test("a pressed row runs its steps in order through the binder in mygo and shows its children", () => {
  const go = writerOf("mygo")(read(entry()));
  assert.match(go, /func \(s \*Shell\) sampleEntry\(c \*ui\.Context, name, item, label string, steps \[\]PressStep, children func\(\), shown, reveal bool\)/);
  assert.match(go, /s\.binder\.PressAll\(c, name, item, steps\.\.\.\)\.Grid\(\)/);
  assert.match(go, /\.Role\(ui\.RoleButton\)\.Label\(label\)\.Cursor\(ui\.CursorPointer\)\.ShowChildren\(\)/);
  assert.match(go, /s\.partFocus\(row, row\.FocusVisible\(\), 0\)/);
  assert.match(go, /if reveal \{\n\t\trow\.ScrollIntoView\(\)\n\t\}/);
});

test("a pressed row takes its press and its scroll in gpuikit", () => {
  const rust = writerOf("gpuikit")(read(entry()));
  assert.match(rust, /press: Option<Press>,/);
  assert.match(rust, /pub fn on_press\(mut self, press: Press\) -> Self \{/);
  assert.match(rust, /pub fn scrolled_by\(mut self, scroll: &gpui_kit::ScrollHandle\) -> Self \{/);
  assert.match(rust, /\.track_focus\(&focus\)/);
  assert.match(rust, /\.cursor_pointer\(\)/);
  assert.match(rust, /crate::components::reveal_nearest\(/);
  assert.match(rust, /\.on_press\(press\)/);
});

test("a pressed row needs an element name and the role button", () => {
  assert.throws(() => read(entry({ role: "group" })), /a pressed row has the role button/);
  assert.throws(() => read(entry({ look: { gap: "toast-gap", scrollInto: "shown2" } })), /the look scrollInto shown2 is no flag parameter/);
});
