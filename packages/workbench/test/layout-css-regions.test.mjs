// The rects that the cases of the workbench regions state against Chrome (packages/layout/css/region-styles.mjs, F2190), for each group
// with a table of styles, and the tree of a Region node. This test spawns Chrome.
import assert from "node:assert/strict";
import test from "node:test";
import { measure } from "../../layout/css/chrome.mjs";
import { apart, groupCases, groups, withRegions } from "../../layout/css/region-styles.mjs";

for (const group of groups()) {
  test(`the stated rects of the regions of ${group} are those of Chrome`, async () => {
    const cases = await groupCases(group);
    assert.ok(cases.length > 0);
    const answers = await measure(cases.map(({ name, seat, tree, measure: sizes }) => ({ name, seat, tree, measure: sizes })));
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

test("a Region node stands for the tree of its region in the state that it gives", () => {
  const trees = { part: { kind: "Part", props: { text: "/name", word: "fixed" }, children: [{ kind: "Each", props: { items: "/rows", key: "item:/id" }, item: { kind: "Row", props: { text: "item:/text" } } }] },
    inner: { kind: "Each", props: { items: "/rows", key: "item:/id" }, item: { kind: "Row", props: { text: "/name" } } } };
  const tree = (name) => trees[name];
  const when = { not: { empty: "item:/set" } };
  assert.deepEqual(withRegions({ kind: "Holder", children: [{ kind: "Region", props: { name: "part", state: "item:" }, when }] }, tree),
    { kind: "Holder", children: [{ kind: "Part", props: { text: "item:/name", word: "fixed" }, children: [{ kind: "Each", props: { items: "item:/rows", key: "item:/id" }, item: { kind: "Row", props: { text: "item:/text" } } }], when }] });
  const inner = (state) => withRegions({ kind: "Region", props: { name: "inner", state } }, tree);
  assert.equal(inner("/one").item.props.text, "/one/name");
  assert.throws(() => inner("item:/one"), /reads \/name of its state inside an Each/);
});
