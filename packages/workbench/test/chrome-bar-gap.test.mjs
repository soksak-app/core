// The gap between the items of the title bar is the step u-6 of the scale, 12px, the nearest step to the design .tb gap of 10px
// (docs/design/settings-projects-plugins.html, docs/spec/host-parity.md#the-scale).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("the title bar spaces its items by the step u-6 of the scale, the nearest step to the design gap", () => {
  const rule = /^\.chrome-bar\{[^}]*\}/m.exec(css);
  assert.notEqual(rule, null, "the chrome bar has a rule");
  assert.match(rule[0], /gap:var\(--u-6\)/, "the chrome bar gap reads the step u-6");
  assert.ok(declaration.scale.space.includes(6), "the scale has the space step u-6");
});
