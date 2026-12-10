// The space tab is rounded on all four corners with the design radius of 5px (docs/design/settings-projects-plugins.html, .ptab{border-radius:5px}).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the space tab takes the declared bar tab radius on all four corners", () => {
  // The space tab is spaceTab of docs/spec/components/card.json, whose look names the radius bar-tab-radius (F1987-32.23).
  const rule = css.match(/\.tabs--space \.bar-tab\{([^}]*)\}/)[1];
  assert.match(rule, /(^|;)border-radius:var\(--bar-tab-radius\)(;|$)/, `the space tab does not take the radius of the bar tab: ${rule}`);
  assert.equal(declared["bar-tab-radius"], "5px");
});
