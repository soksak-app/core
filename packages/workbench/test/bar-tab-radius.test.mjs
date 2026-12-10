// A project tab of the bar has the corner radius 5px of the design (docs/design/settings-projects-plugins.html, .ptab), declared as bar-tab-radius.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("a project tab rounds its corners by the declared radius of 5px", () => {
  assert.equal(declared["bar-tab-radius"], "5px", "the bar tab radius is not 5px");
  const rule = css.match(/\n\.bar-tab\{([^}]*)\}/)[1];
  assert.ok(rule.includes("border-radius:var(--bar-tab-radius)"), `the bar tab does not read its radius: ${rule}`);
});
