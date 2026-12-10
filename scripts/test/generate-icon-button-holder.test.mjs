// A holder rule of a button of an icon (F1987-53.01, docs/spec/host-parity.md#components-from-one-spec): a row that holds the button pushes it
// to the end of its line, as .set-card__head .act{margin-left:auto} pushed the close button of the debug card. The entry reuses the key
// push of a holder of a row: the page writes margin-left:auto under the holder, mygo and gpuikit take the held flag in<holder>, which the
// holder sets while it holds the button. The close button of the debug card is debugClose of docs/spec/components/debug.json on every host,
// and the hand rules .act, .act:hover, .act svg and .set-card__head .act are gone from app.css.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

const holder = () => ({
  name: "sampleRow", family: "debug", summary: "a sample row", element: null, role: null,
  params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" }, look: { gap: "u-1" },
  states: [], behaviors: [], targets: { page: { class: "sample-row" } },
});
const button = (holders) => ({
  name: "sampleIcon", family: "debug", summary: "a sample icon button", element: "name", role: "button",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "icon", kind: "icon" }],
  parts: { kind: "button", text: "label", icon: "icon" },
  look: { icon: { size: "act-icon", stroke: "act", width: "act-w", height: "act-h" }, radius: "r-2", color: "muted" },
  states: [{ state: "hover", look: { color: "fg", background: "inset" } }], holders, behaviors: ["press"], targets: { page: { class: "sample-icon" } },
});
const PUSH = [{ holder: "sampleRow", look: { push: "end" } }];
const spec = (holders) => readSpec({ components: [holder(), button(holders)] }, DECLARATION)[1];

test("the reader takes push end of a holder on a button of an icon and refuses the rest", () => {
  assert.doesNotThrow(() => spec(PUSH));
  assert.throws(() => spec([{ holder: "sampleRow", look: { push: "start" } }]), /the holder sampleRow push start is not end/);
  assert.throws(() => spec([{ holder: "sampleRow", look: { color: "fg" } }]), /the holder sampleRow draws over a button of an icon only push/);
});

test("the page pushes the button under its holder", () => {
  const css = write("page", "css")(spec(PUSH)).split("\n");
  assert.ok(css.includes(".sample-row button.sample-icon{margin-left:auto}"), css.join("\n"));
});

test("mygo and gpuikit take the flag of the holder and push the button while it is set", () => {
  const go = write("mygo", "go")(spec(PUSH));
  assert.ok(/insamplerow bool\) ui\.Element \{/.test(go), go);
  assert.ok(/if insamplerow \{\n\t\tbutton\.Margin\(0, 0, 0, ui\.Auto\)\n\t\}/.test(go), go);
  const rust = write("gpuikit", "rust")(spec(PUSH));
  assert.ok(rust.includes("insamplerow: bool"), rust);
  assert.ok(rust.includes(".when(self.insamplerow, |button| button.ml_auto())"), rust);
});

test("the close button of the debug card is debugClose of the spec on every host, and app.css draws no .act by hand", () => {
  const debug = JSON.parse(read("docs/spec/components/debug.json")).components.find((each) => each.name === "debugClose");
  assert.ok(debug, "debug.json declares debugClose");
  assert.equal(debug.targets.page.class, "act");
  assert.deepEqual(debug.holders, [{ holder: "debugHead", look: { push: "end" } }]);
  const css = read("packages/workbench/app.css").replace(/\/\*[\s\S]*?\*\//g, "");
  assert.doesNotMatch(css, /(^|[}\s,])\.act(\s*\{|:hover|\s+svg)/m, "the hand rules of .act are gone");
  assert.doesNotMatch(css, /\.set-card__head \.act\{/, "the hand rule .set-card__head .act is gone");
  assert.match(read("packages/workbench/components-debug.js"), /debugCloseElement\(document, \{ name: "core\.debug\.close", label: "닫는다", icon: "close" \}\)/);
  assert.match(read("packages/workbench-mygo/src/debug_screen.go"), /s\.debugClose\(c, "core\.debug\.close", "core\.debug\.close", "닫는다", "close", nil, true\)/);
  assert.match(read("packages/workbench-gpuikit/src/screens.rs"), /DebugClose::new\(/);
});
