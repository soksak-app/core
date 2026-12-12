// The back link above the title of a plugin page is the .vs-link.bl-back of the design, settingsBackLink of
// docs/spec/components/settings.json: the arrow and the label in the accent at set-text-sm, underlined under the pointer, whose rules are
// the generated block (docs/spec/settings.md#plugin-page, F1987-7.36).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = window;
globalThis.document = window.document;
const { settingsBackLinkElement } = await import("../settings-components.js");
const source = readFileSync(new URL("../settings-components.js", import.meta.url), "utf8");

test("the back link is settingsBackLink: the arrow and the label of its page", () => {
  const link = settingsBackLinkElement(document, { name: "core.settings-tab.back", label: "설치된 플러그인" });
  assert.equal(link.className, "set-back");
  assert.equal(link.dataset.expose, "core.settings-tab.back");
  assert.equal(link.firstElementChild.tagName.toLowerCase(), "svg");
  assert.equal(link.querySelector(".set-back__label").textContent, "설치된 플러그인");
  assert.match(source, /settingsBackLinkElement\(document, \{/, "backLink draws the link with settingsBackLink");
});

test("the rules of the back link are the generated block of settingsBackLink", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");
  const start = css.findIndex((line) => line.includes("generated:begin settingsBackLink "));
  const end = css.findIndex((line) => line.includes("generated:end settingsBackLink "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsBackLink");
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => /^(button)?\.set-back[\s:{,]/.test(line));
  assert.ok(rules.length > 0 && rules.every(({ index }) => index > start && index < end), "no hand rule names .set-back");
  const block = css.slice(start, end).join("\n");
  // The text of the link follows the typography of the family, which the generator writes between the box and its padding (F1987-73).
  assert.match(block, /button\.set-back\{[^}]*margin:0 0 var\(--set-back-space\);[^}]*padding:var\(--set-back-pad-y\) 0;[^}]*color:var\(--rail\)/);
  assert.match(block, /\.set-back__label\{font-family:var\(--ui-font\);font-size:var\(--set-text-sm\)/);
  assert.match(block, /button\.set-back:hover\{text-decoration:underline\}/);
});
