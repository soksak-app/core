// A project tab of the bar draws its name in the mono font at 11.5 points at the base text size (docs/design/settings-projects-plugins.html, .ptab).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("a project tab draws its name in the declared mono font at the declared size", () => {
  assert.equal(declared["bar-tab-at-base"], "11.5", "the bar tab size at the base text size is not 11.5");
  assert.equal(declared["bar-tab-font"], "mono-system", "the bar tab font is not the mono font id");
  const rule = css.match(/\n\.bar-tab\{([^}]*)\}/)[1];
  assert.ok(rule.includes("font-family:var(--bar-tab-font-stack)"), `the bar tab does not read its font stack: ${rule}`);
  assert.ok(rule.includes("font-size:var(--bar-tab-font-size)"), `the bar tab does not read its font size: ${rule}`);
});
