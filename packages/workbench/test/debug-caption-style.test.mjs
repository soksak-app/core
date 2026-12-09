// The caption of the debug view is the part debugCaption of docs/spec/components/debug.json, .dbg-card__caption of a generated block of
// app.css: u-6 below it, size-small on line-small in the muted color. The settings tab defines .set-caption in settings.css, which the
// page links after app.css, so a debug caption of that class took the look of the settings caption and stood without its gap
// (docs/spec/debug.md#files).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const source = readFileSync(new URL("../components-debug.js", import.meta.url), "utf8");

const rule = (css, selector) => css.match(new RegExp(`(?:^|\\}|\\*/)\\s*${selector.replace(/[.]/g, "\\.")}\\s*\\{([^}]*)\\}`, "m"))?.[1];

test("the caption of the debug view is the generated .dbg-card__caption with its gap and its size", () => {
  assert.match(source, /debugCaptionElement\(document, \{ text: /, "the debug card draws its caption with the generated factory");
  assert.match(app, /generated:begin debugCaption[^\n]*\n\.dbg-card__caption\{/, "the rule of .dbg-card__caption is generated");
  const own = rule(app, ".dbg-card__caption");
  assert.ok(own, "app.css has a rule of .dbg-card__caption");
  assert.match(own, /padding:0 0 var\(--u-6\) 0/);
  assert.match(own, /font-size:var\(--size-small\)/);
  assert.match(own, /color:var\(--muted\)/);
  assert.equal(rule(app, ".set-caption"), undefined, "app.css keeps no .set-caption rule that settings.css replaces");
});

// The actions of the debug view are .dbg-card__actions of app.css, set-actions-gap apart: settings.css sets the gap of .set-actions,
// the actions of the agent page, to u-2, and a debug row of that class took it.
test("the actions of the debug view are .dbg-card__actions set-actions-gap apart", () => {
  assert.match(source, /<div class="dbg-card__actions"><\/div>/, "the debug card draws its actions as .dbg-card__actions");
  const own = rule(app, ".dbg-card__actions");
  assert.ok(own, "app.css has a rule of .dbg-card__actions");
  assert.match(own, /gap:var\(--set-actions-gap\)/);
  assert.match(own, /margin:0 0 var\(--set-actions-margin\)/);
});
