// The reader of the field css of a component spec (scripts/component-css.mjs, docs/spec/spec-layout.md#css-of-a-component, F2190): what it
// takes, what it refuses with the file and the path, and the schema that states the same form. This test spawns nothing.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";
import { PROPERTIES } from "../../packages/layout/css/style.mjs";
import { cssNames, cssSchema, stylesOf, takeCss } from "../component-css.mjs";
import { repositorySpec, specKindFiles } from "../generate-components.mjs";

const NAMES = cssNames({ chrome: { "bar-h": "24px", "card-share": "74vh" } }, new Set(["u-3"]));
const part = (fields) => ({ name: "one", family: "toast", params: [{ name: "below", kind: "length" }, { name: "open", kind: "flag" }, { name: "text", kind: "text" }], parts: { kind: "row", children: "children" }, look: {}, ...fields });
const refused = (fields, message) => assert.throws(() => takeCss(part(fields), NAMES), (error) => {
  assert.ok(error.message.startsWith("docs/spec/components/toast.json: component one: "), error.message);
  assert.match(error.message, message);
  return true;
});

test("the css of a component, of a part, of its items and of a modifier is taken out of the fields of the writers", () => {
  const read = takeCss(part({ css: { "flex-direction": "column", height: "bar-h", "padding-top": 0, "flex-grow": 1, width: "100%" }, items: { css: { "flex-shrink": 0 } },
    parts: { kind: "row", children: [{ kind: "icon", css: { "margin-left": "u-3" } }] },
    cssParams: [{ name: "placed", kind: "flag" }],
    modifiers: [{ modifier: "open", look: { color: "fg" }, css: { top: { prop: "below" } } }, { modifier: "placed", css: { position: "absolute" } }] }), NAMES);
  for (const key of ["css", "items", "cssParams"]) assert.equal(read[key], undefined);
  assert.deepEqual(read.modifiers, [{ modifier: "open", look: { color: "fg" } }]);
  assert.deepEqual(read.parts, { kind: "row", children: [{ kind: "icon" }] });
  assert.deepEqual(stylesOf(read), { css: { "flex-direction": "column", height: "bar-h", "padding-top": 0, "flex-grow": 1, width: "100%" }, items: { "flex-shrink": 0 },
    parts: { "children[0]": { "margin-left": "u-3" } }, modifiers: [{ prop: "open", css: { top: { prop: "below" } } }, { prop: "placed", css: { position: "absolute" } }] });
});

test("a component without css is left as it is", () => {
  const plain = part({});
  assert.equal(takeCss(plain, NAMES), plain);
  assert.equal(stylesOf(plain), undefined);
});

test("the forms of a value are taken: a prop, a share, a sum and a product", () => {
  const css = { "max-height": { share: "card-share" }, top: { sum: ["bar-h", { times: ["u-3", { prop: "below" }] }], less: ["u-3"] }, "margin-top": { times: ["u-3", 2], negative: true } };
  assert.deepEqual(stylesOf(takeCss(part({ css }), NAMES)).css, css);
});

test("an unknown property, a shorthand, an unknown token and a wrong keyword are refused with the file and the path", () => {
  refused({ css: { colour: "red" } }, /: css\.colour: no property of a style$/);
  refused({ css: { padding: "u-3" } }, /: css\.padding: a shorthand; write padding-top, padding-right, padding-bottom and padding-left$/);
  refused({ css: { gap: "u-3" } }, /: css\.gap: a shorthand; write row-gap and column-gap$/);
  refused({ css: { height: "bar-hh" } }, /: css\.height: "bar-hh" is no keyword of height and no declared length$/);
  refused({ css: { position: "fixed" } }, /: css\.position: "fixed" is no keyword of position/);
  refused({ css: { height: 24 } }, /: css\.height: the number 24 is no token; only 0 stands as a number$/);
  refused({ css: { "border-top-width": "50%" } }, /: css\.border-top-width: takes no percentage$/);
  refused({ css: { position: "bar-h" } }, /: css\.position: "bar-h" is no keyword of position$/);
  refused({ css: {} }, /: css: states nothing$/);
  refused({ items: { css: { gap: 0 } } }, /: items\.css\.gap: a shorthand/);
  refused({ modifiers: [{ modifier: "open", css: { widht: 0 } }] }, /: modifiers\[0\]\.css\.widht: no property of a style$/);
  refused({ parts: { kind: "row", children: [{ kind: "icon", css: { margin: 0 } }] } }, /: parts\.children\[0\]\.css\.margin: a shorthand/);
});

