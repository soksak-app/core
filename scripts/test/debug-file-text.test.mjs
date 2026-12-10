// The text of a shown file from the spec (F1987-7.18, docs/spec/debug.md): debugFileText of docs/spec/components/debug.json is a text
// of the wrap pre and the look selectable, which keeps the lines of the file, wraps each anywhere and lets the pointer select it; every
// workbench draws it in its generated block, mygo returns it so the tail view reveals its end, and the hand text is gone.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const spec = () => JSON.parse(read("docs/spec/components/debug.json")).components;
const inventory = () => JSON.parse(read("docs/spec/component-inventory.json")).parts;
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

test("the spec names the file text a selectable text of the wrap pre", () => {
  const text = spec().find((each) => each.name === "debugFileText");
  assert.equal(text.parts.kind, "text");
  assert.equal(text.look.wrap, "pre");
  assert.equal(text.look.selectable, true);
  assert.equal(text.look.mono, true);
  assert.equal(text.targets.page.tag, "pre");
  assert.equal(inventory().find((part) => part.name === "debugFileText").spec, "debugFileText");
});

test("the generator refuses a selectable look that is not true", () => {
  const text = structuredClone(spec().find((each) => each.name === "debugFileText"));
  text.look.selectable = false;
  // The file text follows its end, which only a selectable text does (F1987-36.02); without the follow the look itself is refused.
  assert.throws(() => readSpec({ components: [text] }, DECLARATION), /only a selectable text follows its end/);
  delete text.follow;
  assert.throws(() => readSpec({ components: [text] }, DECLARATION), /selectable is not true/);
});

test("the page draws the file text from the spec", () => {
  const css = read("packages/workbench/app.css");
  assert.match(css, /generated:begin debugFileText[^\n]*\n\.dbg-card__text\{[^}]*white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;margin:0/);
  const js = read("packages/workbench/components-debug.js");
  assert.match(js, /const el = doc\.createElement\("pre"\);\n  el\.className = "dbg-card__text";/);
  assert.match(js, /debugFileTextElement\(document, \{ name: "core\.debug\.text", text: "" \}\)/);
  assert.doesNotMatch(js, /'<pre class="dbg-card__text"/);
});

test("mygo draws debugFileText and reveals the end of the returned text", () => {
  const go = read("packages/workbench-mygo/src/components_debug.go");
  assert.match(go, /func \(s \*Shell\) debugFileText\(c \*ui\.Context, name, text string, tail bool\) ui\.Element \{\n\tline := ui\.Text\([^\n]*\.Selectable\(\)[^\n]*\n\tif tail \{\n\t\tline\.ScrollIntoView\(ui\.ScrollIntoViewOptions\{Block: ui\.ScrollEnd\}\)\n\t\}\n\treturn line\n/);
  assert.doesNotMatch(go, /func \(s \*Shell\) drawDebugFileText\(/);
  const screen = read("packages/workbench-mygo/src/debug_screen.go");
  assert.match(screen, /s\.debugFileText\(c, "core\.debug\.text", file\.Text, textTail\)/);
  assert.doesNotMatch(screen, /ScrollIntoView/);
});

// F1987-36.02: follow names the flag of a selectable text that shows its end; the component scrolls in every host.
test("the spec follows the tail of the file text and the generator refuses a follow of no flag", () => {
  const text = spec().find((each) => each.name === "debugFileText");
  assert.equal(text.follow, "tail");
  assert.equal(text.params.find((param) => param.name === "tail").kind, "flag");
  const wrong = structuredClone(text);
  wrong.follow = "text";
  assert.throws(() => readSpec({ components: [wrong] }, DECLARATION), /the follow text is no flag/);
  const js = read("packages/workbench/components-debug.js");
  assert.match(js, /if \(tail\) queueMicrotask\(\(\) => el\.scrollIntoView\?\.\(\{ block: "end" \}\)\);/);
  // gpuikit scrolls the handle that its caller gives while tail is set, and the pane scrolls nothing by hand (F1987-36.12).
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  assert.match(rust, /pub fn scrolled_by\(mut self, scroll: &gpui_kit::ScrollHandle\) -> Self \{/);
  assert.match(rust, /if self\.tail\n\s*&& let Some\(scroll\) = &self\.scroll\n\s*\{\n\s*scroll\.scroll_to_bottom\(\);/);
  assert.doesNotMatch(rust.slice(rust.indexOf("pub fn debug_pane(")), /^\s*scroll\.scroll_to_bottom\(\);\n(?:.|\n)*?\n}/);
  assert.match(read("packages/workbench-gpuikit/src/screens.rs"), /\.scrolled_by\(&draw\.fields\.debug_scroll\)/);
});

test("gpuikit draws DebugFileText with no hand text", () => {
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  assert.match(rust, /pub struct DebugFileText \{/);
  assert.doesNotMatch(rust, /pub fn debug_file_text\(/);
  assert.match(read("packages/workbench-gpuikit/src/screens.rs"), /DebugFileText::new\(\s*binder,\s*"core\.debug\.text",\s*text\.clone\(\),\s*shown\.tail,/);
});

// F1987-8.61: the selection of a selectable text is the focus color mixed into bg at rename-selection-mix, the selection of the rename
// field, in every host; mygo names the text by its text, and gpuikit draws it as the selectable text of gpui-base, whose selection the
// window holds in its text selection layer and copies with the copy key of the root.
const SELECTION_CSS = "color-mix(in srgb, var(--focus) var(--rename-selection-mix), var(--bg))";

test("the page selects the file text in the workbench selection color", () => {
  const css = read("packages/workbench/app.css");
  assert.ok(css.includes(`.dbg-card__text::selection{background:${SELECTION_CSS}}`));
});

test("mygo names the selectable file text by its text and selects it in the workbench selection color", () => {
  const go = read("packages/workbench-mygo/src/components_debug.go");
  assert.match(go, /\.Selectable\(\)\.SelectionColor\(mixed\(s\.palette\.Focus, s\.palette\.Bg, s\.chromePercent\("rename-selection-mix"\)\)\)[^\n]*\.Label\(text\)\n/);
});

test("gpuikit draws the file text as the selectable text of gpui-base", () => {
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  const block = rust.slice(rust.indexOf("generated:begin debugFileText"), rust.indexOf("generated:end debugFileText"));
  assert.match(block, /gpui_kit::base::SelectableText::new\(\s*ElementId::Name\(self\.name\.clone\(\)\),\s*self\.text\.clone\(\),?\s*\)/);
  assert.match(block, /\.selection_color\(\s*crate::components::mix\(\s*self\.look\.palette\.focus,\s*declarations\(\)\.share\("rename-selection-mix"\),\s*self\.look\.palette\.bg,?\s*\)\s*\.into\(\),?\s*\)/);
});

test("a gpuikit window holds the text selection layer and copies the selection", () => {
  const chrome = read("packages/workbench-gpuikit/src/components_chrome.rs");
  const root = chrome.slice(chrome.indexOf("impl RenderOnce for WindowRoot"), chrome.indexOf("generated:begin chromeBrand"));
  assert.match(root, /\.key_context\("Root"\)/);
  assert.match(root, /\.child\(TextSelectionLayer\)/);
  assert.match(root, /TextSelection::selected_text\(window, cx\)/);
  assert.match(read("packages/host/gpuikit/src/host.rs"), /application\.run\(move \|cx: &mut App\| \{\n(\s+\/\/[^\n]*\n)*\s+gpui_kit::init\(cx\);/);
});
