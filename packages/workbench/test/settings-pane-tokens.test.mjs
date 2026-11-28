// The settings pane takes its padding from the design tokens set-pad-x and set-pane-pad-b only; no declaration or stylesheet keeps the
// earlier pane tokens of the card layout (docs/spec/settings.md#pages).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("no declaration or stylesheet keeps the earlier pane tokens of the card layout", () => {
  for (const name of ["set-pane-pad-top", "set-pane-pad-x", "set-pane-pad-bottom"]) assert.equal(name in chrome, false, name);
  assert.equal(css.includes(".set-card__pane"), false);
});
