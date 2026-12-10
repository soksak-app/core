// The preview cards of the look page take the design's card rules: the head is 28 px high and begins with the card head dot cardHeadDot,
// 6 px in the rail accent, its 11.5 px mono text scales with the text size and is fg2, the head rule and the card border are the rule and edge tokens of the design line and line2,
// the card is bg1 and the body is fg2 (docs/design/settings-projects-plugins.html, .card, .card-h, .card-b; docs/spec/settings.md#look).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { fileURLToPath } from "node:url";

const css = readFileSync(fileURLToPath(new URL("../settings.css", import.meta.url)), "utf8");

/**
 * The declarations of the first rule whose selector is the given text: a hand rule `selector {` or a rule that the generator writes from
 * the spec, `selector{` at the start of a line (F1987-61.01).
 */
function declarationsOf(selector) {
  const hand = css.indexOf(`${selector} {`);
  const generated = new RegExp(`^${selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\{`, "m").exec(css)?.index ?? -1;
  const start = hand !== -1 ? hand : generated;
  assert.notEqual(start, -1, `no rule for ${selector}`);
  return css.slice(start, css.indexOf("}", start));
}

test("the preview head is the mono text of the card head, 11.5 px at the base size, in fg2", () => {
  const head = declarationsOf(".set-preview__head");
  assert.match(head, /font-family:\s*var\(--set-preview-font\)/, "the head font is the mono font of the font setting");
  assert.match(head, /font-size:\s*calc\(var\(--size\)\s*\*\s*var\(--card-tab-at-base\)\s*\/\s*var\(--text-base\)\)/, "the head size is the card tab size of the shared card head");
  assert.match(head, /height:\s*var\(--head-h\)/, "the head height is the shared head height");
  assert.match(head, /padding:\s*0 var\(--card-head-pad\)/, "the head padding is the shared card head padding");
  assert.match(head, /gap:\s*var\(--card-head-gap\)/, "the head gap is the shared card head gap");
  assert.match(head, /color:\s*var\(--fg2\)/, "the head text is the fg2 token");
  assert.match(head, /border-bottom:\s*var\(--bw\) solid var\(--rule\)/, "the head rule is the rule token");
});

test("the preview card is bg1 with the edge border of the design line2, and the body is fg2", () => {
  const card = declarationsOf(".set-preview__card");
  assert.match(card, /background:\s*var\(--bg1\)/, "the card background is bg1");
  assert.match(card, /border:\s*var\(--bw\) solid var\(--edge\)/, "the card border is the edge token");
  assert.match(declarationsOf(".set-preview__body"), /color:\s*var\(--fg2\)/, "the body text is the fg2 token");
});

test("the preview head begins with the card head dot and draws no dot of its own", async () => {
  assert.equal(css.includes(".set-preview__head::before"), false, "the preview head draws a dot of its own");
  const dom = new JSDOM("<!doctype html><html><body></body></html>");
  globalThis.document = dom.window.document;
  try {
    const { previewHead } = await import("../components-pages.js");
    const head = previewHead("터미널");
    assert.equal(head.firstElementChild?.className, "chrome__dot", "the head does not begin with the dot of cardHeadDot");
    assert.equal(head.textContent, "터미널");
  } finally {
    delete globalThis.document;
    dom.window.close();
  }
});

test("the preview container is 128 px high with a 10 px radius, and 22 px below, the group gap of the design", () => {
  const box = declarationsOf(".set-preview");
  assert.match(box, /height:\s*var\(--set-preview-height\)/, "the container height is the declared preview height");
  assert.match(box, /border-radius:\s*var\(--set-preview-radius\)/, "the container radius is the declared preview radius");
  assert.doesNotMatch(box, /margin/, "the container takes no margin: the gap below it is the margin of its group");
  // The group is settingsSection of the spec, whose generated rule ends it with the group gap, as the mygo group draws it.
  assert.match(css, /^\.set-group\{[^}]*margin:0 0 var\(--set-grp-gap\) 0[^}]*\}$/m, "the group of the container ends with the group gap");
  assert.match(box, /background:\s*var\(--bg0\)/, "the container background is bg0");
  assert.match(box, /border:\s*var\(--bw\) solid var\(--rule\)/, "the container border is the rule token");
});
