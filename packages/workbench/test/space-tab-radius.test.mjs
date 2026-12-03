// The space tab is rounded on all four corners with the design radius of 5px (docs/design/settings-projects-plugins.html, .ptab{border-radius:5px}).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the space tab takes the declared bar tab radius on all four corners", () => {
  const rule = css.match(/\.tabs--space \.bar-tab\{([^}]*)\}/)[1];
  assert.ok(!rule.includes("border-radius"), `the space tab overrides the radius of the bar tab: ${rule}`);
  assert.equal(declared["bar-tab-radius"], "5px");
});
