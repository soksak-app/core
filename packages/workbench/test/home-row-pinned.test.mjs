// A pinned row of the project home shows its removal button with its pin, as the design launcher does (docs/design/settings-projects-plugins.html, .ln-ra.pinned).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");

test("a pinned row shows its removal button", () => {
  const shown = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)]
    .filter(([, selector, body]) => selector.includes(".home-row[data-pinned=true] .home-row__remove") && body.includes("opacity:var(--opaque)"));
  assert.ok(shown.length === 1, "home.css shows the removal button of a pinned row with the opaque opacity");
});
