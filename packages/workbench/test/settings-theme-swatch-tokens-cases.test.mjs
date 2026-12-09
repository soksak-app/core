// The shared cases of the colors of a theme swatch (docs/spec/cases/settings-theme-swatch-tokens.json, docs/spec/settings.md#theme) run
// against the Theme of the component set of the page: each case draws the swatches with the theme of the window chosen in its scheme,
// and the swatch of the case gives each part of its preview with the color of its color parameter. The chosen swatch takes its edge and
// its fill from the rule of settings.css, which names the variable of the token that the root of the page holds for the theme of the
// window (theme-tokens.js).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-theme-swatch-tokens.json", import.meta.url), "utf8"));
const { themes } = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
// The comments of the stylesheet are removed, so a comment before a selector is not read as part of it.
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

const dom = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
// The core declaration of the page (exposure.json) is installed as the page installs it, so the command of a swatch is declared.
const { installExposure } = await import("../exposure.js");
installExposure((await import("../exposure.json", { with: { type: "json" } })).default);
const { theme } = await import("../settings-components.js");

/** The color text as the style of an element holds it, so a declared hex value compares with a color that a style holds. */
function color(text) {
  const probe = document.createElement("i");
  probe.style.color = text;
  assert.notEqual(probe.style.color, "", `${text} is no color`);
  return probe.style.color;
}

/** The declarations of the rule whose selector list holds the exact selector. */
function ruleOf(selector) {
  const rule = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].find(([, list]) => list.split(",").map((s) => s.trim()).includes(selector));
  assert.ok(rule, `settings.css has a rule for ${selector}`);
  return rule[2].replace(/\s+/g, "");
}

// contract: settings.theme.swatch-takes-the-tokens
test("every case of settings-theme-swatch-tokens.json draws each part of the swatch in the color of its token", () => {
  const chosen = ruleOf('button.set-theme[aria-checked="true"]');
  for (const { name, window: shown, swatch, scheme } of file.cases) {
    const grid = theme({ themes, now: shown, mode: scheme });
    const el = grid.querySelector(`[data-key="theme:${swatch}"]`);
    assert.ok(el, `${name}: no swatch of ${swatch}`);
    // Each part is a generated row of the spec, which holds the color of its theme in the custom property of its color parameter.
    const preview = el.querySelector(".set-theme__pv");
    const cards = [...preview.querySelectorAll(".set-theme__card")];
    const own = (part, param) => color(part.style.getPropertyValue(`--${part.className}-${param}`));
    const drawn = {
      preview: [own(preview, "fill")],
      "preview-edge": [own(preview, "edge")],
      rail: [own(preview.querySelector(".set-theme__rail"), "fill")],
      card: cards.map((card) => own(card, "fill")),
      "card-edge": cards.map((card) => own(card, "edge")),
      dot: [own(preview.querySelector(".set-theme__dot"), "fill")],
    };
    const tokens = themes.find((t) => t.name === swatch)[scheme];
    for (const [part, colors] of Object.entries(drawn)) {
      const token = file.parts[part];
      assert.ok(token, `${name}: the case gives no token of ${part}`);
      for (const drawnColor of colors) assert.equal(drawnColor, color(tokens[token]), `${name}: ${part} is not ${token}`);
    }
    assert.equal(el.getAttribute("aria-checked"), String(swatch === shown), `${name}: the swatch of the window theme is the chosen one`);
  }
  // The rule of the chosen swatch reads the variables of the theme of the window, which the root of the page holds.
  assert.ok(chosen.includes(`border-color:var(--${file.parts["chosen-edge"]})`), `the chosen edge is not ${file.parts["chosen-edge"]}: ${chosen}`);
  assert.ok(chosen.includes(`background:var(--${file.parts["chosen-fill"]})`), `the chosen fill is not ${file.parts["chosen-fill"]}: ${chosen}`);
});
