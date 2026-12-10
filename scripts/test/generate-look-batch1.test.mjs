// The alignment and the block padding of a part (F1987-45.31): the look fields alignItems, justifyContent and paddingBlock are rows of the
// one table of the look properties, so the page, mygo and gpuikit writers of scripts/generate-components.mjs draw each of them on a text and
// on a row. The test runs only those writers on sample components; it starts no process.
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

/** A text of no element name of the family room whose look is look. */
const text = (look) => ({
  name: "sampleLine",
  family: "room",
  summary: "a sample line",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-line" } },
});

/** A row of no element name of the family room whose look is look. */
const row = (look) => ({
  name: "sampleRow",
  family: "room",
  summary: "a sample row",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look,
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-row" } },
});

const SMALL = { scale: "text-small-at-base", color: "muted" };

test("alignItems is drawn by the page, mygo and gpuikit on a text and on a row", () => {
  const cases = { start: ["flex-start", "ui.Start", "items_start"], center: ["center", "ui.Center", "items_center"], end: ["flex-end", "ui.End", "items_end"],
    stretch: ["stretch", "ui.Stretch", "items_stretch"] };
  for (const [value, [css, go, rust]] of Object.entries(cases)) {
    for (const part of [one(text({ ...SMALL, alignItems: value })), one(row({ gap: "u-1", alignItems: value }))]) {
      assert.match(pageCss(part), new RegExp(`^\\.sample-(line|row)\\{[^}]*align-items:${css}[;}]`));
      assert.match(mygo(part), new RegExp(`\\.AlignItems\\(${go.replace(".", "\\.")}\\)`));
      assert.match(gpuikit(part), new RegExp(`\\n {12}\\.${rust}\\(\\)\\n`));
    }
  }
  assert.throws(() => one(text({ ...SMALL, alignItems: "middle" })), /the look alignItems middle is not start, center, end or stretch/);
});

test("justifyContent is drawn by the page, mygo and gpuikit on a text and on a row", () => {
  const cases = { start: ["flex-start", "ui.Start", "justify_start"], center: ["center", "ui.Center", "justify_center"], end: ["flex-end", "ui.End", "justify_end"] };
  for (const [value, [css, go, rust]] of Object.entries(cases)) {
    for (const part of [one(text({ ...SMALL, justifyContent: value })), one(row({ gap: "u-1", justifyContent: value }))]) {
      assert.match(pageCss(part), new RegExp(`^\\.sample-(line|row)\\{[^}]*justify-content:${css}[;}]`));
      assert.match(mygo(part), new RegExp(`\\.Justify\\(${go.replace(".", "\\.")}\\)`));
      assert.match(gpuikit(part), new RegExp(`\\n {12}\\.${rust}\\(\\)\\n`));
    }
  }
  assert.throws(() => one(row({ gap: "u-1", justifyContent: "between" })), /the look justifyContent between is not start, center or end/);
  assert.throws(() => one(row({ gap: "u-1", justify: "between", justifyContent: "end" })), /has both justify and justifyContent/);
});

test("paddingBlock is drawn by the page, mygo and gpuikit on a text and on a row", () => {
  for (const part of [one(text({ ...SMALL, paddingBlock: ["u-2"] })), one(row({ gap: "u-1", paddingBlock: ["u-2"] }))]) {
    assert.match(pageCss(part), /^\.sample-(line|row)\{[^}]*padding-block:var\(--u-2\)[;}]/);
    assert.match(mygo(part), /\.PaddingY\(/);
    assert.match(gpuikit(part), /\n {12}\.pt\([^\n]*\)\n {12}\.pb\(/);
  }
  const split = one(row({ gap: "u-1", paddingBlock: ["u-2", "u-4"] }));
  assert.match(pageCss(split), /padding-block:var\(--u-2\) var\(--u-4\)/);
  assert.match(mygo(split), /\.Padding\([^\n]*, 0, [^\n]*, 0\)/);
  assert.throws(() => one(row({ gap: "u-1", padding: ["u-1"], paddingBlock: ["u-2"] })), /has both padding and paddingBlock/);
  assert.throws(() => one(row({ gap: "u-1", paddingBlock: ["u-2", "u-3", "u-4"] })), /paddingBlock holds one or two sides/);
});
