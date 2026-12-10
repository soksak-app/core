// A loose hand rule (F1987-27.90) is classified into exactly one class: dead when no element can carry its class, base when it names
// no class or id (a global rule), override when it targets a class that a generated block of a spec part defines, and holder when page
// code builds the element by hand and no part generates it. The classes come from the page code, which a dynamic class prefix reaches too.
import assert from "node:assert/strict";
import test from "node:test";
import { classifyRules } from "../loose-rules.mjs";

const rule = (selector) => ({ file: "packages/workbench/app.css", line: 1, selector, head: selector, body: "color:red" });
const code = [
  'const tab = document.createElement("div"); tab.className = "tabs tabs--project";',
  'const row = el(`bar-tab__${kind}`);',
  'button.className = "project-tab"; row.className = "child";',
].join("\n");
const generated = new Map([["gen-x", "sample"]]);

test("a rule whose class no page code names is dead", () => {
  const [found] = classifyRules([rule(".ghost-only")], { code, generated });
  assert.equal(found.class, "dead");
});

test("a rule without a class or an id is a base rule", () => {
  const found = classifyRules(["html", "body", ":root", "*", "button:focus-visible", "::-webkit-scrollbar"].map(rule), { code, generated });
  assert.deepEqual(found.map((each) => each.class), ["base", "base", "base", "base", "base", "base"]);
});

test("a rule on a class of a generated block is an override of its part", () => {
  const [found] = classifyRules([rule(".gen-x > .child")], { code, generated });
  assert.equal(found.class, "override");
  assert.equal(found.target, "sample");
});

test("a rule on a class that page code builds by hand is a holder", () => {
  const [found] = classifyRules([rule(".tabs--project")], { code, generated });
  assert.equal(found.class, "holder");
});

test("a class that a dynamic prefix of page code builds is not dead", () => {
  const [found] = classifyRules([rule(".bar-tab__x")], { code, generated });
  assert.notEqual(found.class, "dead");
});

test("a class only in a negation does not make a rule dead", () => {
  const [found] = classifyRules([rule(".tabs:not(.gone)")], { code, generated });
  assert.equal(found.class, "holder");
});
