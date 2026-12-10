// The tracking of a text (F1987-8.48, docs/spec/host-parity.md#components-from-one-spec): a text spaces its characters by a chrome
// metric in em of its size, as the question of a picker is spaced by section-tracking, in the page, mygo and gpuikit alike. gpuikit
// draws it with Styled::letter_spacing of the gpui-pre fork of F2115. The test reads the spec and runs the writers only; it spawns
// nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A text of the caption scale spaced by tracking. */
const text = (look = {}) => ({
  name: "sampleTracked",
  family: "menu",
  summary: "a sample spaced text",
  element: null,
  role: null,
  params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: { scale: "text-caption-at-base", color: "muted", tracking: "section-tracking", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-tracked" } },
});

test("the reader takes a tracking of a chrome metric in em on a text of a size, and refuses another", () => {
  assert.equal(read(text()).look.tracking, "section-tracking");
  assert.throws(() => read(text({ tracking: "dbg-row-h" })), /tracking dbg-row-h is no chrome metric in em/);
  assert.throws(() => read(text({ tracking: "nowhere" })), /tracking nowhere is no chrome metric in em/);
});

test("every host spaces the text: letter-spacing on the page, LetterSpacing in mygo, letter_spacing in gpuikit", () => {
  assert.ok(writerOf("page", 1)(read(text())).includes("letter-spacing:var(--section-tracking)"));
  assert.ok(writerOf("mygo")(read(text())).includes('.LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber("section-tracking", "em")))'));
  // gpuikit writes the call in the form of rustfmt, broken over lines where it passes the 100 columns of a line.
  assert.match(writerOf("gpuikit")(read(text())), /\.letter_spacing\(\s*self\.look\.text\("text-caption-at-base"\)\s*\*\s*declarations\(\)\.unit\("section-tracking", "em"\),?\s*\)/);
});
