// The title of the debug card from the spec (F1987-7.10, docs/spec/debug.md): the title in the head of the card is debugTitle of
// docs/spec/components/debug.json, at the control text size of the size setting, one line cut with an ellipsis that takes the rest of the
// head before the close button, in every workbench; no workbench draws it by hand any more.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

test("debugTitle is a text of the spec at the control text size, cut with an ellipsis, that grows", () => {
  const spec = JSON.parse(read("docs/spec/components/debug.json"));
  const title = spec.components.find((component) => component.name === "debugTitle");
  assert.ok(title, "debug.json declares debugTitle");
  assert.deepEqual(title.look, { scale: "text-control-at-base", wrap: "ellipsis", color: "fg", grow: 1 });
  assert.equal(readSpec({ components: [title] }, DECLARATION).length, 1);
  const inventory = JSON.parse(read("docs/spec/component-inventory.json")).parts.find((part) => part.name === "debugTitle");
  assert.equal(inventory.spec, "debugTitle");
});

test("every workbench draws the title with the generated part and keeps no hand title", () => {
  const page = read("packages/workbench/components-debug.js");
  assert.match(page, /debugTitleElement\(document, \{ text: name \}\)/);
  assert.doesNotMatch(page + read("packages/workbench/app.css"), /set-card__title/);
  const go = read("packages/workbench-mygo/src/components_debug.go") + read("packages/workbench-mygo/src/debug_screen.go");
  assert.doesNotMatch(go, /drawDebugTitle/);
  assert.match(go, /s\.debugTitle\(c, debugName\)/);
  // The head is DebugHead of the spec since F1987-8.63, which the debug screen fills with the title.
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs") + read("packages/workbench-gpuikit/src/screens.rs");
  assert.match(rust, /DebugTitle::new\(/);
  assert.doesNotMatch(rust, /\.truncate\(\)\s*\.text_size\(style\.text_control\)/);
});
