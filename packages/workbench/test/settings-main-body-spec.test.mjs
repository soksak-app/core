// The main column beside the menu (.c-main of the design) is settingsMain of docs/spec/components/settings.json, and the pane in it
// (.c-scroll) is settingsBody: a column that takes the room between the page head and the foot and scrolls the sections or the search
// result inside the padding u-8, set-pad-x and set-pane-pad-b. Their rules are the generated blocks (docs/spec/settings.md#frame-components,
// F1987-8.81).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = window;
globalThis.document = window.document;
const { mainColumn, pane } = await import("../settings-components.js");
const source = readFileSync(new URL("../settings-components.js", import.meta.url), "utf8");
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");

/** The rule lines of selector in settings.css and the lines of the generated block of name. */
function placed(selector, name) {
  const start = css.findIndex((line) => line.includes(`generated:begin ${name} `));
  const end = css.findIndex((line) => line.includes(`generated:end ${name} `));
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => new RegExp(`^${selector.replace(".", "\\.")}\\s*[{,]`).test(line));
  return { start, end, rules };
}

test("the main column and the pane are settingsMain and settingsBody", () => {
  const body = pane("look", [document.createElement("section")]);
  assert.equal(body.className, "set-pane");
  assert.equal(body.dataset.expose, "core.settings-tab.pane");
  assert.equal(body.dataset.scrollKey, "look");
  const main = mainColumn(document.createElement("header"), body, document.createElement("footer"));
  assert.equal(main.className, "set-main");
  assert.deepEqual([...main.children].map((child) => child.tagName), ["HEADER", "DIV", "FOOTER"]);
  assert.match(source, /settingsMainElement\(document\.createElement\("div"\)\)/, "mainColumn draws the column with settingsMain");
  assert.match(source, /settingsBodyElement\(document\.createElement\("div"\)\)/, "pane draws the pane with settingsBody");
});

test("the rules of the main column and the pane are the generated blocks", () => {
  for (const [selector, name, declarations] of [
    [".set-main", "settingsMain", ["flex-direction:column", "flex:1 1 0", "min-width:0", "min-height:0", "height:var(--fill)"]],
    [".set-pane", "settingsBody", ["flex-direction:column", "flex:1 1 0", "min-height:0", "padding:var(--u-8) var(--set-pad-x) var(--set-pane-pad-b)", "overflow:auto"]],
  ]) {
    const { start, end, rules } = placed(selector, name);
    assert.ok(start >= 0 && end > start, `settings.css holds the generated block ${name}`);
    assert.equal(rules.length, 1, `no hand rule names ${selector}`);
    assert.ok(rules[0].index > start && rules[0].index < end, `${selector} stands in the block ${name}`);
    for (const declaration of declarations) assert.ok(rules[0].line.includes(declaration), `${selector} declares ${declaration}`);
  }
});