test("a form that the reader does not know is refused", () => {
  refused({ css: { top: { plus: ["u-3"] } } }, /: css\.top: the unknown field plus$/);
  refused({ css: { top: { prop: "below", sum: ["u-3"] } } }, /: css\.top: one of prop, share, sum and times/);
  refused({ css: { top: { prop: "above" } } }, /: css\.top: the prop above is no param of the component$/);
  refused({ css: { top: { prop: "text" } } }, /: css\.top: the prop text is of the kind text, no number$/);
  refused({ css: { top: { share: "none" } } }, /: css\.top: none is no declared share$/);
  refused({ css: { top: { sum: [] } } }, /: css\.top: an empty sum$/);
  refused({ modifiers: [{ modifier: "shown", css: { top: 0 } }] }, /: modifiers\[0\]: shown is no param of the component$/);
  refused({ css: { top: 0 }, cssParams: [{ name: "below", kind: "length" }] }, /: cssParams\[0\]: below is a param of the component already$/);
  refused({ css: { top: 0 }, cssParams: [{ name: "x", kind: "text" }] }, /: cssParams\[0\]: the kind text is none of/);
});

test("place beside css is refused, except on a component that names the reader of its place", () => {
  refused({ css: { top: 0 }, place: { position: "fixed" } }, /: place: stands beside css/);
  refused({ css: { top: 0 }, look: { place: { anchor: "fill" } } }, /: look\.place: stands beside css/);
  refused({ css: { top: 0 }, modifiers: [{ modifier: "open", place: { top: "u-0" } }] }, /: modifiers\[0\]\.place: stands beside css/);
  refused({ css: { top: 0 }, placeFor: "page" , place: { position: "fixed" } }, /: placeFor: "page" is none of view-document and host$/);
  refused({ css: { top: 0 }, placeFor: "view-document" }, /: placeFor: the component has no place$/);
  refused({ placeFor: "host", place: { position: "fixed" } }, /: placeFor: stands only beside css$/);
  const read = takeCss(part({ css: { top: 0 }, placeFor: "view-document", place: { position: "fixed" } }), NAMES);
  assert.deepEqual(read.place, { position: "fixed" });
  assert.equal(read.placeFor, undefined);
});

test("the schema names the properties of style.mjs and the tracked file holds it", () => {
  const schema = cssSchema();
  assert.deepEqual(Object.keys(schema.$defs.css.properties), Object.keys(PROPERTIES));
  assert.equal(schema.$defs.css.additionalProperties, false);
  assert.deepEqual(schema.properties.placeFor.enum, ["view-document", "host"]);
  assert.deepEqual(JSON.parse(readFileSync(new URL("../../docs/spec/component-css.schema.json", import.meta.url), "utf8")), schema);
});

test("the kinds table carries the css of each component that states it as data", () => {
  const components = repositorySpec();
  const table = JSON.parse(specKindFiles(components)["packages/layout/kinds.json"]);
  assert.deepEqual(table.styles.toastLine, stylesOf(components.find(({ name }) => name === "toastLine")));
  assert.equal(table.styles.homeRow, undefined);
  assert.ok(table.styleTokens.includes("layer-chip-min-w"));
  assert.ok(!table.styleTokens.includes("absolute"));
});
