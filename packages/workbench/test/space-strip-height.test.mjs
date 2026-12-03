// The space strip is the design height of .ptabs (docs/design/settings-projects-plugins.html): the 22px tab, 4px of padding above and below it and the 1px line under it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the space strip pads its top and bottom by the declared 4px", () => {
  assert.equal(declared["space-tabs-pad-y"], "4px", "space-tabs-pad-y is not 4px");
  const rule = css.match(/\.tabs--space\{([^}]*)\}/)[1];
  assert.ok(rule.includes("padding:var(--space-tabs-pad-y) var(--space-tabs-pad-x)"), `the space strip padding is not the declared metrics: ${rule}`);
});

test("the space strip is the 22px tab plus 2 x 4px of padding and the line under it", () => {
  assert.equal(declared["space-tab-h"], "22px");
  const rule = css.match(/\.tabs--space\{([^}]*)\}/)[1];
  assert.ok(rule.includes("border-bottom:var(--bw) solid"), `the strip has no line under it: ${rule}`);
});
