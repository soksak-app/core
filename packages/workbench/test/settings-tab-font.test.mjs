// The settings tab draws its text at the tab size, set-text, once: .settings-tab, the generated rule of settingsTab, declares one font-size, and the design's
// .set-root is 12.5 points (docs/design/settings-projects-plugins.html line 295).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");

test(".settings-tab declares the tab text size once, as set-text", () => {
  const rule = css.match(/^\.settings-tab\{([^}]*)\}/m);
  assert.ok(rule, "no .settings-tab rule");
  const sizes = [...rule[1].matchAll(/font-size:\s*([^;]+)/g)].map((match) => match[1].trim());
  assert.deepEqual(sizes, ["var(--set-text)"]);
});
