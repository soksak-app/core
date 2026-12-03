// The name of a group card in its header is drawn in fg2, as the card header text .card-h of the design is (docs/design/settings-projects-plugins.html).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the group name in its header is drawn in fg2", () => {
  const rule = css.match(/\n\.group__name\{([^}]*)\}/)[1];
  assert.ok(rule.includes("color:var(--fg2)"), `the group name does not draw in fg2: ${rule}`);
});
