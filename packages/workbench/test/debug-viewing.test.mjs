// The shown file of the debug view in the status core.debug (docs/spec/debug.md#status): the length of the shown text is its number of
// characters, Unicode scalar values.
import assert from "node:assert/strict";
import test from "node:test";
import { viewingOf } from "../debug-viewing.js";

test("the length of a shown text counts its characters, and an image has the length 0 until it loads", () => {
  const text = viewingOf({ path: "logs/wide.log", size: 9, truncated: false, kind: "text", text: "\u{1F600} line" });
  assert.deepEqual(text, { path: "logs/wide.log", size: 9, truncated: false, kind: "text", length: 6, loaded: true });
  const image = viewingOf({ path: "logs/still.png", size: 70, truncated: false, kind: "image", text: "" });
  assert.deepEqual(image, { path: "logs/still.png", size: 70, truncated: false, kind: "image", length: 0, loaded: false });
});
