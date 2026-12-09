// The title of a settings page head is settingsPageTitle of docs/spec/components/settings.json: the heading of level 2 core.settings-tab.title
// at set-head-title and set-head-title-weight in fg, which the generated block of the component draws (docs/spec/settings.md#page-head,
// F1987-7.23).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const { pageHead } = await import("../settings-components.js");
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the title of a page head is the heading core.settings-tab.title", () => {
  const head = pageHead({ title: "모양", description: "테마와 글자 크기" });
  const titles = head.querySelectorAll("[data-expose='core.settings-tab.title']");
  assert.equal(titles.length, 1, "the head holds one title element");
  assert.equal(titles[0].tagName, "H2");
  assert.equal(titles[0].className, "set-head__title");
  assert.equal(titles[0].textContent, "모양");
});

test("the rule of the title is the generated block of settingsPageTitle at the declared size and weight", () => {
  const lines = css.split("\n");
  const start = lines.findIndex((line) => line.includes("generated:begin settingsPageTitle "));
  const end = lines.findIndex((line) => line.includes("generated:end settingsPageTitle "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsPageTitle");
  const block = { start, end };
  const rules = lines.map((line, index) => ({ line, index })).filter(({ line }) => /^\.set-head__title\s*\{/.test(line));
  assert.equal(rules.length, 1, "one rule draws the title");
  assert.ok(rules[0].index > block.start && rules[0].index < block.end, "the rule of the title lies in the generated block");
  assert.match(rules[0].line, /font-size:var\(--set-head-title\)/);
  assert.match(rules[0].line, /font-weight:var\(--set-head-title-weight\)/);
  assert.match(rules[0].line, /margin:0/);
  assert.equal(chrome["set-head-title-weight"], "650");
});
