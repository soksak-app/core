// The space tab pads its sides by 10px, as the design .ptab padding does (docs/design/settings-projects-plugins.html, .ptab{padding:0 10px}).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the space tab pads its sides by the declared design padding of 10px", () => {
  const rule = css.match(/\.tabs--space \.bar-tab\{([^}]*)\}/)[1];
  assert.ok(rule.includes("padding:0 var(--space-tab-pad)"), `the space tab padding is not the declared metric: ${rule}`);
  assert.equal(declared["space-tab-pad"], "10px");
});

// The rename field of a space tab is bar-tab-root-h high, more than a space tab, so a row as high as its content grew while a name was
// edited and moved the plane below it. The row keeps the height of its padding, a tab and its rule, as the native workbench does.
test("the space row keeps the height of its padding, a tab and its rule while a tab is renamed", () => {
  // The row is spaceRow of docs/spec/components/card.json, whose generated block holds the height in the root property space-row-height
  // (F1987-32.04).
  const rule = css.match(/\n\.tabs--space\{([^}]*)\}/)[1];
  assert.ok(rule.includes("height:var(--space-row-height)"), `the space row does not keep a fixed height: ${rule}`);
  assert.match(css, /:root\{--space-row-height:calc\(var\(--space-tab-h\) \+ var\(--space-tabs-pad-y\) \+ var\(--space-tabs-pad-y\) \+ var\(--bw\)\)\}/,
    "the height of the space row is not its padding, a tab and its rule");
});
