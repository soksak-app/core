// The layout of the timeline filter (F1987-7.15, docs/spec/debug.md): the text field of the rows sits in the bar of the timeline after its
// buttons and fills the rest of the bar; the other fields and the selects share the lines of the wrapping filter row, debugFilterRow of
// docs/spec/components/debug.json, each from the basis w-sort and growing, so several stand on a line. A row takes the look wrap {basis},
// which the generator writes in every workbench.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the spec names the wrapping filter row of a basis", () => {
  const row = JSON.parse(read("docs/spec/components/debug.json")).components.find((each) => each.name === "debugFilterRow");
  assert.equal(row.parts.kind, "row");
  assert.deepEqual(row.look.wrap, { basis: "w-sort" });
  assert.equal(JSON.parse(read("docs/spec/component-inventory.json")).parts.find((part) => part.name === "debugFilterRow").spec, "debugFilterRow");
});

test("the page wraps the filter row and puts the text field in the bar", () => {
  const css = read("packages/workbench/app.css");
  assert.match(css, /\.dbg-card__filters\{display:flex;[^}]*flex-wrap:wrap/);
  assert.match(css, /\.dbg-card__filters > \*\{flex:1 1 var\(--w-sort\);min-width:0\}/);
  assert.doesNotMatch(css, /\.dbg-card__filters,/, "a hand rule draws the filter row");
  const ui = read("packages/workbench/debug-ui.js");
  assert.match(ui, /\.dbg-card__timeline \.dbg-card__bar"\)\.append\(text\)/);
  assert.match(read("packages/workbench/components-debug.js"), /debugFilterRowElement\(/);
});

test("mygo draws the filter row with debugFilterRow and the text field in the bar", () => {
  const go = read("packages/workbench-mygo/src/components_debug.go");
  assert.match(go, /func \(s \*Shell\) debugFilterRow\(c \*ui\.Context, items \.\.\.func\(\)\) \{/);
  assert.match(go, /\.Wrap\(\)/);
  assert.match(go, /ui\.Box\(c\)\.Basis\(basis\)\.Grow\(1\)\.Shrink\(1\)\.MinWidth\(0\)\.Children\(item\)/);
  assert.doesNotMatch(go, /func \(s \*Shell\) drawDebugFilterRow\(/);
  const screen = read("packages/workbench-mygo/src/debug_screen.go");
  assert.match(screen, /s\.debugFilterRow\(c, items\.\.\.\)/);
  const bar = screen.slice(screen.indexOf("func (s *Shell) drawDebugTimeline("), screen.indexOf("s.drawTimelineFilters("));
  assert.match(bar, /drawDebugFilterField\(c, st, timeline, "text", "text", "찾을 글자", timeline\.Filter\.Text\)/);
});

test("gpuikit draws the filter row with DebugFilterRow and the text field in the bar", () => {
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  assert.match(rust, /pub struct DebugFilterRow \{/);
  assert.match(rust, /\.flex_wrap\(\)/);
  assert.match(rust, /div\(\)\s*\.flex_basis\(basis\)\s*\.flex_grow\(1\.\)\s*\.flex_shrink\(1\.\)\s*\.min_w_0\(\)\s*\.child\(child\)/);
  assert.doesNotMatch(rust, /pub fn debug_filter_row\(/);
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  assert.match(screens, /DebugFilterRow::new\(/);
  // The text field is the last item of the bar of the timeline, DebugBar of the spec since F1987-7.16, whose items are its parts.
  assert.match(screens, /\.parts\(omitted\)\s*\.part\(text\);/);
});

test("debug.md no longer gives each filter control a line of its own", () => {
  for (const path of ["docs/spec/debug.md", "docs/spec/debug.ko.md"]) {
    const text = read(path);
    assert.doesNotMatch(text, /takes a line of its own|저마다 한 줄을 차지/, path);
  }
  assert.match(read("docs/spec/debug.md"), /w-sort/);
});
