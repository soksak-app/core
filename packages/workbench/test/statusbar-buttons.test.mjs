// The status bar buttons take the design's .sbar button look: no frame or fill, the token fg2, and the token fg with an underline on hover
// (docs/design/settings-projects-plugins.html, .sbar button and .sbar button:hover), which docs/spec/components/status.json declares for statusButton.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

function ruleOf(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(?:^|\\n)${escaped}\\{([^}]*)\\}`));
  return match ? match[1] : null;
}

test("a status bar button has no frame, no fill and the token fg2", () => {
  const rule = ruleOf("button.statusbar__item");
  assert.ok(rule !== null, "app.css declares no rule for the buttons of the status bar");
  assert.ok(rule.includes("border:0"), `the button keeps its frame: ${rule}`);
  assert.ok(rule.includes("background:none"), `the button keeps its fill: ${rule}`);
  assert.ok(rule.includes("color:var(--fg2)"), `the button is not the token fg2: ${rule}`);
});

test("a status bar button shows the token fg with an underline on hover", () => {
  const rule = ruleOf("button.statusbar__item:hover");
  assert.ok(rule !== null, "app.css declares no hover rule for the buttons of the status bar");
  assert.ok(rule.includes("color:var(--fg)"), `the hover colour is not the token fg: ${rule}`);
  assert.ok(rule.includes("text-decoration:underline"), `the hover has no underline: ${rule}`);
});
