// A search field of the settings is the Search of the design (.c-search, .c-kbd of docs/design/settings-projects-plugins.html:263-266) drawn
// from the spec on every host: the box controlsSearchBox core.settings-tab.search-box holds the icon controlsSearchIcon, the bare field
// controlsSearchField and the key hint controlsSearchKey with its text, and the box draws the border, the hover and the focus of the field
// (docs/spec/settings.md#controls, F1987-7.87).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const page = read("../../packages/workbench/settings-components.js");
const css = read("../../packages/workbench/settings.css");
const go = read("../../packages/workbench-mygo/src/components_settings.go");
const goControls = read("../../packages/workbench-mygo/src/components_controls.go");
const rust = read("../../packages/workbench-gpuikit/src/components_controls.rs");

/** The generated block of name in source. */
function block(source, name) {
  const match = source.match(new RegExp(`generated:begin ${name} [\\s\\S]*?generated:end ${name}\\b[^\\n]*\\n`));
  assert.ok(match, `no block ${name}`);
  return match[0];
}

/** The text of source outside its generated blocks. */
const hand = (source) => source.replace(/[^\n]*generated:begin [\s\S]*?generated:end [^\n]*\n/g, "");

/** The body of the function or method that starts at head in source, up to the next line that closes a top-level block. */
function body(source, head) {
  const start = source.indexOf(head);
  assert.ok(start >= 0, `no ${head}`);
  return source.slice(start, source.indexOf("\n}\n", start));
}

test("the page draws a search from the generated box, icon, field and key", () => {
  const search = body(page, "export function search(");
  for (const factory of ["controlsSearchBoxElement", "controlsSearchIconElement", "controlsSearchFieldElement", "controlsSearchKeyElement",
    "controlsSearchKeyTextElement"]) assert.match(search, new RegExp(`${factory}\\(`), factory);
  assert.match(search, /"core\.settings-tab\.search-box"/);
  // The hand rules of .set-search-c and .set-kbd are gone; the generated blocks draw them.
  assert.doesNotMatch(hand(css), /\.set-search-c > svg|\.set-search-c > \.set-input|^\.set-kbd \{/m);
  assert.match(block(css, "controlsSearchIcon"), /\.set-search-icon\{display:inline-flex;flex:none;width:var\(--set-menu-icon\);height:var\(--set-menu-icon\);color:var\(--muted\)\}/);
});

test("mygo draws a search from the generated box, icon, field and key", () => {
  const search = body(go, "func (s *Shell) drawSearchControl(");
  for (const method of ["s.controlsSearchBox(", "s.controlsSearchIcon(c)", "s.controlsSearchField(", "s.controlsSearchKey(", "s.controlsSearchKeyText("]) {
    assert.ok(search.includes(method), method);
  }
  assert.ok(search.includes('"core.settings-tab.search-box"'));
  assert.doesNotMatch(search, /searchPadStart|searchIconX|kbdX/);
  assert.match(block(goControls, "controlsSearchIcon"), /ui\.Icon\(c, s\.declaredIcon\("search", "design"\)\)/);
});

test("gpuikit draws a search from the generated box, icon, field and key, with no field_frame", () => {
  const search = body(rust, "impl RenderOnce for Search {");
  for (const type of ["ControlsSearchBox::new(", "ControlsSearchIcon::new(", "ControlsSearchField::new(", "ControlsSearchKey::new(", "ControlsSearchKeyText::new("]) {
    assert.ok(search.includes(type), type);
  }
  assert.ok(search.includes('"core.settings-tab.search-box"'));
  assert.doesNotMatch(search, /field_frame\(|set-search-pad-start|set-kbd-x/);
  assert.match(block(rust, "controlsSearchIcon"), /crate::components::Icon::new\("search", size\)\.text_color\(color\)/);
});
