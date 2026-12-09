// The text area (F1987-6.91, docs/spec/host-parity.md#components-from-one-spec): a field of rows and maxRows, rows lines high, which grows
// with its text up to maxRows lines and scrolls past them, as the composer of the room. The page writes a textarea, mygo TextAreaBase with
// Lines and gpuikit the Textarea of gpui-base with a state of auto_grow. This test runs only the page, mygo and gpuikit writers of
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

/** A field of the family room of the parts fields and the look look. */
const field = (parts, look = { size: "size-base", color: "fg", border: "edge", radius: "r-2" }) => ({
  name: "sampleComposer", family: "room", summary: "a sample composer", element: "name", role: "textbox",
  params: [{ name: "name", kind: "element" }, { name: "value", kind: "text" }, { name: "hint", kind: "text" }],
  parts: { kind: "field", value: "value", type: "text", placeholder: "hint", ...parts }, look, states: [], behaviors: [],
  targets: { page: { class: "sample-composer" } },
});
const AREA = { rows: 1, maxRows: 8 };

test("the reader takes rows and maxRows of whole lines and refuses a height or a number", () => {
  assert.doesNotThrow(() => one(field(AREA)));
  assert.throws(() => one(field({ rows: 0, maxRows: 8 })), /the field rows 0 is no whole number of lines from 1/);
  assert.throws(() => one(field({ rows: 3, maxRows: 2 })), /the field maxRows 2 is no whole number from rows to 20/);
  assert.throws(() => one(field({ rows: 1 })), /the field maxRows undefined is no whole number from rows to 20/);
  assert.throws(() => one(field({ ...AREA, type: "number" })), /a text area holds text, not number/);
  assert.throws(() => one(field(AREA, { size: "size-base", height: { text: "base", space: "u-2" } })), /a text area takes its height from its rows/);
});

test("the page writes a textarea of its rows that grows at each input up to maxRows lines", () => {
  const js = write("page", "js")(one(field(AREA)));
  assert.match(js, /const el = doc\.createElement\("textarea"\);/);
  assert.match(js, /el\.rows = 1;/);
  assert.match(js, /el\.addEventListener\("input", \(\) => \{\n    el\.style\.height = "auto";\n    el\.style\.height = `\$\{el\.scrollHeight\}px`;\n  \}\);/);
  assert.doesNotMatch(js, /el\.type =/);
  const css = write("page", "css")(one(field(AREA)));
  assert.match(css, /textarea\.sample-composer\{box-sizing:border-box;[^}]*padding-block:0;resize:none;overflow-y:auto;max-height:calc\(8lh \+ var\(--bw\) \+ var\(--bw\)\)/);
  assert.doesNotMatch(css, /input\.sample-composer/);
});

test("mygo writes a text area of its lines", () => {
  const go = write("mygo", "go")(one(field(AREA)));
  assert.match(go, /field := s\.binder\.Bound\(ui\.TextAreaBase\(c, value\)\.Lines\(1, 8\), name\)/);
});

test("gpuikit edits a textarea state that the component makes with auto_grow", () => {
  const rust = write("gpuikit", "rust")(one(field(AREA)));
  assert.match(rust, /state: gpui_kit::Entity<gpui_kit::base::input::TextareaState>,/);
  assert.match(rust, /pub fn state\(\n        window: &mut Window,\n        cx: &mut App,\n    \) -> gpui_kit::Entity<gpui_kit::base::input::TextareaState> \{/);
  assert.match(rust, /gpui_kit::base::input::TextareaState::new\(window, cx\)\.auto_grow\(1, 8\)/);
  assert.match(rust, /\.child\(gpui_kit::base::input::Textarea::new\(&self\.state\)\);/);
});
