// The caption of the debug view is its own component, .dbg-card__caption of app.css: set-caption-gap below it, text-small in the muted
// color. The settings tab defines .set-caption in settings.css, which the page links after app.css, so a debug caption of that class took
// the look of the settings caption and stood without its gap (docs/spec/debug.md#files).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const source = readFileSync(new URL("../components-debug.js", import.meta.url), "utf8");

const rule = (css, selector) => css.match(new RegExp(`(?:^|\\}|\\*/)\\s*${selector.replace(/[.]/g, "\\.")}\\s*\\{([^}]*)\\}`, "m"))?.[1];

test("the caption of the debug view is .dbg-card__caption with the gap and the size of app.css", () => {
  assert.match(source, /<p class="dbg-card__caption">/, "the debug card draws its caption as .dbg-card__caption");
  const own = rule(app, ".dbg-card__caption");
  assert.ok(own, "app.css has a rule of .dbg-card__caption");
  assert.match(own, /margin:0 0 var\(--set-caption-gap\)/);
  assert.match(own, /font-size:var\(--text-small\)/);
  assert.match(own, /color:var\(--muted\)/);
  assert.equal(rule(app, ".set-caption"), undefined, "app.css keeps no .set-caption rule that settings.css replaces");
});

// The actions of the debug view are .dbg-card__actions of app.css, set-actions-gap apart: settings.css sets the gap of .set-actions,
// the actions of the agent page, to space-1, and a debug row of that class took it.
test("the actions of the debug view are .dbg-card__actions set-actions-gap apart", () => {
  assert.match(source, /<div class="dbg-card__actions"><\/div>/, "the debug card draws its actions as .dbg-card__actions");
  const own = rule(app, ".dbg-card__actions");
  assert.ok(own, "app.css has a rule of .dbg-card__actions");
  assert.match(own, /gap:var\(--set-actions-gap\)/);
  assert.match(own, /margin:0 0 var\(--set-actions-margin\)/);
});

// A Text filter of the timeline starts dbg-filter-w wide, twenty figures, and grows into what its line leaves, as an input of the page
// without a width of its own did before the filters took the Text of the settings (docs/spec/debug.md#timeline).
test("a Text filter of the timeline starts dbg-filter-w wide and grows into its line", async () => {
  const { CHROME } = await import("../chrome-metrics.js");
  assert.equal(CHROME["dbg-filter-w"], "20ch");
  const own = rule(app, ".dbg-card__filters>.set-input");
  assert.ok(own, "app.css has a rule of a Text filter");
  assert.match(own, /flex:1 1 var\(--dbg-filter-w\)/);
});
