// A tab of a card header draws its name in the mono font at 11.5 points at the base text size (docs/design/settings-projects-plugins.html, the card head text .card-h).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("a tab of a card header draws its name in the declared mono font at the declared size", () => {
  assert.equal(declared["card-tab-at-base"], "11.5", "the card tab size at the base text size is not 11.5");
  assert.equal(declared["card-tab-font"], "mono-system", "the card tab font is not the mono font id");
  const rule = css.match(/\n\.tab\{([^}]*)\}/)[1];
  assert.ok(rule.includes("font-family:var(--card-tab-font-stack)"), `the card tab does not read its font stack: ${rule}`);
  assert.ok(rule.includes("font-size:var(--card-tab-font-size)"), `the card tab does not read its font size: ${rule}`);
});
