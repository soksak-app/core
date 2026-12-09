// The note line under the box of a section is settingsSectionNote of docs/spec/components/settings.json: one paragraph, no element, whose
// rule is the generated block that stands it set-desc-after-gap below the box (docs/spec/settings.md#plugin-page, F1987-7.31).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const { settingsSectionNoteElement } = await import("../settings-components.js");
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");

test("the note line is the paragraph of settingsSectionNote", () => {
  const note = settingsSectionNoteElement(document, { text: "설치하면 들어온다." });
  assert.equal(note.tagName, "P");
  assert.equal(note.className, "set-group__note");
  assert.equal(note.textContent, "설치하면 들어온다.");
  assert.equal(note.dataset.expose, undefined, "the note is no element");
});

test("the rule of the note is the generated block of settingsSectionNote and no hand rule names the old class", () => {
  const start = css.findIndex((line) => line.includes("generated:begin settingsSectionNote "));
  const end = css.findIndex((line) => line.includes("generated:end settingsSectionNote "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsSectionNote");
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => line.startsWith(".set-group__note{"));
  assert.equal(rules.length, 1);
  assert.ok(rules[0].index > start && rules[0].index < end);
  assert.match(rules[0].line, /padding:var\(--set-desc-after-gap\) /);
  assert.ok(!css.some((line) => line.includes("set-group__desc--after")), "a hand rule names .set-group__desc--after");
});
