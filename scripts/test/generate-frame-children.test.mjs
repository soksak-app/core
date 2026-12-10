// The children of a card frame shrink below their content in width (F1987-51.04): the grid of the card places its head, its slot and its
// status in tracks of minmax(0,1fr), and a child keeps the least width of its content unless it is min-width 0, as .card > *{min-width:0}
// of the page did by hand. The look childShrink of a frame writes that rule; mygo and gpuikit size each child of the card by the
// rectangle of the shell, so they write nothing for it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const CARD = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/card.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const frame = (childShrink) => {
  const raw = structuredClone(CARD.components.find((each) => each.name === "cardFrame"));
  if (childShrink === undefined) delete raw.look.childShrink;
  else raw.look.childShrink = childShrink;
  return raw;
};
const read = (raw) => readSpec({ components: [raw] }, DECLARATION)[0];

test("the reader takes childShrink true of a frame and refuses another value", () => {
  assert.doesNotThrow(() => read(frame(true)));
  assert.throws(() => read(frame("width")), /the look childShrink of a frame is true/);
});

test("the page shrinks every direct child of the frame, and the card frame of the spec asks for it", () => {
  assert.ok(write("page", "css")(read(frame(true))).split("\n").includes(".card > *{min-width:0}"));
  assert.ok(!write("page", "css")(read(frame(undefined))).includes(".card > *"));
  assert.equal(CARD.components.find((each) => each.name === "cardFrame").look.childShrink, true);
});

test("mygo and gpuikit write the same frame with or without childShrink", () => {
  for (const [target, comment] of [["mygo", "go"], ["gpuikit", "rust"]]) {
    assert.equal(write(target, comment)(read(frame(true))), write(target, comment)(read(frame(undefined))), target);
  }
});
