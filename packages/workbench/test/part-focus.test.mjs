// The one focus of a generated part (docs/spec/host-parity.md#components-from-one-spec) by the shared case of
// docs/spec/cases/part-focus.json: a part that holds the focus draws the line of the theme token edge, the theme length edgeWidth wide,
// around its box, and the ring of the theme token ring, the chrome length width wide, outside that line. The page draws it with the
// rules that the generator writes from the file into the style sheets of the page.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const FOCUS = JSON.parse(read("../../../docs/spec/cases/part-focus.json"));
const sheets = ["../app.css", "../settings.css"].map(read).join("\n");

/** The rules of the style sheets as [selector, body], one for each selector of a list. */
const rules = [...sheets.matchAll(/(?:^|\})\s*([^{}@]+)\{([^{}]*)\}/g)]
  .flatMap(([, selectors, body]) => selectors.split(",").map((selector) => [selector.trim(), body.trim()]));

// contract: components.part-focus-is-the-focus-of-a-settings-field
test("each part that draws a focus ring draws the edge, the edge width, the ring and the ring width of the shared case", () => {
  const body = `outline:var(--${FOCUS.edgeWidth}) solid var(--${FOCUS.edge});outline-offset:0;`
    + `box-shadow:0 0 0 calc(var(--${FOCUS.edgeWidth}) + var(--${FOCUS.width})) var(--${FOCUS.ring})`;
  const pseudos = FOCUS.parts.map(({ page }) => page);
  // A rule of a part focus is a rule of one of the pseudo classes of the parts that draws a ring outside its line.
  const focusRules = rules.filter(([selector, text]) => pseudos.some((pseudo) => selector.endsWith(pseudo))
    && /box-shadow:0 0 0 calc\(/.test(text) && /outline:/.test(text));
  const pressParts = focusRules.filter(([selector]) => selector.endsWith(FOCUS.parts[0].page));
  assert.ok(pressParts.length > 0, `no press part of the page draws the focus ${FOCUS.parts[0].page}`);
  const other = focusRules.filter(([, text]) => text.replace(/;$/, "") !== body).map(([selector, text]) => `${selector}{${text}}`);
  assert.deepEqual(other, [], "a part draws another focus than the shared case");
});
