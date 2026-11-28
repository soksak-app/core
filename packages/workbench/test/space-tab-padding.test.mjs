// The space tab pads its sides by 10px, as the design .ptab padding does (settings-36 11.html, .ptab{padding:0 10px}).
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
