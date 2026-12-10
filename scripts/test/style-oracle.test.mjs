// The oracle of what a change of the stylesheets draws (F1987-27.95): the cascade of the declarations that match an element gives each
// property the value of the declaration that wins as written, by priority, by the specificity of its selector and by its order; a
// style attribute ranks between them. Two elements differ in what they draw when a property has two values, or a value on one side
// only.
import assert from "node:assert/strict";
import test from "node:test";
import { cascadeOf, declarationsOf, differences, specificity } from "../style-oracle.mjs";

const rule = (selectors, decls, order = 0) => ({ selectors: selectors.map((text) => [text, specificity(text)]), decls: declarationsOf(decls), order });

test("the specificity of a selector counts its ids, its classes and its types", () => {
  const same = (selector, expected) => assert.deepEqual(specificity(selector), expected, selector);
  same(".a", [0, 1, 0]);
  same("button.a#x", [1, 1, 1]);
  same(".a:not(.b)", [0, 2, 0]);
  same(".a:not(#b.c)", [1, 2, 0]);
  same(":is(.a, .b.c) .d", [0, 3, 0]);
  same(":where(.a, #b) .d", [0, 1, 0]);
  same(".a:has(> .b span)", [0, 3, 1]);
  same(".a:nth-child(2n + 1 of .b.c)", [0, 4, 0]);
  same(".a:nth-child(2)", [0, 2, 0]);
  same("::after", [0, 0, 1]);
  same(".card > *", [0, 1, 0]);
});

test("the declarations of a rule keep their value as written, without !important", () => {
  assert.deepEqual(declarationsOf("color: red ; padding: 0\n  var(--u-1) !important; --x:calc(1px + 2px)"), [
    ["color", "red", false],
    ["padding", "0 var(--u-1)", true],
    ["--x", "calc(1px + 2px)", false],
  ]);
});

test("the declaration of the more specific selector wins, and of one specificity the later rule", () => {
  const matched = new Set([".b .a", ".a", ".c"]);
  assert.deepEqual(cascadeOf([rule([".a"], "color:red"), rule([".b .a"], "color:blue"), rule([".c"], "color:green", 2)], matched), new Map([["color", "green"]]));
  assert.deepEqual(cascadeOf([rule([".b .a"], "color:blue", 5), rule([".a"], "color:red", 6)], matched), new Map([["color", "blue"]]));
  // Two declarations of one property in one rule: the later.
  assert.deepEqual(cascadeOf([rule([".a"], "color:red;color:blue")], matched), new Map([["color", "blue"]]));
});

test("!important ranks over a style attribute, which ranks over a rule; a rule that matches not sets nothing", () => {
  const matched = new Set([".a"]);
  const style = [["color", "green", false]];
  assert.deepEqual(cascadeOf([rule([".a"], "color:red")], matched, style), new Map([["color", "green"]]));
  assert.deepEqual(cascadeOf([rule([".a"], "color:blue !important")], matched, style), new Map([["color", "blue"]]));
  assert.deepEqual(cascadeOf([rule([".b"], "color:red")], matched), new Map());
});

test("elements differ where a property has two values, or a value on one side only, in a state either holds", () => {
  const before = new Map([["div.a", new Map([["rest", new Map([["color", "red"], ["gap", "0"]])], ["on", new Map([["color", "red"]])]])]]);
  const after = new Map([["div.a", new Map([["rest", new Map([["color", "red"]])], ["rest after", new Map([["content", "x"]])]])]]);
  assert.deepEqual(differences(before, after), [
    { element: "div.a", state: "rest", property: "gap", before: "0", after: null },
    { element: "div.a", state: "on", property: "color", before: "red", after: null },
    { element: "div.a", state: "rest after", property: "content", before: null, after: "x" },
  ]);
  assert.deepEqual(differences(before, before), []);
});
