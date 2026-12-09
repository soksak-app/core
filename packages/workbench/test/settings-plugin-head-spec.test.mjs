// The head of a plugin row (.c-lab-row of the design) is settingsPluginHead of docs/spec/components/settings.json: a column that takes the
// room beside the Mark, whose first line is settingsPluginLab, the name and the badges set-plugin-lab-gap apart on lines that wrap, at
// least set-plugin-lab-min-h high. The name is controlsRowName, the name of every settings row: set-text in the weight
// set-row-name-weight on one line (docs/spec/settings.md#installed, F1987-8.82).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = window;
globalThis.document = window.document;
const { plugHead, plugLab, plugName } = await import("../components-plugins.js");
const source = readFileSync(new URL("../components-plugins.js", import.meta.url), "utf8");
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");

test("the head of a plugin row is settingsPluginHead, its name line settingsPluginLab and its name controlsRowName", () => {
  const name = plugName("Alpha");
  assert.equal(name.className, "set-row__name");
  assert.equal(name.textContent, "Alpha");
  const lab = plugLab([name, document.createElement("span")]);
  assert.equal(lab.className, "set-plugin-row__lab");
  const head = plugHead([lab, document.createElement("p")]);
  assert.equal(head.className, "set-plugin-row__head");
  assert.deepEqual([...head.children].map((child) => child.className || child.tagName), ["set-plugin-row__lab", "P"]);
  assert.match(source, /settingsPluginHeadElement\(document\.createElement\("div"\)\)/);
  assert.match(source, /settingsPluginLabElement\(document\.createElement\("div"\)\)/);
  assert.match(source, /controlsRowNameElement\(document, \{ text \}\)/);
});

test("the rules of the head and the name line are the generated blocks, and no hand rule names the name", () => {
  for (const [selector, name, declarations] of [
    [".set-plugin-row__head", "settingsPluginHead", ["flex-direction:column", "flex:1 1 0", "min-width:0"]],
    [".set-plugin-row__lab", "settingsPluginLab", ["align-items:center", "gap:var(--set-plugin-lab-gap)", "flex-wrap:wrap", "min-height:var(--set-plugin-lab-min-h)"]],
  ]) {
    const start = css.findIndex((line) => line.includes(`generated:begin ${name} `));
    const end = css.findIndex((line) => line.includes(`generated:end ${name} `));
    assert.ok(start >= 0 && end > start, `settings.css holds the generated block ${name}`);
    const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => line.split("{")[0].split(",").some((part) => part.trim() === selector));
    assert.equal(rules.length, 1, `no hand rule names ${selector}`);
    assert.ok(rules[0].index > start && rules[0].index < end, `${selector} stands in the block ${name}`);
    for (const declaration of declarations) assert.ok(rules[0].line.includes(declaration), `${selector} declares ${declaration}`);
  }
  assert.equal(css.some((line) => line.includes(".set-plugin-row__name")), false, "a hand rule names .set-plugin-row__name");
});
