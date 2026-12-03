// The gap between the items of the title bar is the design .tb gap of 10px (docs/design/settings-projects-plugins.html), declared as the chrome metric title-bar-gap.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("the title bar spaces its items by the declared title-bar-gap of the design, 10px", () => {
  const rule = /^\.chrome-bar\{[^}]*\}/m.exec(css);
  assert.notEqual(rule, null, "the chrome bar has a rule");
  assert.match(rule[0], /gap:var\(--title-bar-gap\)/, "the chrome bar gap reads the declared title-bar-gap");
  assert.equal(declaration.chrome["title-bar-gap"], "10px", "the declared title-bar-gap is the design .tb gap of 10px");
});
