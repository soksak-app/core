// The equivalence oracle of an apply (F1987-27.92): an apply must not change what the page draws. For each element of the documents it
// takes the cascaded value of each property, the value of the declaration that wins as written, before the apply and after it, in the
// rest state, in the engaged state, for each pseudo element and under each condition, and reports each difference with the element, the
// state, the property and both values. jsdom computes no value here: a shorthand that holds var() falls to one initial value whichever
// token it names, so a change of the token would draw the same computed value. The cascaded values of one element decide what it
// inherits and computes in every theme, and the elements below it are read apart.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import test from "node:test";
import { drawn, drawnDifferences, stylesheetsOf } from "../loose-rules.mjs";

const markup = ['<div class="a" id="x"><span class="b"></span></div>'];
const row = ({ element, state, property, before, after }) => ({ element, state, property, before, after });

test("a changed declared value of a matched element is a difference with both values as written", () => {
  const found = drawnDifferences({ before: ".a{color:red}", after: ".a{color:blue}", markup, properties: ["color"] });
  assert.deepEqual(found, [{ element: "div.a < body < html", state: "rest", property: "color", before: "red", after: "blue" }]);
});

test("jsdom computes the same value for two tokens of one shorthand, which the oracle tells apart", () => {
  const before = ".a{border:var(--bw) solid var(--edge)}";
  const after = ".a{border:var(--bw) solid var(--fg)}";
  const found = drawnDifferences({ before, after, markup, properties: ["border"] });
  assert.deepEqual(found.map(row), [
    { element: "div.a < body < html", state: "rest", property: "border", before: "var(--bw) solid var(--edge)", after: "var(--bw) solid var(--fg)" },
  ]);
  // The proof that a computed value of jsdom hides the change: both stylesheets compute the same color of the border.
  const { JSDOM } = createRequire(join(import.meta.dirname, "../../packages/workbench/package.json"))("jsdom");
  const computed = (css) => {
    const document = new JSDOM(`<!doctype html><html><head><style>${css}</style></head><body>${markup[0]}</body></html>`).window.document;
    return document.defaultView.getComputedStyle(document.querySelector(".a")).getPropertyValue("border-top-color");
  };
  assert.equal(computed(before), computed(after));
});

test("a move that keeps every cascaded value is no difference, whatever the order of the rules", () => {
  const found = drawnDifferences({
    before: ".a{color:red} #x{color:blue}",
    after: "#x{color:blue} .a{color:red} .unmatched{color:green}",
    markup,
    properties: ["color"],
  });
  assert.deepEqual(found, []);
});

test("a changed value of a rule that matches no element is no difference", () => {
  assert.deepEqual(drawnDifferences({ before: ".c{gap:0}", after: ".c{gap:1px}", markup, properties: ["gap", "color"] }), []);
});

test("a changed value of a matched element is a difference of the properties read only", () => {
  assert.deepEqual(drawnDifferences({ before: ".b{gap:0}", after: ".b{gap:1px}", markup, properties: ["color"] }), []);
  assert.deepEqual(drawnDifferences({ before: ".b{gap:0}", after: ".b{gap:1px}", markup }), [
    { element: "span.b < div.a < body < html", state: "rest", property: "gap", before: "0", after: "1px" },
  ]);
});

test("a rule that leaves is a difference to no value; a rule that comes is one from no value", () => {
  assert.deepEqual(drawnDifferences({ before: ".a{color:red}", after: "", markup, properties: ["color"] }), [
    { element: "div.a < body < html", state: "rest", property: "color", before: "red", after: null },
  ]);
  assert.deepEqual(drawnDifferences({ before: "", after: ".b{gap:1px}", markup, properties: ["gap"] }), [
    { element: "span.b < div.a < body < html", state: "rest", property: "gap", before: null, after: "1px" },
  ]);
});

test("a rule of a state is read in the engaged state and one of a pseudo element under its pseudo element", () => {
  assert.deepEqual(drawnDifferences({ before: ".a:hover{color:red}", after: ".a:hover{color:blue}", markup, properties: ["color"] }), [
    { element: "div.a < body < html", state: "on", property: "color", before: "red", after: "blue" },
  ]);
  assert.deepEqual(drawnDifferences({ before: ".a::after{border-color:red}", after: ".a::after{border-color:blue}", markup, properties: ["border-color"] }), [
    { element: "div.a < body < html", state: "rest after", property: "border-color", before: "red", after: "blue" },
  ]);
});

test("a rule inside a condition is read under it", () => {
  const found = drawnDifferences({ before: "@media (min-width: 1px){.a{color:red}}", after: "@media (min-width: 1px){.a{color:blue}}", markup, properties: ["color"] });
  assert.deepEqual(found, [{ element: "div.a < body < html", state: "rest @media (min-width: 1px)", property: "color", before: "red", after: "blue" }]);
});

