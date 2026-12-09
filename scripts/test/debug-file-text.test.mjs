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
  assert.match(go, /func \(s \*Shell\) debugFileText\(c \*ui\.Context, name, text string\) ui\.Element \{\n\treturn ui\.Text\([^\n]*\.Selectable\(\)/);
  assert.doesNotMatch(go, /func \(s \*Shell\) drawDebugFileText\(/);
  const screen = read("packages/workbench-mygo/src/debug_screen.go");
  assert.match(screen, /text := s\.debugFileText\(c, "core\.debug\.text", file\.Text\)\n\tif textTail \{/);
});

test("gpuikit draws DebugFileText with no hand text", () => {
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  assert.match(rust, /pub struct DebugFileText \{/);
  assert.doesNotMatch(rust, /pub fn debug_file_text\(/);
  assert.match(read("packages/workbench-gpuikit/src/screens.rs"), /DebugFileText::new\(\s*binder,\s*"core\.debug\.text",/);
});
