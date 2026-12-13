// The rects that the cases of the workbench regions state against Chrome (packages/layout/css/region-styles.mjs, F2190), for each group
// with a table of styles, and the tree of a Region node. This test spawns Chrome.
import assert from "node:assert/strict";
import test from "node:test";
import { measure } from "../../layout/css/chrome.mjs";
import { cssValue, specStyles } from "../../layout/css/spec-styles.mjs";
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

test("a layout value of a component spec becomes the CSS of its node, and an unknown name is refused", () => {
  const lengths = { pad: 8, line: 1.5, share: 0.74 };
  const value = (property, each, props = {}) => cssValue(property, each, props, lengths);
  assert.equal(value("height", "pad"), 8);
  assert.equal(value("height", "100%"), "100%");
  assert.equal(value("position", "absolute"), "absolute");
  assert.equal(value("max-height", { share: "share" }), "74%");
  assert.equal(value("top", { prop: "below" }, { below: 38 }), 38);
  assert.equal(value("top", { sum: ["pad", { times: ["line", { prop: "n" }] }], less: [2] }, { n: 4 }), 12);
  assert.equal(value("margin-top", { times: ["pad", 2], negative: true }), -16);
  assert.throws(() => value("height", "pda"), /no case states the length pda/);
  assert.throws(() => value("top", { prop: "below" }), /the prop below is no number/);
  assert.throws(() => value("top", { plus: ["pad"] }), /unknown form plus/);
});

test("a modifier replaces the layout of its component while its prop holds", () => {
  const { noticePanel } = specStyles(["notice-center"]);
  assert.equal(noticePanel({ style: "popover", below: 38 }).position, undefined);
  assert.equal(noticePanel({ style: "drawer", below: 38 }).top, 38);
});