test("a style attribute wins a rule and loses a rule with !important", () => {
  const styled = ['<div class="a" style="color:green"></div>'];
  assert.deepEqual(drawnDifferences({ before: ".a{color:red}", after: ".a{color:blue}", markup: styled, properties: ["color"] }), []);
  assert.deepEqual(drawnDifferences({ before: ".a{color:red}", after: ".a{color:blue !important}", markup: styled, properties: ["color"] }), [
    { element: "div.a{color} < body < html", state: "rest", property: "color", before: "green", after: "blue" },
  ]);
});

test("the elements of a record stand in for documents of markup, with the names of the properties of their style attribute", () => {
  const record = { selectors: [".a", ".b"], contexts: [["div.a{gap} < body < html", { rest: [0] }]] };
  assert.deepEqual(drawnDifferences({ record, before: ".a{color:red}", after: ".a{color:blue}", properties: ["color"] }), [
    { element: "div.a{gap} < body < html", state: "rest", property: "color", before: "red", after: "blue" },
  ]);
  // A property of the style attribute of the element wins the rules in both states.
  const styled = { selectors: [".a"], contexts: [["div.a{color} < body < html", { rest: [0] }]] };
  assert.deepEqual(drawnDifferences({ record: styled, before: ".a{color:red}", after: ".a{color:blue}", properties: ["color"] }), []);
});

test("a record taken without a selector of the stylesheets is refused: it holds no match of that selector", () => {
  const record = { selectors: [".a"], contexts: [] };
  assert.throws(() => drawnDifferences({ record, before: ".a{color:red} .late{gap:0}", after: ".a{color:blue}" }), /\.late/);
});

test("the element of a selector of the rule stands in when no element of the record matches it", () => {
  // A case draws a part of the page only: the element built for the selector is read beside the elements of the record.
  const record = { selectors: [".late"], classes: [], contexts: [] };
  const { found, unbuilt } = drawn({ record, before: ".late{color:red}", after: ".late{color:blue}", selectors: [".late", ".x:lang(ko)"] });
  assert.deepEqual(found, [{ element: ".late => div.late < body < html", state: "rest", property: "color", before: "red", after: "blue" }]);
  // A selector whose element cannot be built is named: the apply leaves its rule.
  assert.deepEqual(unbuilt, [".x:lang(ko)"]);
});

// A shorthand of four sides and its longhands set the same sides (F1987-45.34): the oracle reads each side by its longhand, so
// margin:0 var(--divider) 0 0 draws what margin-right:var(--divider) draws, as a side no declaration sets is at its initial value 0;
// a side that changes is a difference named by its longhand.
test("a shorthand of four sides and its longhands draw the same side by side", () => {
  assert.deepEqual(drawnDifferences({ before: ".a{margin-right:var(--divider)}", after: ".a{margin:0 var(--divider) 0 0}", markup }), []);
  assert.deepEqual(drawnDifferences({ before: ".a{margin-right:var(--divider)}", after: ".a{margin:0 var(--u-1) 0 0}", markup }), [
    { element: "div.a < body < html", state: "rest", property: "margin-right", before: "var(--divider)", after: "var(--u-1)" },
  ]);
  assert.deepEqual(drawnDifferences({ before: ".a{padding:var(--u-1)} .a{padding-left:0}", after: ".a{padding:var(--u-1) var(--u-1) var(--u-1) 0}", markup }), []);
});

// The page writes no dir and no writing mode, so a logical side of the box is the physical side of a horizontal line left to right
// (F1987-46.2): margin-inline-start is margin-left, and the later or the more specific of the two wins, as the browser cascades them.
test("a logical side of the box cascades with the physical side it names left to right", () => {
  assert.deepEqual(drawnDifferences({ before: ".a{margin-inline-start:auto} div.a{margin-left:0}", after: ".a{margin-inline-start:auto} div.a{margin:0}", markup }), []);
  assert.deepEqual(drawnDifferences({ before: ".a{margin-inline-start:auto}", after: ".a{margin-left:auto}", markup }), []);
  assert.deepEqual(drawnDifferences({ before: ".a{padding-inline:var(--u-1)}", after: ".a{padding:0 var(--u-1)}", markup }), []);
  assert.deepEqual(drawnDifferences({ before: ".a{margin-inline-start:auto} div.a{margin-left:0}", after: ".a{margin-inline-start:auto}", markup }), [
    { element: "div.a < body < html", state: "rest", property: "margin-left", before: "0", after: "auto" },
  ]);
});

// The oracle cascades the stylesheets in the order the page links them (packages/workbench/index.html), so a rule of home.css loses a
// rule of the same specificity in settings.css, as in the window; a stylesheet that the page links not stands after them.
test("the stylesheets stand in the order that the page links them", () => {
  const page = readFileSync(join(import.meta.dirname, "../../packages/workbench/index.html"), "utf8");
  const linked = [...page.matchAll(/<link rel="stylesheet" href="\.\/([^"]+)">/g)].map((match) => `packages/workbench/${match[1]}`);
  const paths = stylesheetsOf().map((file) => file.path);
  assert.deepEqual(paths.slice(0, linked.length), linked);
  assert.deepEqual(paths.slice(0, 3), ["packages/workbench/app.css", "packages/workbench/home.css", "packages/workbench/settings.css"]);
});
