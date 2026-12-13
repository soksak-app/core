// The converter from the A2UI source of a region to the node tree of the hosts (scripts/a2ui-region.mjs, #F2190).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { regionOf } from "../a2ui-region.mjs";

const ref = (name) => ({ $ref: `common_types.json#/$defs/${name}` });
const component = (properties) => ({ type: "object", properties });
const catalog = { components: {
  Column: component({ children: ref("ChildList"), when: ref("DynamicBoolean"), expose: { type: "string" }, gap: ref("DynamicValue") }),
  Text: component({ text: ref("DynamicValue"), when: ref("DynamicBoolean") }),
  Button: component({ label: ref("DynamicValue"), press: ref("Action"), pressOptions: { type: "object" } }),
  Each: component({ children: ref("ChildList") }),
  Switch: component({ on: ref("DynamicValue"), cases: { type: "array" }, otherwise: ref("ComponentId") }),
} };
const convert = (...components) => regionOf({ components }, catalog);

test("values, conditions, repeats, cases and events take the form of the node tree", () => {
  const tree = convert(
    { id: "root", component: "Column", expose: "list", children: ["rows", "state"] },
    { id: "rows", component: "Each", children: { componentId: "row", path: "/rows" }, "@metadata": { extensions: { soksak_key: "id" } } },
    { id: "row", component: "Button", label: { "@path": "name" }, pressOptions: { on: ["Enter"] },
      press: { event: { name: "row.open", context: { id: { "@path": "id" }, text: { "@call": "draft", args: { element: "field" } } } } } },
    { id: "state", component: "Switch", on: { "@path": "/state" }, cases: [{ name: "a", child: "a" }], otherwise: "b" },
    { id: "a", component: "Text", text: "/plain", when: { "@call": "not", args: { value: { "@call": "empty", args: { value: { "@path": "/a" } } } } } },
    { id: "b", component: "Text", text: { "@call": "format", args: { template: "{n}", values: { n: { "@path": "/n" } } } } },
  );
  assert.deepEqual(tree, { kind: "Column", expose: "list", children: [
    { kind: "Each", props: { items: "/rows", key: "item:/id" }, item: { kind: "Button", props: { label: "item:/name" },
      press: { command: "row.open", params: { id: "item:/id", text: { draft: "field" } }, on: ["Enter"] } } },
    { kind: "Switch", on: "/state", cases: { a: { kind: "Text", props: { text: { text: "/plain" } }, when: { not: { empty: "/a" } } } },
      default: { kind: "Text", props: { text: { format: "{n}", values: { n: "/n" } } } } },
  ] });
});

test("a source that the tree cannot state is refused with its component", () => {
  const root = (...children) => ({ id: "root", component: "Column", children });
  assert.throws(() => convert(root("a")), /no component has the id a/);
  assert.throws(() => convert(root("root")), /root has two places/);
  assert.throws(() => convert(root(), { id: "a", component: "Text" }), /no place for a/);
  assert.throws(() => convert(root("a"), { id: "a", component: "Text" }, { id: "a", component: "Text" }), /two components have one id/);
  assert.throws(() => convert(root("a"), { id: "a", component: "Image" }), /a: the catalog has no component Image/);
  assert.throws(() => convert(root("a"), { id: "a", component: "Text", src: "x" }), /a: the catalog has no property src/);
  assert.throws(() => convert(root("a"), { id: "a", component: "Text", text: { "@call": "now", args: {} } }), /a: the function now gives no value/);
  assert.throws(() => convert(root("a"), { id: "a", component: "Text", when: { "@path": "/x" } }), /a: a condition calls/);
  assert.throws(() => convert(root("a"), { id: "a", component: "Each", children: { componentId: "b", path: "/x" } }), /a: a repeat needs/);
});

test("the tree of the accounts does not depend on the order of the components and their properties", () => {
  const read = (name) => JSON.parse(readFileSync(new URL(`../../docs/spec/a2ui/${name}.json`, import.meta.url), "utf8"));
  const { components } = read("settings-accounts").createSurface;
  const turned = components.map((item) => Object.fromEntries(Object.entries(item).reverse())).reverse();
  const tree = regionOf({ components }, read("catalog"));
  assert.deepEqual(regionOf({ components: turned }, read("catalog")), tree);
  assert.deepEqual(JSON.parse(readFileSync(new URL("../../docs/spec/regions/settings-accounts.json", import.meta.url), "utf8")), tree);
});
