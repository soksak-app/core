// The equivalence oracle of an apply (F1987-27.92): an apply must not change what the page draws. For each element of the documents it
// takes the computed value of each property that the moved rules set, before and after the apply, and it reports each difference with the
// element, the property and both values. A change of one declared value is caught; a move that keeps every value is not a difference.
import assert from "node:assert/strict";
import test from "node:test";
import { drawnDifferences } from "../loose-rules.mjs";

const markup = ['<div class="a" id="x"><span class="b"></span></div>'];

test("a changed declared value of a matched element is a difference with both values", () => {
  const found = drawnDifferences({ before: ".a{color:red}", after: ".a{color:blue}", markup, properties: ["color"] });
  assert.equal(found.length, 1);
  assert.deepEqual(
    { element: found[0].element, property: found[0].property, before: found[0].before, after: found[0].after },
    { element: "div#x.a", property: "color", before: "rgb(255, 0, 0)", after: "rgb(0, 0, 255)" },
  );
});

test("a move that keeps every computed value is no difference, whatever the order of the rules", () => {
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

test("a changed value of a matched element is a difference of the property it sets only", () => {
  const found = drawnDifferences({ before: ".b{gap:0}", after: ".b{gap:1px}", markup, properties: ["color"] });
  assert.deepEqual(found, []);
});
