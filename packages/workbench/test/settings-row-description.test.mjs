// The description of a setting row is the .c-desc of the design, controlsRowDescription of docs/spec/components/controls.json: one paragraph,
// no element, at set-text-help in the muted color of the design fg3, whose rule is the generated block (docs/spec/settings.md#rows,
// F1987-7.32).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
globalThis.window = window;
globalThis.document = window.document;
const { row } = await import("../settings-controls.js");

test("the description of a row is the paragraph of controlsRowDescription under the name", () => {
  const description = row({ label: "통로", description: "카드 사이 간격." }).querySelector(".set-row__label > .set-row__name + p");
  assert.ok(description, "the row draws its description");
  assert.equal(description.className, "set-row__desc");
  assert.equal(description.textContent, "카드 사이 간격.");
  assert.equal(description.dataset.expose, undefined, "the description is no element");
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");
  const start = css.findIndex((line) => line.includes("generated:begin controlsRowDescription "));
  const end = css.findIndex((line) => line.includes("generated:end controlsRowDescription "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block controlsRowDescription");
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => line.startsWith(".set-row__desc{"));
  assert.equal(rules.length, 1);
  assert.ok(rules[0].index > start && rules[0].index < end);
  assert.match(rules[0].line, /font-size:var\(--set-text-help\)/);
  assert.match(rules[0].line, /color:var\(--muted\)/);
});
