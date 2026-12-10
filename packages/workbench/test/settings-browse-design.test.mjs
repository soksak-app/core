// The controls of Browse are the design of docs/design/settings-projects-plugins.html: the search and the select sort on one line with an 8px gap, the select at
// 150px, the sub line with a 12px gap, and the category chips with the design's background, the on-state accent, the text color and the
// mono count (docs/spec/settings.md#browse).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");

/** The declarations of every rule whose selector list names exactly selector. */
function declarationsOf(selector) {
  const found = [];
  for (const rule of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (rule[1].split(",").some((part) => part.trim() === selector)) found.push(rule[2]);
  }
  assert.ok(found.length > 0, `no rule for ${selector}`);
  return found.join("\n");
}

/** The declared value of a property in the rules of selector. */
function valueOf(selector, property) {
  const escaped = property.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = declarationsOf(selector).match(new RegExp(`(?:^|[\\s;{])${escaped}\\s*:\\s*([^;}]+)(?:;|$)`));
  assert.ok(match, `${selector} does not declare ${property}`);
  return match[1].trim();
}

test("the search line and the sub line of Browse have the gaps of the design, 8px and 12px", () => {
  assert.equal(valueOf(".set-browse-top", "gap"), "var(--set-browse-top-gap)", "the search line gap is not its token");
  assert.equal(findToken("set-browse-top-gap"), "8px", "the search line gap token is not 8px");
  assert.equal(valueOf(".set-browse-sub", "gap"), "var(--set-browse-sub-gap)", "the sub line gap is not its token");
  assert.equal(findToken("set-browse-sub-gap"), "12px", "the sub line gap token is not 12px");
});

test("the select 정렬 of Browse has the design's fixed width of 150px", () => {
  assert.equal(valueOf(".set-browse-sort", "width"), "var(--set-browse-sort-w)", "the sort select width is not its token");
  assert.equal(findToken("set-browse-sort-w"), "150px", "the sort select width token is not 150px");
});

test("a category chip has the design's surface, text color and border", () => {
  assert.equal(valueOf(".set-cats__b", "background"), "var(--bg)", "the chip background is not the control surface of the design");
  assert.equal(valueOf(".set-cats__b", "color"), "var(--fg2)", "the chip text is not fg2 as the design draws it");
});

test("an on chip has the design's accent background and border, without an inset ring", () => {
  assert.equal(valueOf('.set-cats__b[aria-checked="true"]', "background"), "var(--acc-soft)", "the on chip background is not acc-soft");
  assert.equal(valueOf('.set-cats__b[aria-checked="true"]', "border-color"), "color-mix(in srgb, var(--rail) var(--set-cat-on-border-mix), transparent)",
    "the on chip border is not the accent at its token ratio");
  assert.equal(findToken("set-cat-on-border-mix"), "55%", "the on chip border ratio is not 55%");
  assert.doesNotMatch(declarationsOf('.set-cats__b[aria-checked="true"]'), /box-shadow/, "the on chip keeps an inset ring the design does not draw");
});

test("the count of a chip is the design's mono text in fg3, the muted token, and fg2 on an on chip", () => {
  assert.equal(valueOf(".set-cats__n", "font-family"), "var(--ui-mono-font)", "the count is not the mono font");
  assert.equal(valueOf(".set-cats__n", "font-size"), "var(--set-cat-count-size)", "the count size is not the chip count size token");
  assert.equal(valueOf(".set-cats__n", "color"), "var(--muted)", "the count color is not muted, the design fg3");
  assert.equal(valueOf('.set-cats__b[aria-checked="true"] .set-cats__n', "color"), "var(--fg2)", "the count of an on chip is not fg2");
});

test("a disabled chip uses the design's opacity .4, from its own token", () => {
  assert.equal(valueOf(".set-cats__b:disabled", "opacity"), "var(--set-cat-disabled-opacity)", "the disabled chip uses the input opacity");
  assert.equal(findToken("set-cat-disabled-opacity"), ".4", "the token is not .4");
});

/** The value of a key of the settings declaration of workbench.json, in any section of it. */
function findToken(key) {
  const text = readFileSync(new URL("../workbench.json", import.meta.url), "utf8");
  const match = text.match(new RegExp(`"${key}"\\s*:\\s*"([^"]+)"`));
  return match ? match[1] : undefined;
}
