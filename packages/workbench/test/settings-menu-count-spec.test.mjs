// The plain count at the end of a menu item is settingsMenuCount of docs/spec/components/settings.json: one text of no element at
// set-text-help in muted, the description text of the design (.c-desc), whose rule is its generated block (docs/spec/settings.md#menu,
// F1987-7.33).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const components = await import("../settings-components.js");
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");
const ui = readFileSync(new URL("../settings-ui.js", import.meta.url), "utf8");

test("the count of a menu item is the text of settingsMenuCount", () => {
  const count = components.settingsMenuCountElement(document, { text: "3" });
  assert.equal(count.tagName, "SPAN");
  assert.equal(count.className, "set-count");
  assert.equal(count.textContent, "3");
  assert.equal(count.dataset.expose, undefined, "the count is no element");
  assert.equal(components.menuCount, undefined, "the hand factory menuCount is gone");
  assert.doesNotMatch(ui, /\bmenuCount\(/);
});

test("the rule of the count is the generated block of settingsMenuCount", () => {
  const start = css.findIndex((line) => line.includes("generated:begin settingsMenuCount "));
  const end = css.findIndex((line) => line.includes("generated:end settingsMenuCount "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsMenuCount");
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => /^\.set-count\s*\{/.test(line));
  assert.equal(rules.length, 1);
  assert.ok(rules[0].index > start && rules[0].index < end);
  assert.match(rules[0].line, /font-size:var\(--set-text-help\)/);
  assert.match(rules[0].line, /color:var\(--muted\)/);
});
