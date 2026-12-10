// The chrome metrics of workbench.json that the workbench applies by script: a media condition cannot read a custom property, and the focus
// mark stands outside its slot by the thickness of its stroke (docs/spec/settings.md#values).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

import { backgroundBlurRule, backgroundScript, CHROME, ROW_WIDTH_RULES, focusMarkBox, installRowWidthRules } from "../chrome-metrics.js";

const read = (name) => readFileSync(new URL(`../${name}`, import.meta.url), "utf8");
const declared = () => JSON.parse(read("workbench.json")).chrome;

/** Runs body while the chrome metric name holds value, and restores the declared value afterwards. */
function withMetric(name, value, body) {
  const kept = CHROME[name];
  CHROME[name] = value;
  try { body(); } finally { CHROME[name] = kept; }
}


test("the focus mark surrounds the slot, outside it on every side by the chrome metric focus-mark-t", () => {
  const thickness = declared()["focus-mark-t"];
  assert.equal(CHROME["focus-mark-t"], thickness);
  assert.match(thickness, /^\d+(\.\d+)?px$/);
  const host = { left: 100, top: 40, width: 900, height: 700 };
  const slot = { left: 310, top: 155, width: 400, height: 250 };
  const placed = () => focusMarkBox(host, slot);
  const out = parseFloat(thickness);
  assert.ok(out > 0);
  assert.deepEqual(placed(), { left: `${210 - out}px`, top: `${115 - out}px`, width: `${400 + out * 2}px`, height: `${250 + out * 2}px` });

  // The outset is read from the metric when the mark is placed.
  withMetric("focus-mark-t", "3px", () => {
    assert.deepEqual(placed(), { left: "207px", top: "112px", width: "406px", height: "256px" });
  });

  // The stroke of the mark is the same metric thick, so the outset keeps the stroke outside the slot.
  const rule = read("app.css").match(/\.focus-mark\{([^}]*)\}/)[1];
  const size = rule.match(/background-size:([^;}]*)/)[1];
  assert.deepEqual([...new Set(size.match(/var\(--[\w-]+\)/g))].sort(), ["var(--focus-mark-len)", "var(--focus-mark-t)"]);
  assert.equal(size.replace(/var\(--[\w-]+\)|[\s,]/g, ""), "");
});

test("the background blur of each web document is the chrome metric scrim-blur", () => {
  assert.ok(backgroundScript(read("background.js")).startsWith(`const SCRIM_BLUR = "${declared()["scrim-blur"]}";\n`));
  assert.match(backgroundBlurRule, new RegExp(`^:root \\{ filter: blur\\(${declared()["scrim-blur"]}\\) !important \\}$`));
});

test("background.js holds no literal blur length, so its blur is the chrome metric scrim-blur and no other value", () => {
  // The script reads no module, so a literal length in its blur rule would be a value of its own beside workbench.json.
  assert.doesNotMatch(read("background.js"), /blur\([^)]*\d/);
});

test("the rules of a narrow Choice take their widths from the chrome metrics, and the page installs them after settings.css", () => {
  const chrome = declared();
  assert.ok(ROW_WIDTH_RULES.includes(`@container (width < ${chrome["set-row-narrow-w"]}) {`));
  assert.ok(ROW_WIDTH_RULES.includes(`@container (width < ${chrome["set-row-stack-w"]}) {`));
  // A narrow row is drawn by the breakpoints of settingsRow, which give its label set-row-label-max of the row.
  assert.ok(read("settings.css").includes(".set-row__label{flex:0 0 auto;max-width:var(--set-row-label-max)}"));
  assert.equal(chrome["set-row-label-max"], "45%");
  // jsdom has no constructed stylesheets, so the document records the sheet that the page adopts after the one that it holds.
  class Sheet { replaceSync(text) { this.text = text; } }
  const held = new Sheet();
  const doc = { defaultView: { CSSStyleSheet: Sheet }, adoptedStyleSheets: [held] };
  installRowWidthRules(doc);
  assert.equal(doc.adoptedStyleSheets.length, 2);
  assert.equal(doc.adoptedStyleSheets[0], held);
  assert.equal(doc.adoptedStyleSheets[1].text, ROW_WIDTH_RULES);
  assert.match(read("index.html"), /installChromeMetrics\(document\.documentElement\);\ninstallRowWidthRules\(document\);/);
});
