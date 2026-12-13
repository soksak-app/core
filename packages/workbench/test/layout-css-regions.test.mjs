// The rects that the cases of the workbench regions state against Chrome (packages/layout/css/region-styles.mjs, F2190), for each group
// with a table of styles, and the tree of a Region node. This test spawns Chrome.
import assert from "node:assert/strict";
import test from "node:test";
import { apart, drawn, groups, measuredCases } from "../../layout/css/region-styles.mjs";

for (const group of groups()) {
  test(`the stated rects of the regions of ${group} are those of Chrome`, async () => {
    const { cases, answers } = await measuredCases(group);
    assert.ok(cases.length > 0);
    assert.deepEqual(apart(cases, answers), []);
  });
}

test("a stated rect that Chrome does not give is reported", () => {
  const rect = { x: 0, y: 0, w: 10, h: 10 };
  const cases = [{ name: "one", hand: { 0: rect, 1: null, 2: rect } }];
  assert.deepEqual(apart(cases, [{ rects: { 0: rect, 1: null, 2: { ...rect, w: 11 } } }]), [{ name: "one", path: "2", hand: rect, chrome: { ...rect, w: 11 } }]);
  assert.equal(apart(cases, [{ rects: { 0: rect, 1: null } }]).length, 1);
  assert.throws(() => apart(cases, [{ error: "no rects" }]), /one: no rects/);
});

test("a Region draws its tree in its place with the state that the place gives, inside a repeat too, and each child keeps its slot", () => {
  const trees = {
    outer: { kind: "Column", children: [{ kind: "Each", slot: "end", props: { items: "/rows", key: "item:/id" }, item: { kind: "Region", props: { name: "inner", state: { owner: "/owner", words: "item:/words" } } } }] },
    inner: { kind: "Row", children: [{ kind: "Each", props: { items: "/words", key: "item:/id" }, item: { kind: "Text", props: { text: { format: "{owner} {word}", values: { owner: "/owner", word: "item:/word" } } } } }] },
  };
  const [root] = drawn("outer", { owner: "one", rows: [{ id: "a", words: [{ id: "b", word: "two" }, { id: "c", word: "three" }] }] }, (name) => trees[name]);
  const [inner] = root.children;
  assert.deepEqual([inner.kind, inner.path, inner.slot], ["Row", "0/0/0", "end"]);
  assert.deepEqual(inner.children.map(({ path, slot, props }) => [path, slot, props.text]), [["0/0/0/0/0", "children", "one two"], ["0/0/0/0/1", "children", "one three"]]);
});
