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

// The pane takes the room between the head and the foot of the tab, and scrolls its content. The head and the foot keep their sizes, so
// a page taller than the room does not shrink them, as the native tab keeps them (docs/spec/settings.md#pages).
test("the head and the foot of the settings tab do not shrink when the pane holds more than the room", () => {
  const settings = readFileSync(new URL("../settings.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  for (const selector of [".set-head", ".set-foot"]) {
    const rule = [...settings.matchAll(/([^{}]*)\{([^{}]*)\}/g)].find(([, list]) => list.split(",").map((s) => s.trim()).includes(selector));
    assert.ok(rule, `settings.css has no rule ${selector}`);
    // A generated rule writes the shorthand flex:0 0 auto, whose second value is the shrink.
    assert.match(rule[2], /(flex-shrink:\s*0|flex:\s*0 0 auto)\s*(;|$)/, `${selector} shrinks with the pane`);
  }
});
