// The space tab row takes the bg1 token as its background and the line token as its bottom rule, as the design .ptabs does
// (docs/design/settings-projects-plugins.html).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the space tab row takes the bg1 background and the line rule of the design", () => {
  const rule = /\.tabs--space\{([^}]*)\}/.exec(css)?.[1];
  assert.ok(rule, "app.css has no .tabs--space rule");
  assert.match(rule, /background:var\(--bg1\)/, "the space tab row has no bg1 background");
  assert.match(rule, /border-bottom:var\(--bw\) solid var\(--line\)/, "the space tab row has no bottom rule in the line colour");
});
