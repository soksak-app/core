// The space strip spaces its tabs by the design gap of 4px (docs/design/settings-projects-plugins.html, .ptabs{gap:4px}).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the space strip spaces its tabs by the declared design gap of 4px", () => {
  const rule = css.match(/\.tabs--space\{([^}]*)\}/)[1];
  assert.ok(rule.includes("gap:var(--space-tabs-gap)"), `the space strip gap is not the declared metric: ${rule}`);
  assert.equal(declared["space-tabs-gap"], "4px");
});
