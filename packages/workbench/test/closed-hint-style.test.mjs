// The hint of a closed settings tab is the design's .closed-hint (docs/design/settings-projects-plugins.html): its padding closed-hint-pad-y, closed-hint-pad-end
// and closed-hint-pad-start, the border line2, the radius closed-hint-radius, the surface bg2, its text at set-text-sm in fg2 and its shadow,
// space-4 from the right and from the bottom of the work screen (docs/spec/settings.md#opening-and-closing).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const rule = app.match(/(?:^|\})\.closed-hint\{([^}]*)\}/m)?.[1];

test("the closed hint draws the box of the design's .closed-hint", () => {
  assert.ok(rule, "app.css has no rule of .closed-hint");
  for (const part of [
    "right:var(--space-4)",
    "bottom:var(--space-4)",
    "gap:var(--space-2)",
    "padding:var(--closed-hint-pad-y) var(--closed-hint-pad-end) var(--closed-hint-pad-y) var(--closed-hint-pad-start)",
    "border:var(--bw) solid var(--line2)",
    "border-radius:var(--closed-hint-radius)",
    "background:var(--bg2)",
    "font-size:var(--set-text-sm)",
    "color:var(--fg2)",
    "box-shadow:0 var(--closed-hint-shadow-y) var(--closed-hint-shadow-blur) rgb(0 0 0 / var(--closed-hint-shadow-alpha))",
  ]) {
    assert.ok(rule.includes(part), `.closed-hint has no ${part}: ${rule}`);
  }
});
