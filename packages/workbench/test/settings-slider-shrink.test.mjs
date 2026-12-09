// A Slider shrinks with the control column of its row. WebKit gives a range input an intrinsic width of 129 px, and the automatic minimum
// width of a flex item is its content width, so a slider without a minimum width of 0 keeps 129 + gap + value box and a row that also
// holds the badge of a project value ends left of the control column; the native tab narrows the track to the room of the row
// (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

test("a slider has a minimum width of 0, so its track narrows to the room of the control column", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  const rule = css.match(/\n\.set-slider\{([^}]*)\}/)?.[1];
  assert.ok(rule !== undefined, "settings.css declares the generated .set-slider");
  assert.match(rule, /min-width:\s*0(;|$)/, "the slider takes the minimum width 0");
});
