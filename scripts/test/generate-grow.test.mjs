// The growth of a text of the components spec (F1987-7.08, docs/spec/host-parity.md#components-from-one-spec): a text of the look grow 1
// takes the rest of its row, starting from no width as CSS flex 1, and gives it back first; the page writes flex:1, mygo Grow(1) and
// gpuikit flex_1(). The path of a file row and the title of the debug card are the first texts that grow.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A text of the family debug: one line cut with an ellipsis that takes the rest of its row. */
const sampleText = (look = {}) => ({
  name: "samplePath",
  family: "debug",
  summary: "a sample path",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { size: "size-control", wrap: "ellipsis", color: "fg", grow: 1, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-path" } },
});

test("the reader takes grow 1 on a text and refuses another growth and a text of one line that does not shrink", () => {
  const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(readOne(sampleText()).length, 1);
  assert.throws(() => readOne(sampleText({ grow: 2 })), /the look grow 2 is not 1/);
  assert.throws(() => readOne(sampleText({ grow: 1, wrap: "none" })), /a text that grows is no line that does not shrink/);
});

test("a text that grows is flex 1 on the page, Grow(1) in mygo and flex_1() in gpuikit", () => {
  const [component] = readSpec({ components: [sampleText()] }, DECLARATION);
  const rules = writerOf("page", 1)(component);
  assert.match(rules, /\.sample-path\{[^}]*flex:1[;}]/, rules);
  const go = writerOf("mygo")(component);
  assert.match(go, /ui\.Text\(c, text\)\.Grow\(1\)\./, go);
  const rust = writerOf("gpuikit")(component);
  assert.match(rust, /\.flex_1\(\)/, rust);
  const [still] = readSpec({ components: [sampleText({ grow: undefined })] }, DECLARATION);
  assert.doesNotMatch(writerOf("page", 1)(still), /flex:1/);
  assert.doesNotMatch(writerOf("mygo")(still), /Grow\(1\)/);
  assert.doesNotMatch(writerOf("gpuikit")(still), /flex_1\(\)/);
});
