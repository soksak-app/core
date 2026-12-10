// A chrome hover that fills a background fills bg4 (docs/spec/host-parity.md#components-from-one-spec, F1987-6.36): the hover of each
// navigation item of the settings, in every stylesheet of the workbench, fills bg4 (F1987-7.21).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const SHEETS = ["../app.css", "../settings.css"].map((path) => ({ path, css: readFileSync(new URL(path, import.meta.url), "utf8") }));

/** The declaration blocks of the sheets whose selector names the hover of a navigation item of the settings. */
function navHovers() {
  return SHEETS.flatMap(({ path, css }) => [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)]
    .map(([, selector, body]) => ({ path, selector: selector.replace(/\/\*[\s\S]*?\*\//g, "").trim(), body }))
    // The navigation item is settingsMenuItem, button.set-menu-item, since F1987-7.38.
    .filter(({ selector }) => /\.set-(?:nav|button--nav|menu-item)\b[^,]*:hover/.test(selector)));
}

test("each hover of a settings navigation item that fills a background fills bg4", () => {
  const hovers = navHovers();
  assert.ok(hovers.length > 0, "the stylesheets draw a hover of the navigation items");
  for (const { path, selector, body } of hovers) {
    const background = /background(?:-color)?\s*:\s*([^;]+)/.exec(body)?.[1].trim();
    if (background === undefined) continue;
    assert.equal(background, "var(--bg4)", `${path} ${selector} fills ${background}`);
  }
});
