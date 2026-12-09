// A part follows the frame factor only when its look is of the frame (docs/spec/host-parity.md#structure-fields), by the shared cases
// of docs/spec/cases/part-frame.json. The page draws a step of the scale as its length in the scale of the text size and the radius,
// and a part of the frame zooms by --frame-text, which the drawing writes on the root with the attribute data-frame-text whenever the
// factor is not 1, so a part of the frame draws the step times the factor and a part without it draws the step alone.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { scaleOf } from "../scale.js";

const dom = new JSDOM("<!doctype html><html><body></body></html>");
globalThis.document = dom.window.document;
const { applyFrameText, drawnFrameText } = await import("../frame-text.js");
const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/part-frame.json", import.meta.url), "utf8"));
const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

// contract: components.part-frame.only-a-frame-part-takes-the-frame-factor
test("a part of the frame draws each step at the frame factor and a part without it at no frame factor, by the shared cases", () => {
  assert.ok(cases.length > 0, "part-frame.json has no case");
  for (const { size, radius, frame, step, framed, unframed } of cases) {
    const at = `size ${size}, radius ${radius}, frame ${frame}, ${step}`;
    applyFrameText(frame);
    assert.equal(drawnFrameText(), frame, at);
    assert.equal(document.documentElement.style.getPropertyValue("--frame-text"), String(frame), at);
    assert.equal(document.documentElement.hasAttribute("data-frame-text"), frame !== 1, at);
    const length = scaleOf({ size, radius })[step];
    assert.notEqual(length, undefined, `${at}: the scale has no step`);
    assert.ok(Math.abs(length - unframed) < 1e-3, `${at}: a part without the frame draws ${length}, want ${unframed}`);
    assert.ok(Math.abs(length * drawnFrameText() - framed) < 1e-3, `${at}: a part of the frame draws ${length * drawnFrameText()}, want ${framed}`);
  }
  // The factor reaches a part of the frame only through the zoom of its rule under the attribute, never through a part without it.
  assert.ok(/:root\[data-frame-text\][^{]*\{zoom:var\(--frame-text\)\}/.test(css), "app.css zooms no part of the frame");
  assert.ok(!/(^|\})\s*:root\s*\{[^}]*zoom:/.test(css), "app.css zooms the whole root, so every part takes the factor");
});
