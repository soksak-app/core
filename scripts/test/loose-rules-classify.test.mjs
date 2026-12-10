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
// What the classification reads: the page code, the classes of the generated blocks, the classes the elements of the page cases carry,
// the page functions that create an element of a class and the parts of the inventory.
const world = (extra = {}) => ({ code, generated, carried: null, creators: () => [], parts: [], hand: null, ...extra });

test("a rule whose class no page code names is dead", () => {
  const [found] = classifyRules([rule(".ghost-only")], world());
  assert.equal(found.class, "dead");
});

test("a rule without a class or an id is a base rule", () => {
  const found = classifyRules(["html", "body", ":root", "*", "button:focus-visible", "::-webkit-scrollbar"].map(rule), world());
  assert.deepEqual(found.map((each) => each.class), ["base", "base", "base", "base", "base", "base"]);
});

test("a rule on a class of a generated block is an override of its part", () => {
  const [found] = classifyRules([rule(".gen-x > .child")], world());
  assert.equal(found.class, "override");
  assert.equal(found.target, "sample");
});

test("a rule on a class that page code builds by hand is a holder", () => {
  const [found] = classifyRules([rule(".tabs--project")], world());
  assert.equal(found.class, "holder");
});

test("a class that a dynamic prefix of page code builds is not dead", () => {
  const [found] = classifyRules([rule(".bar-tab__x")], world());
  assert.notEqual(found.class, "dead");
});

test("a class only in a negation does not make a rule dead", () => {
  const [found] = classifyRules([rule(".tabs:not(.gone)")], world());
  assert.equal(found.class, "holder");
});

test("a class that no page code names is dead only when no element of the page cases carries it", () => {
  const found = classifyRules([rule(".ghost-only"), rule(".built-dynamically")], world({ carried: new Set(["built-dynamically"]) }));
  assert.deepEqual(found.map((each) => each.class), ["dead", "holder"]);
  assert.match(found[0].why, /ghost-only is named by no page code/);
  assert.match(found[1].why, /carries \.built-dynamically/);
});

test("a class that page code builds by hand is a holder of the part that names its creator, also when a generated block names the class", () => {
  const found = classifyRules([rule(".project-column .bar-tab__x")], world({
    generated: new Map([["bar-tab", "spaceTab"], ["bar-tab__x", "spaceTabClose"]]),
    creators: (cls) => (cls === "bar-tab__x" ? ["packages/workbench/components-bar.js:barTabClose"] : []),
    carried: new Set(["project-column"]),
    parts: [{ name: "projectColumnTab", family: "home", page: [{ file: "packages/workbench/components-bar.js", symbol: "barTabClose" }] }],
  }));
  const [only] = found;
  assert.equal(only.class, "holder");
  assert.equal(only.target, "projectColumnTab");
  assert.equal(only.subject, "bar-tab__x");
});

test("a class that only a generated block draws is an override; one that page code builds with no part is a holder of a new part", () => {
  const [override, holder] = classifyRules([rule(".gen-x:hover"), rule(".hand-made")], world({ creators: (cls) => (cls === "hand-made" ? ["packages/workbench/plane.js:makeHand"] : []) }));
  assert.deepEqual([override.class, override.target, override.subject], ["override", "sample", "gen-x"]);
  assert.deepEqual([holder.class, holder.target, holder.subject], ["holder", null, "hand-made"]);
});

test("the element a rule draws is the subject of its selector, else the nearest class above it", () => {
  const [wild, child] = classifyRules([rule(".gen-x > *"), rule(".gen-x .hand-made")], world({ creators: (cls) => (cls === "hand-made" ? ["packages/workbench/plane.js:makeHand"] : []) }));
  assert.deepEqual([wild.class, wild.target, wild.subject], ["override", "sample", "gen-x"]);
  // A class that only a context above the subject names does not make the rule an override: the element is built by hand.
  assert.deepEqual([child.class, child.target, child.subject], ["holder", null, "hand-made"]);
});

test("with a record the elements that carry a class settle what a dynamic prefix names", () => {
  // set- is the prefix of ids the page builds; no element of the page cases carries .set-reset.
  const idCode = "while (used.has(`set-${n}`)) n += 1;";
  const [noRecord] = classifyRules([rule(".set-reset")], world({ code: idCode }));
  const [settled] = classifyRules([rule(".set-reset")], world({ code: idCode, carried: new Set(["set-row"]) }));
  assert.equal(noRecord.class, "holder");
  assert.equal(settled.class, "dead");
  // A part whose class it is but which the page draws from the spec is no hand part: the rule is an override.
  const [spec] = classifyRules([rule(".spec-part")], world({ generated: new Map([["spec-part", "sample"]]), parts: [{ name: "sample", page: [{ file: "packages/workbench/app.css", symbol: ".spec-part" }] }], hand: new Set() }));
  assert.deepEqual([spec.class, spec.target], ["override", "sample"]);
});
