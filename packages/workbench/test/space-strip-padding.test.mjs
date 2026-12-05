// The space strip pads its ends by 8px, as the design .ptabs padding does (docs/design/settings-projects-plugins.html, .ptabs{padding:4px 8px}).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the space strip pads its ends by the declared design padding of 8px", () => {
  const rule = css.match(/\.tabs--space\{([^}]*)\}/)[1];
  assert.ok(rule.includes("var(--space-tabs-pad-x)"), `the space strip padding is not the declared metric: ${rule}`);
  assert.equal(declared["space-tabs-pad-x"], "8px");
});
