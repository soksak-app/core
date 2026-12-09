// The label of a settings button has the design weight of .c-btn (font-weight 500). The weight is one declared metric, set-btn-weight,
// which the web .set-btn reads and mygo reads for the label of each button (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");

test("the set-btn weight is the design weight of .c-btn, declared once as a chrome metric", () => {
  assert.equal(chrome["set-btn-weight"], "500");
});

test(".set-btn__label reads the declared weight instead of a literal", () => {
  // The label is the part of the generated button controlsButton that holds the text.
  const start = css.indexOf(".set-btn__label{");
  assert.ok(start >= 0, ".set-btn__label has a rule");
  const body = css.slice(start, css.indexOf("}", start));
  assert.match(body, /font-weight:\s*var\(--set-btn-weight\)/);
});
