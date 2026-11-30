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
