// The reader of the field layout of a component spec (scripts/component-layout.mjs, docs/spec/spec-layout.md#layout-of-a-component, F2190): what it
// takes, what it refuses with the file and the path, and the schema that states the same form. This test spawns nothing.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { PROPERTIES } from "../../packages/layout/css/style.mjs";
import { PLACE_KEPT, layoutNames, layoutSchema, placingOf, takeLayout } from "../component-layout.mjs";
import { readSpec, repositorySpec, specKindFiles } from "../generate-components.mjs";

const NAMES = layoutNames({ chrome: { "bar-h": "24px", "card-share": "74vh" } }, new Set(["u-3"]));
const part = (fields) => ({ name: "one", family: "toast", params: [{ name: "below", kind: "length" }, { name: "open", kind: "flag" }, { name: "text", kind: "text" }], parts: { kind: "row", children: "children" }, look: {}, ...fields });
const refused = (fields, message) => assert.throws(() => takeLayout(part(fields), NAMES), (error) => {
  assert.ok(error.message.startsWith("docs/spec/components/toast.json: component one: "), error.message);
  assert.match(error.message, message);
  return true;
});

test("the layout of a component, of a part, of its items and of a modifier is taken out of the fields of the writers", () => {
  const read = takeLayout(part({ layout: { "flex-direction": "column", height: "bar-h", "padding-top": 0, "flex-grow": 1, width: "100%" }, items: { layout: { "flex-shrink": 0 } },
    parts: { kind: "row", children: [{ kind: "icon", layout: { "margin-left": "u-3" } }] },
    layoutParams: [{ name: "placed", kind: "flag" }],
    modifiers: [{ modifier: "open", look: { color: "fg" }, layout: { top: { prop: "below" } } }, { modifier: "placed", layout: { position: "absolute" } }] }), NAMES);
  for (const key of ["layout", "items", "layoutParams"]) assert.equal(read[key], undefined);
  assert.deepEqual(read.modifiers, [{ modifier: "open", look: { color: "fg" } }]);
  assert.deepEqual(read.parts, { kind: "row", children: [{ kind: "icon" }] });
  assert.deepEqual(placingOf(read), { layout: { "flex-direction": "column", height: "bar-h", "padding-top": 0, "flex-grow": 1, width: "100%" }, items: { "flex-shrink": 0 },
    parts: { "children[0]": { "margin-left": "u-3" } }, modifiers: [{ prop: "open", layout: { top: { prop: "below" } } }, { prop: "placed", layout: { position: "absolute" } }] });
});

test("a component without layout is left as it is", () => {
  const plain = part({});
  assert.equal(takeLayout(plain, NAMES), plain);
  assert.equal(placingOf(plain), undefined);
});

test("the forms of a value are taken: a prop, a share, a sum and a product", () => {
  const layout = { "max-height": { share: "card-share" }, top: { sum: ["bar-h", { times: ["u-3", { prop: "below" }] }], less: ["u-3"] }, "margin-top": { times: ["u-3", 2], negative: true } };
  assert.deepEqual(placingOf(takeLayout(part({ layout }), NAMES)).layout, layout);
});

test("an unknown property, a shorthand, an unknown token and a wrong keyword are refused with the file and the path", () => {
  refused({ layout: { colour: "red" } }, /: layout\.colour: no property of a style$/);
  refused({ layout: { padding: "u-3" } }, /: layout\.padding: a shorthand; write padding-top, padding-right, padding-bottom and padding-left$/);
  refused({ layout: { gap: "u-3" } }, /: layout\.gap: a shorthand; write row-gap and column-gap$/);
  refused({ layout: { height: "bar-hh" } }, /: layout\.height: "bar-hh" is no keyword of height and no declared length$/);
  refused({ layout: { position: "fixed" } }, /: layout\.position: "fixed" is no keyword of position/);
  refused({ layout: { height: 24 } }, /: layout\.height: the number 24 is no token; only 0 stands as a number$/);
  refused({ layout: { "border-top-width": "50%" } }, /: layout\.border-top-width: takes no percentage$/);
  refused({ layout: { position: "bar-h" } }, /: layout\.position: "bar-h" is no keyword of position$/);
  refused({ layout: {} }, /: layout: states nothing$/);
  refused({ items: { layout: { gap: 0 } } }, /: items\.layout\.gap: a shorthand/);
  refused({ modifiers: [{ modifier: "open", layout: { widht: 0 } }] }, /: modifiers\[0\]\.layout\.widht: no property of a style$/);
  refused({ parts: { kind: "row", children: [{ kind: "icon", layout: { margin: 0 } }] } }, /: parts\.children\[0\]\.layout\.margin: a shorthand/);
});

