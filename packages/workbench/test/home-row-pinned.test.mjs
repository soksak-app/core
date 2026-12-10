// A pinned row of the project home shows its removal button with its pin, as the design launcher does (docs/design/settings-projects-plugins.html, .ln-ra.pinned):
// the row of both buttons, homeRowActions (F1987-6.72), shows while its row is pinned, at the chrome opacity opaque of the spec.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// The comments of the generated blocks are taken out, so a selector is the text of its rule alone.
const css = readFileSync(new URL("../home.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

test("a pinned row shows its removal button", () => {
  const shown = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)]
    .filter(([, selector, body]) => selector.split(",").map((part) => part.trim()).includes('.home-row__actions[data-pinned="true"]') && body.includes("opacity:var(--opaque)"));
  assert.ok(shown.length === 1, "home.css shows the buttons of a pinned row, the removal with the pin");
  assert.equal(/\.home-row__remove\{[^}]*opacity/.test(css), false, "no rule hides the removal button alone");
});
