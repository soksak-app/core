// An inactive bar tab has no background and draws its name in fg3 (docs/design/settings-projects-plugins.html, .ptab).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");

test("an inactive bar tab has no fill and draws its name in fg3", () => {
  const rule = css.match(/\n\.bar-tab\{([^}]*)\}/)[1];
  assert.ok(rule.includes("color:var(--fg3)"), `the inactive bar tab does not draw in fg3: ${rule}`);
  assert.ok(!rule.includes("background:var(--chip)"), `the inactive bar tab keeps the chip fill: ${rule}`);
});
