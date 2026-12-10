// The search field of the home is the .ln-search of the design (docs/design/settings-projects-plugins.html:429-433) drawn from the spec on
// every host: the box homeSearchBox core.home.search-box holds the icon homeSearchIcon, the bare field homeSearchField and the key hint of
// the component set (controlsSearchKey, the .c-kbd of the design) with its text, and the box draws the border and the focus of the field,
// so field_frame of gpuikit frames no field (docs/spec/projects.md#project-home, F1987-7.88).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const page = read("../../packages/workbench/components-home.js");
const css = read("../../packages/workbench/home.css");
const go = read("../../packages/workbench-mygo/src/components_home.go");
const rust = read("../../packages/workbench-gpuikit/src/components_home.rs");
const controls = read("../../packages/workbench-gpuikit/src/components_controls.rs");

/** The text of source outside its generated blocks. */
const hand = (source) => source.replace(/[^\n]*generated:begin [\s\S]*?generated:end [^\n]*\n/g, "");

/** The body of the function or method that starts at head in source, up to the next line that closes a top-level block. */
function body(source, head) {
  const start = source.indexOf(head);
  assert.ok(start >= 0, `no ${head}`);
  return source.slice(start, source.indexOf("\n}\n", start));
}

test("the page draws the home search from the generated box, icon, field and key", () => {
  const search = body(page, "export function homeSearch(");
  for (const factory of ["homeSearchBoxElement", "homeSearchIconElement", "homeSearchFieldElement", "controlsSearchKeyElement",
    "controlsSearchKeyTextElement"]) assert.match(search, new RegExp(`${factory}\\(`), factory);
  assert.doesNotMatch(hand(css), /\.home__search-icon\{|\.home__search input\{|\.home__search-key\{/);
});

test("mygo draws the home search from the generated box, icon, field and key", () => {
  const search = body(go, "func (s *Shell) drawHomeSearch(");
  for (const method of ["s.homeSearchBox(", "s.homeSearchIcon(c)", "s.homeSearchField(", "s.controlsSearchKey(", "s.controlsSearchKeyText("]) {
    assert.ok(search.includes(method), method);
  }
  assert.doesNotMatch(search, /homeSearchPadStart|homeSearchIconX|homeSearchKeyEnd|drawnTextField/);
});

test("gpuikit draws the home search from the generated box, icon, field and key, and field_frame is gone", () => {
  const search = body(rust, "impl RenderOnce for HomeSearch {");
  for (const type of ["HomeSearchBox::new(", "HomeSearchIcon::new(", "HomeSearchField::new(", "ControlsSearchKey::new(", "ControlsSearchKeyText::new("]) {
    assert.ok(search.includes(type), type);
  }
  assert.doesNotMatch(rust, /field_frame\(/);
  assert.doesNotMatch(controls, /fn field_frame\(/);
});
