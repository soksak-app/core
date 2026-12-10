// The project home draws the values of the design launcher (docs/design/settings-projects-plugins.html, renderLauncher and the .ln rules), with the soksak
// logo in place of the mark of the design (docs/spec/projects.md#project-home): the column on the bg1 background, the list and the row lines in the rule token, the selected row in
// the acc-soft tint, the hover of an unselected row in bg4, the notes in fg2, and the open badge as the shared Badge.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

// The comments of the stylesheet are removed, so a comment before a selector is not read as part of it.
const css = readFileSync(new URL("../home.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
const components = readFileSync(new URL("../components-home.js", import.meta.url), "utf8");

/** The declaration block of the rule whose selector list holds the exact selector. */
function ruleOf(selector) {
  const rule = [...css.matchAll(/([^{}]*)\{([^{}]*)\}/g)].find(([, list]) => list.split(",").map((s) => s.trim()).includes(selector));
  assert.ok(rule, `home.css has a rule for ${selector}`);
  return rule[2];
}

const cases = [
  ["the logo takes the brand text colour of the dark mode, as the title bar logo does", ".home__logo", "color:var(--brand-text-dark)"],
  ["the logo takes the brand text colour of the light mode, as the title bar logo does", ":root[data-mode=light] .home__logo", "color:var(--brand-text-light)"],
  ["the launcher column is on bg1 of the design (.ln background)", ".home-screen", "background:var(--bg1)"],
  ["the list border is the rule line of the design (.ln-list)", ".home__list", "border:var(--bw) solid var(--rule)"],
  ["the row separator is the rule line of the design (.ln-row+.ln-row)", ".home-row.home-row--separated", "border-color:var(--rule);border-width:var(--bw) 0 0 0"],
  ["the selected row has the accent tint acc-soft of the design (.ln-row.hi)", ".home-row.home-row--selected", "background:var(--acc-soft)"],
  ["the hover of a row is bg4 of the design (.ln-row:hover:not(.hi)); the selected rule follows it and draws over it", ".home-row:hover", "background:var(--bg4)"],
  ["the no-result note is fg2 of the design (.ln-empty)", ".home-no-results", "color:var(--fg2)"],
  ["the hint of the path row of a typed path is fg2 of the design (.ln-empty)", ".home-entry__hint", "color:var(--fg2)"],
];

for (const [name, selector, declaration] of cases) {
  test(name, () => {
    assert.ok(ruleOf(selector).replace(/\s+/g, "").includes(declaration.replace(/\s+/g, "")), `${selector} declares ${declaration}`);
  });
}

test("the open badge is the shared Badge component in the acc tone, not a text style (.c-badge)", async () => {
  const home = readFileSync(new URL("../home.js", import.meta.url), "utf8");
  assert.match(home, /import \{[^}]*\bbadge\b[^}]*\} from "\.\/settings-components\.js"/, "home.js imports the shared badge");
  assert.match(home, /badge\(\{ text: "열림", tone: "acc", expose: null \}\)/, "home.js draws the open badge in the acc tone and names no element");
  assert.doesNotMatch(css, /\.home-row__badge/, "home.css has no text style of the open badge");
  // The drawn badge holds the open label in the acc tone and names no element of the settings tab, as the native home draws it.
  const dom = new JSDOM("<!doctype html><html><body></body></html>");
  globalThis.document = dom.window.document;
  try {
    const { badge } = await import("../settings-components.js");
    const drawn = badge({ text: "열림", tone: "acc", expose: null });
    assert.equal(drawn.className, "set-badge", "the open badge is not the shared Badge");
    assert.equal(drawn.textContent, "열림", "the open badge does not show 열림");
    assert.equal(drawn.dataset.tone, "acc", "the open badge is not in the acc tone");
    assert.equal(drawn.dataset.expose, undefined, "the open badge of the project home names an element of the settings tab");
  } finally {
    delete globalThis.document;
    dom.window.close();
  }
});

test("the home brand draws the soksak logo of the title bar and no mark or name of the design", () => {
  assert.match(components, /export function homeLogoElement\(/, "components-home.js has the generated logo homeLogo");
  assert.match(components, /el\.innerHTML = iconMarkup\(icon\);/, "the home logo draws the declared image icon");
  assert.match(readFileSync(new URL("../home.js", import.meta.url), "utf8"), /parts\.homeLogoElement\(document, \{ icon: 'brand-logo', label: 'soksak' \}\)/, "the home brand draws the brand logo");
  assert.doesNotMatch(components, /homeIcon\("logo"\)|"SOKSAK"/, "the home brand draws the design mark or the name SOKSAK");
  assert.doesNotMatch(css, /\.home__name/, "home.css styles a name beside the logo");
});
