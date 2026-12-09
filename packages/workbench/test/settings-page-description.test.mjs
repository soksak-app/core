// The description of a settings page head is settingsPageDescription of docs/spec/components/settings.json: one paragraph at
// set-text-sm in fg2, set-head-desc-gap below the title, whose line breaks stay inside it; on a plugin page it is the element
// core.settings-tab.plugins.about (docs/spec/settings.md#page-head, F1987-7.27).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const { pageHead } = await import("../settings-components.js");
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");

test("the description of a plugin page is one paragraph core.settings-tab.plugins.about that keeps its line breaks", () => {
  const head = pageHead({ title: "프로브", description: "첫 줄\n\n  둘째 줄 \n", descriptionExpose: "core.settings-tab.plugins.about" });
  const about = head.querySelectorAll("[data-expose='core.settings-tab.plugins.about']");
  assert.equal(about.length, 1, "the head holds one description element");
  assert.equal(about[0].tagName, "P");
  assert.equal(about[0].className, "set-head__desc");
  assert.equal(about[0].textContent, "첫 줄\n둘째 줄");
});

test("the description of a core page is a paragraph of no element name", () => {
  const head = pageHead({ title: "모양", description: "테마와 글자 크기" });
  const descriptions = head.querySelectorAll(".set-head__desc");
  assert.equal(descriptions.length, 1);
  assert.equal(descriptions[0].dataset.expose, undefined);
});

test("the rule of the description is the generated block of settingsPageDescription and keeps the line breaks", () => {
  const start = css.findIndex((line) => line.includes("generated:begin settingsPageDescription "));
  const end = css.findIndex((line) => line.includes("generated:end settingsPageDescription "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsPageDescription");
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => /^\.set-head__desc\s*\{/.test(line));
  assert.equal(rules.length, 1, "one rule draws the description");
  assert.ok(rules[0].index > start && rules[0].index < end, "the rule of the description lies in the generated block");
  assert.match(rules[0].line, /white-space:pre-line/);
  assert.match(rules[0].line, /padding:var\(--set-head-desc-gap\) 0 0 0/);
});
