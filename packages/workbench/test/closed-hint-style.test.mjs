// The hint of a closed settings tab is the design's .closed-hint (docs/design/settings-projects-plugins.html): its padding the steps u-4, u-6
// and u-8, the border line2, the radius r-1, the surface bg2, its text at set-text-sm in fg2 and its shadow u-4 and u-12,
// u-8 from the right and from the bottom of the work screen (docs/spec/settings.md#opening-and-closing).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const rule = app.match(/(?:^|\})\.closed-hint\{([^}]*)\}/m)?.[1];

test("the closed hint draws the box of the design's .closed-hint", () => {
  assert.ok(rule, "app.css has no rule of .closed-hint");
  for (const part of [
    "right:var(--u-8)",
    "bottom:var(--u-8)",
    "gap:var(--u-4)",
    "padding:var(--u-4) var(--u-6) var(--u-4) var(--u-8)",
    "border:var(--bw) solid var(--line2)",
    "border-radius:var(--r-1)",
    "background:var(--bg2)",
    "font-size:var(--set-text-sm)",
    "color:var(--fg2)",
    "box-shadow:0 var(--u-4) var(--u-12) rgb(0 0 0 / var(--closed-hint-shadow-alpha))",
  ]) {
    assert.ok(rule.includes(part), `.closed-hint has no ${part}: ${rule}`);
  }
});
