// The name line of a setting row is the .c-lab of the design, controlsRowName of docs/spec/components/controls.json: one text, no element,
// at set-text and weight 550 in the text color on one line that ends in an ellipsis, whose rule is the generated block
// (docs/spec/settings.md#rows, F1987-7.34).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = window;
globalThis.document = window.document;
const { row } = await import("../settings-controls.js");
const form = readFileSync(new URL("../components-form.js", import.meta.url), "utf8");

test("the name of a row is the text of controlsRowName at the top of its label", () => {
  const name = row({ label: "통로", description: "카드 사이 간격." }).querySelector(".set-row__label > :first-child");
  assert.equal(name.className, "set-row__name");
  assert.equal(name.tagName, "SPAN");
  assert.equal(name.textContent, "통로");
  assert.equal(name.dataset.expose, undefined, "the name is no element");
  assert.match(form, /controlsRowNameElement\(doc, \{ text: label \}\)/, "formRow draws the name with controlsRowName");
});

test("the rule of the name is the generated block of controlsRowName", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");
  const start = css.findIndex((line) => line.includes("generated:begin controlsRowName "));
  const end = css.findIndex((line) => line.includes("generated:end controlsRowName "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block controlsRowName");
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => /^\.set-row__name\s*\{/.test(line));
  assert.equal(rules.length, 1);
  assert.ok(rules[0].index > start && rules[0].index < end);
  assert.match(rules[0].line, /font-size:var\(--set-text\);font-weight:var\(--set-row-name-weight\);/);
  const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
  assert.equal(chrome["set-row-name-weight"], "550", "the weight of the name is the 550 of .c-lab");
  assert.match(rules[0].line, /text-overflow:ellipsis/);
  assert.match(rules[0].line, /color:var\(--fg\)/);
});