test("a form that the reader does not know is refused", () => {
  refused({ layout: { top: { plus: ["u-3"] } } }, /: layout\.top: the unknown field plus$/);
  refused({ layout: { top: { prop: "below", sum: ["u-3"] } } }, /: layout\.top: one of prop, share, sum and times/);
  refused({ layout: { top: { prop: "above" } } }, /: layout\.top: the prop above is no param of the component$/);
  refused({ layout: { top: { prop: "text" } } }, /: layout\.top: the prop text is of the kind text, no number$/);
  refused({ layout: { top: { share: "none" } } }, /: layout\.top: none is no declared share$/);
  refused({ layout: { top: { sum: [] } } }, /: layout\.top: an empty sum$/);
  refused({ modifiers: [{ modifier: "shown", layout: { top: 0 } }] }, /: modifiers\[0\]: shown is no param of the component$/);
  refused({ layout: { top: 0 }, layoutParams: [{ name: "below", kind: "length" }] }, /: layoutParams\[0\]: below is a param of the component already$/);
  refused({ layout: { top: 0 }, layoutParams: [{ name: "x", kind: "text" }] }, /: layoutParams\[0\]: the kind text is none of/);
});

test("place beside layout is refused, except on the closed list of components that are still placed by it", () => {
  refused({ layout: { top: 0 }, place: { position: "fixed" } }, /: place: stands beside layout/);
  refused({ layout: { top: 0 }, look: { place: { anchor: "fill" } } }, /: look\.place: stands beside layout/);
  refused({ layout: { top: 0 }, modifiers: [{ modifier: "open", place: { top: "u-0" } }] }, /: modifiers\[0\]\.place: stands beside layout/);
  const head = { name: "layerHead", family: "frames", layout: { top: 0 } };
  assert.deepEqual(takeLayout(part({ ...head, place: { position: "fixed" } }), NAMES).place, { position: "fixed" });
  assert.throws(() => takeLayout(part(head), NAMES), /component layerHead: place: PLACE_KEPT names a component without place; remove the name$/);
  assert.deepEqual(Object.keys(PLACE_KEPT).sort(), ["layerChipGhost", "layerDropTarget", "layerEdge", "layerHead", "layerLine", "noticePanel", "noticeUnreadDot"]);
});

test("the spec refuses the field css as any other unknown field", () => {
  const raw = JSON.parse(readFileSync(new URL("../../docs/spec/components/toast.json", import.meta.url), "utf8"));
  const declaration = JSON.parse(readFileSync(new URL("../../packages/workbench/workbench.json", import.meta.url), "utf8"));
  const read = (change) => {
    const spec = structuredClone(raw);
    change(spec.components.find(({ name }) => name === "toastBox"));
    return readSpec(spec, declaration);
  };
  assert.throws(() => read((box) => { box.css = { top: 0 }; }), /toastBox.*unknown field css/);
  assert.throws(() => read((box) => { box.modifiers[0].css = { top: 0 }; }), /toastBox.*unknown field css/);
});

test("the schema names the properties of style.mjs and the tracked file holds it", () => {
  const schema = layoutSchema();
  assert.deepEqual(Object.keys(schema.$defs.layout.properties), Object.keys(PROPERTIES));
  assert.equal(schema.$defs.layout.additionalProperties, false);
  assert.deepEqual(schema.then.properties.name.enum, Object.keys(PLACE_KEPT));
  assert.deepEqual(JSON.parse(readFileSync(new URL("../../docs/spec/component-layout.schema.json", import.meta.url), "utf8")), schema);
});

test("the kinds table holds one description of a kind: its layout where the component states one, else the placing keys of its look", () => {
  const components = repositorySpec();
  const table = JSON.parse(specKindFiles(components)["packages/layout/kinds.json"]);
  const line = components.find(({ name }) => name === "toastLine");
  assert.deepEqual(table.kinds.toastLine, { holder: true, modifiers: [], ...placingOf(line) });
  for (const component of components.filter((each) => placingOf(each) !== undefined)) {
    assert.equal(table.kinds[component.kind ?? component.name].look, undefined, component.name);
  }
  // A stack is no row and holds children too.
  assert.equal(table.kinds.toastStack.holder, true);
  assert.equal(table.kinds.homeRow.layout, undefined);
  assert.notEqual(table.kinds.homeRow.look, undefined);
  assert.equal(table.layouts, undefined);
  assert.ok(table.layoutTokens.includes("layer-chip-min-w"));
  assert.ok(!table.layoutTokens.includes("absolute"));
});
