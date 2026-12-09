// The windowed list (F1987-6.93, docs/spec/host-parity.md#components-from-one-spec): a list part of a count parameter builds only the
// rows in view and one view above and below them, each row the element that the caller builds for its index, and tells the caller the
// window it shows, so the caller fetches the rows it lacks (ui.rows); a list of stick end starts at its end and keeps it in view while the
// person has not scrolled away. Every list measures its rows. The page writes a scroller of two spacers around the rows it draws, mygo a
// List of a ListState and gpuikit the list element of gpui of a ListState. This test runs only the page, mygo and gpuikit writers of
// scripts/generate-components.mjs on sample components and reads the declaration; it starts no process and does not reach the writer of
// the plugin binding.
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

/** A list of the family room whose part is parts. */
const list = (parts = { kind: "list", count: "count", stick: "end" }, params = []) => ({
  name: "sampleLog", family: "room", summary: "a sample log", element: "name", role: "list",
  params: [{ name: "name", kind: "element" }, { name: "count", kind: "number" }, ...params],
  parts, look: {}, states: [], behaviors: [], targets: { page: { class: "sample-log" } },
});

test("the reader takes a list of a count parameter and stick end, with the role list", () => {
  assert.doesNotThrow(() => one(list()));
  assert.doesNotThrow(() => one(list({ kind: "list", count: "count" })));
  assert.throws(() => one(list({ kind: "list", count: "name" })), /its list counts name, which is no number parameter/);
  assert.throws(() => one(list({ kind: "list", count: "count", stick: "start" })), /the list stick start is not end/);
  assert.throws(() => one({ ...list(), role: "group" }), /a list part needs the role list/);
  assert.throws(() => one({ ...list(), look: { gap: "u-1" } }), /the look has the unknown field gap/);
});

test("the page draws the window of rows between two spacers, measures them and tells the window", () => {
  const js = write("page", "js")(one(list()));
  assert.match(js, /export function sampleLogElement\(doc, \{ name, count = 0, row, key = \(index\) => index, want = \(\) => \{\} \} = \{\}\) \{/);
  assert.match(js, /el\.setAttribute\("role", "list"\);/);
  assert.match(js, /el\.dataset\.expose = name;/);
  assert.match(js, /el\.addEventListener\("scroll", draw\);/);
  assert.match(js, /heights\.set\(key\(index\), node\.offsetHeight\);/);
  assert.match(js, /want\(from, to\);/);
  assert.match(js, /el\.update = \(next, changed = \[\]\) => \{/);
  assert.match(js, /if \(end\) el\.scrollTop = el\.scrollHeight;/);
  const css = write("page", "css")(one(list()));
  assert.match(css, /\.sample-log\{display:flex;flex-direction:column;min-height:0;overflow-y:auto\}/);
  assert.match(css, /\.sample-log-rows\{display:flex;flex-direction:column\}/);
});

test("mygo draws a List of the ListState of the caller, follows its end and tells the window once per change", () => {
  const go = write("mygo", "go")(one(list()));
  assert.match(go, /func \(s \*Shell\) sampleLog\(c \*ui\.Context, name string, state \*ui\.ListState, count int, row func\(index int\), want func\(from, to int\)\) ui\.Element \{/);
  assert.match(go, /state\.FollowEnd = true/);
  assert.match(go, /s\.binder\.Bound\(ui\.List\(c, state, count, row\), name\)\.Role\(ui\.RoleList\)/);
  assert.match(go, /first, last := state\.Visible\(\)/);
  assert.match(go, /want\(from, to\)/);
  assert.doesNotMatch(write("mygo", "go")(one(list({ kind: "list", count: "count" }))), /FollowEnd/);
});

test("gpuikit draws the list element of gpui of a ListState that follows the tail and tells the window as it scrolls", () => {
  const rust = write("gpuikit", "rust")(one(list()));
  assert.match(rust, /pub struct SampleLog \{/);
  assert.match(rust, /state: gpui_kit::ListState,/);
  assert.match(rust, /row: Rc<dyn Fn\(usize, &mut Window, &mut App\) -> AnyElement>,/);
  assert.match(rust, /gpui_kit::ListState::new\(count, gpui_kit::ListAlignment::Bottom, gpui_kit::px\(0\.\)\)/);
  assert.match(rust, /state\.set_follow_mode\(gpui_kit::FollowMode::Tail\);/);
  assert.match(rust, /self\.state\.splice\(old\.\.old, self\.count - old\)/);
  assert.match(rust, /\.set_scroll_handler\(/);
  assert.match(rust, /gpui_kit::list\(self\.state\.clone\(\), /);
  assert.match(rust, /\.role\("list"\)/);
  assert.match(write("gpuikit", "rust")(one(list({ kind: "list", count: "count" }))), /gpui_kit::ListAlignment::Top/);
});
