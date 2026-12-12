// The lines of the work placeholder and of the empty state of an empty card (F1987-70.11, docs/spec/example-model.md#empty-card): a text
// part takes the size setting as its text size and as a margin side, the one line under a paragraph at the body size, keeps its own size in
// its holder by fixed, and centers its lines across its width by textAlign center without a box. This test runs only the page, mygo and
// gpuikit writers of scripts/generate-components.mjs on sample components; it starts no process.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const pageCss = write("page", "css");
const mygo = write("mygo", "go");
const gpuikit = write("gpuikit", "rust");
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A paragraph of no element name of the family status whose look is look. */
const line = (look) => ({
  name: "sampleLine",
  family: "status",
  summary: "a sample line",
  element: null,
  role: "paragraph",
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-line" } },
});

const BODY = { size: "size", line: "line-height", margin: ["u-0", "u-0", "size", "u-0"], color: "muted" };

test("a text part takes the size setting as its size and a margin side, and fixed and textAlign center without a box", () => {
  assert.doesNotThrow(() => one(line(BODY)));
  assert.doesNotThrow(() => one(line({ ...BODY, fixed: true, textAlign: "center" })));
  assert.throws(() => one(line({ ...BODY, fixed: false })), /fixed is not true/);
  assert.throws(() => one(line({ ...BODY, textAlign: "end" })), /textAlign end is not center/);
  assert.throws(() => one(line({ ...BODY, align: "center" })), /the look align needs a box/);
});

test("the page writes the size setting, the margin of one line, flex none and text-align center of a paragraph", () => {
  const css = pageCss(one(line({ ...BODY, fixed: true, textAlign: "center" })));
  assert.match(css, /^\.sample-line\{[^}]*font-size:var\(--size\)[;}]/);
  assert.match(css, /^\.sample-line\{[^}]*margin:0 0 var\(--size\) 0[;}]/);
  assert.match(css, /^\.sample-line\{[^}]*flex:0 0 auto[;}]/);
  assert.match(css, /^\.sample-line\{[^}]*text-align:center[;}]/);
  assert.doesNotMatch(css, /margin:0[;}]/);
});

test("mygo draws the size setting as the body text size, Shrink(0) and TextAlign(ui.Center)", () => {
  const go = mygo(one(line({ ...BODY, fixed: true, textAlign: "center" })));
  assert.match(go, /\tui\.Text\(c, text\)[^\n]*\.Margin\(0, 0, s\.textBody\(\), 0\)[^\n]*\.Shrink\(0\)\.TextAlign\(ui\.Center\)[^\n]*\.FontSize\(s\.textBody\(\)\)[^\n]*\.TextColor\(s\.palette\.Muted\)/);
  assert.doesNotMatch(mygo(one(line(BODY))), /TextAlign|Shrink\(0\)/);
});

test("gpuikit draws the size setting as the size of the look, flex_none and text_center", () => {
  const rust = gpuikit(one(line({ ...BODY, fixed: true, textAlign: "center" })));
  assert.match(rust, /\n {12}\.text_size\(px\(self\.look\.size\)\)\n/);
  assert.match(rust, /\n {12}\.mb\(px\(self\.look\.size\)\)\n/);
  assert.match(rust, /\n {12}\.text_center\(\)\n/);
  assert.match(rust, /\n {12}\.flex_none\(\)\n/);
  assert.doesNotMatch(rust, /items_center/);
  assert.doesNotMatch(gpuikit(one(line(BODY))), /text_center|flex_none/);
});
