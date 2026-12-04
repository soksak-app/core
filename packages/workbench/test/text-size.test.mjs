import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { TEXT_STEPS, effectiveTextScope, nextTextSize, onTextScope, pressesFrame, setTextScope, textScope } from "../text-size.js";
import { pageMarkup } from "./support/page-markup.mjs";

test("text size moves through the declared steps and stops at the ends", () => {
  assert.deepEqual(TEXT_STEPS, [0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3]);
  assert.equal(nextTextSize(1, 1), 1.1);
  assert.equal(nextTextSize(1, -1), 0.9);
  assert.equal(nextTextSize(2.5, 0), 1);
  assert.equal(nextTextSize(3, 1), 3);
  assert.equal(nextTextSize(0.5, -1), 0.5);
});

test("a text size outside the steps or an unknown direction is an error", () => {
  assert.throws(() => nextTextSize(1.3, 1), /not a step/);
  assert.throws(() => nextTextSize(1, 2), /direction/);
});

test("the text scope is a card or the frame and reports each change", () => {
  const seen = [];
  const stop = onTextScope((scope) => seen.push(scope));
  assert.equal(textScope(), null, "the window starts with the focused card as the scope");
  setTextScope({ kind: "card", card: "c1" });
  setTextScope({ kind: "frame" });
  assert.deepEqual(textScope(), { kind: "frame" });
  assert.deepEqual(seen, [{ kind: "card", card: "c1" }, { kind: "frame" }]);
  assert.throws(() => setTextScope({ kind: "card" }), /card/);
  assert.throws(() => setTextScope({ kind: "window" }), /scope/);
  stop();
});

test("without a pressed place the scope is the focused card, and the frame when no card is focused", () => {
  assert.deepEqual(effectiveTextScope(null, "c1"), { kind: "card", card: "c1" });
  assert.deepEqual(effectiveTextScope(null, null), { kind: "frame" }, "a window without a card, such as the project home, has no card to enlarge");
  assert.deepEqual(effectiveTextScope(null, undefined), { kind: "frame" });
  assert.deepEqual(effectiveTextScope({ kind: "frame" }, "c1"), { kind: "frame" });
});

// The stage around the plane is the frame, as the bars are, and a press inside the plane is not (docs/spec/text-size.md#scope).
test("a press on the stage around the plane or on a bar presses the frame, and a press inside the plane does not", () => {
  const { document } = new JSDOM(pageMarkup()).window;
  const stage = document.querySelector(".stage");
  assert.equal(pressesFrame(document.querySelector(".chrome-bar")), true, "a press on the frame bar does not press the frame");
  assert.equal(pressesFrame(stage), true, "a press on the stage around the plane does not press the frame");
  assert.equal(pressesFrame(document.getElementById("plane")), false, "a press inside the plane presses the frame");
});
