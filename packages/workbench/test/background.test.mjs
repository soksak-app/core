import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

import { backgroundBlurRule, backgroundScript } from "../chrome-metrics.js";

// The script as the frontend stages it, which declares the chrome metric scrim-blur that the script reads.
const source = backgroundScript(readFileSync(new URL("../background.js", import.meta.url), "utf8"));
for (const early of [true, false]) {
  test(`background state delivered ${early ? "before" : "after"} script initialization applies and clears blur`, () => {
    const original = {};
    const document = { adoptedStyleSheets: [original] };
    const window = early ? { __soksakBackground: true } : {};
    class CSSStyleSheet { replaceSync(css) { this.css = css; } }
    runInNewContext(source, { window, document, CSSStyleSheet });
    if (!early) window.__soksakBackground = true;
    assert.equal(document.adoptedStyleSheets.length, 2);
    assert.equal(document.adoptedStyleSheets[0], original);
    assert.equal(document.adoptedStyleSheets[1].css, backgroundBlurRule);
    window.__soksakBackground = true;
    assert.equal(document.adoptedStyleSheets.length, 2, "repeated state must not duplicate the stylesheet");
    window.__soksakBackground = false;
    assert.deepEqual(Array.from(document.adoptedStyleSheets), [original]);
  });
}
