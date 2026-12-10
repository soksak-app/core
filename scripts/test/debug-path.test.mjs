// The path of the debug view from the spec (F1987-7.09, docs/spec/debug.md): the one-line name of a file in a file row and in the bar of a
// shown file or state file is debugPath of docs/spec/components/debug.json, at the control text size of the size setting, cut with an
// ellipsis and taking the rest of its row, in every workbench; no workbench draws it by hand any more.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

test("debugPath is a text of the spec at the control text size, cut with an ellipsis, that grows", () => {
  const spec = JSON.parse(read("docs/spec/components/debug.json"));
  const path = spec.components.find((component) => component.name === "debugPath");
  assert.ok(path, "debug.json declares debugPath");
  assert.deepEqual(path.look, { scale: "text-control-at-base", wrap: "ellipsis", color: "fg", grow: 1 });
  assert.equal(readSpec({ components: [path] }, DECLARATION).length, 1);
  const inventory = JSON.parse(read("docs/spec/component-inventory.json")).parts.find((part) => part.name === "debugPath");
  assert.equal(inventory.spec, "debugPath");
});

test("every workbench draws the path with the generated part and keeps no hand path", () => {
  const page = read("packages/workbench/debug-ui.js") + read("packages/workbench/components-debug.js");
  assert.match(page, /debugPathElement\(document, \{ text: file\.path \}\)/);
  assert.doesNotMatch(page, /dbg-row__path|dbg-card__path/);
  assert.doesNotMatch(read("packages/workbench/app.css"), /\.dbg-row__path\{|\.dbg-card__path\{/);
  const go = read("packages/workbench-mygo/src/components_debug.go") + read("packages/workbench-mygo/src/debug_screen.go");
  assert.doesNotMatch(go, /drawDebugPath/);
  assert.equal(go.match(/s\.debugPath\(c, /g)?.length, 3);
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  assert.doesNotMatch(rust, /\nfn path\(/);
  // The file row draws one path; the bars of a shown file and of a state file, DebugBar since F1987-7.16, draw theirs in screens.rs.
  const paths = (rust + read("packages/workbench-gpuikit/src/screens.rs")).match(/DebugPath::new\(/g)?.length;
  assert.equal(paths, 3);
});
