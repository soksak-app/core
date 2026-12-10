// The oracle of what a change of the stylesheets draws (F1987-27.95): the cascade of the declarations that match an element gives each
// property the value of the declaration that wins as written, by priority, by the specificity of its selector and by its order; a
// style attribute ranks between them. Two elements differ in what they draw when a property has two values, or a value on one side
// only.
import assert from "node:assert/strict";
import test from "node:test";
import { alike, cascadeOf, declarationsOf, differences, specificity } from "../style-oracle.mjs";

const rule = (selectors, decls, order = 0) => ({ selectors: selectors.map((text) => [text, specificity(text)]), decls: declarationsOf(decls), order });

test("the specificity of a selector counts its ids, its classes and its types", () => {
  const same = (selector, expected) => assert.deepEqual(specificity(selector), expected, selector);
  same(".a", [0, 1, 0]);
  same("button.a#x", [1, 1, 1]);
  same(".a:not(.b)", [0, 2, 0]);
  same(".a:not(#b.c)", [1, 2, 0]);
  same(":is(.a, .b.c) .d", [0, 3, 0]);
  same(":where(.a, #b) .d", [0, 1, 0]);
  // :has() takes the specificity of its argument and adds none of its own.
  same(".a:has(> .b span)", [0, 2, 1]);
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

test("the declaration of the more specific selector wins over a later one, and of one specificity the later rule", () => {
  const matched = new Set([".b .a", ".a", ".c"]);
  // .b .a is the most specific, so it wins over the later .c.
  assert.deepEqual(cascadeOf([rule([".a"], "color:red"), rule([".b .a"], "color:blue"), rule([".c"], "color:green", 2)], matched), new Map([["color", "blue"]]));
  // Of one specificity the later rule.
  assert.deepEqual(cascadeOf([rule([".a"], "color:red", 5), rule([".c"], "color:green", 6)], matched), new Map([["color", "green"]]));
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
  const values = (rest, on) => ({ rest: new Map(rest), on: new Map(on) });
  const before = new Map([["div.a", values([["color", "red"], ["gap", "0"]], [["color", "red"]])]]);
  const after = new Map([["div.a", { ...values([["color", "red"]], []), "rest after": new Map([["content", "x"]]) }]]);
  assert.deepEqual(differences(before, after), [
    { element: "div.a", state: "rest", property: "gap", before: "0", after: null },
    { element: "div.a", state: "on", property: "color", before: "red", after: null },
    { element: "div.a", state: "rest after", property: "content", before: null, after: "x" },
  ]);
  assert.deepEqual(differences(before, before), []);
});

test("two values of a shorthand that differ only in their form draw the same", () => {
  assert.equal(alike("margin", "var(--u-1)", "var(--u-1) var(--u-1) var(--u-1) var(--u-1)"), true);
  assert.equal(alike("margin", "1px 2px", "1px 2px 1px 2px"), true);
  assert.equal(alike("margin", "1px 2px 3px", "1px 2px 3px 2px"), true);
  assert.equal(alike("gap", "var(--u-1)", "var(--u-1) var(--u-1)"), true);
  assert.equal(alike("margin", "1px", "2px"), false);
  // A value of a property that is no shorthand of sides or axes, or with a calc() of spaces, is read as written.
  assert.equal(alike("border", "1px solid red", "1px solid red"), true);
  assert.equal(alike("margin", "calc(1px + 2px) 0", "calc(1px + 2px) 0 0 0"), false);
  assert.equal(alike("color", "red", "blue"), false);
  assert.equal(alike("gap", "1px", null), false);
});

// The keywords and the one-number form of flex name three longhands (CSS Flexbox 1, 7.1.1): none is 0 0 auto, auto is 1 1 auto,
// initial is 0 1 auto, and a number n is n 1 0%; so flex:none of a hand rule and flex:0 0 auto of the generator draw the same
// (F1987-45.43).
test("two values of flex that name the same grow, shrink and basis draw the same", () => {
  assert.equal(alike("flex", "none", "0 0 auto"), true);
  assert.equal(alike("flex", "auto", "1 1 auto"), true);
  assert.equal(alike("flex", "initial", "0 1 auto"), true);
  assert.equal(alike("flex", "1", "1 1 0%"), true);
  assert.equal(alike("flex", "1 1 0", "1 1 0%"), true);
  assert.equal(alike("flex", "none", "1 1 auto"), false);
  assert.equal(alike("flex", "1 1 0", "1 1 auto"), false);
});
