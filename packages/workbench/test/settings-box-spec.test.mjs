// The box of the rows of a section is the card of the design (.c-card), controlsBox of docs/spec/components/controls.json: a column in the
// rule line on the card fill at the corner set-box-r, a query container of its width, and a group named after its section, whose rule is
// the generated block (docs/spec/settings.md#rows, F1987-7.35).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const { window } = new JSDOM("<!doctype html><body></body>", { url: "https://example.test/" });
const doc = window.document;
const { formSection } = await import("../components-form.js");
const form = readFileSync(new URL("../components-form.js", import.meta.url), "utf8");

test("the box of a section is controlsBox, a group named after the section", () => {
  const { el } = formSection(doc, { label: "모양", box: [doc.createElement("div")] });
  const box = el.querySelector(".set-box");
  assert.equal(box.getAttribute("role"), "group");
  assert.equal(box.getAttribute("aria-label"), "모양 카드");
  // The generated controlsBox creates the box and sets its class and its name, controlsBoxElement (F1987-36.08); formBox creates no
  // element by hand, so the kit copy of the form shapes draws nothing outside a generated block (F1987-71.49).
  assert.match(form, /const box = controlsBoxElement\(doc, \{ label \}\);/, "formBox draws the box with controlsBox");
  const bare = formSection(doc, { box: [] }).el.querySelector(".set-box");
  assert.equal(bare.getAttribute("role"), null, "a box of a section of no title is no group");
});

test("the rule of the box is the generated block of controlsBox", () => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");
  const start = css.findIndex((line) => line.includes("generated:begin controlsBox "));
  const end = css.findIndex((line) => line.includes("generated:end controlsBox "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block controlsBox");
  const rules = css.map((line, index) => ({ line, index })).filter(({ line }) => /^\.set-box\s*[{,]/.test(line));
  assert.equal(rules.length, 1, "no hand rule names .set-box");
  assert.ok(rules[0].index > start && rules[0].index < end);
  assert.match(rules[0].line, /flex-direction:column/);
  assert.match(rules[0].line, /border:var\(--bw\) solid var\(--rule\)/);
  assert.match(rules[0].line, /border-radius:var\(--set-box-r\)/);
  assert.match(rules[0].line, /background:var\(--card\)/);
  assert.match(rules[0].line, /container-type:inline-size/);
});
