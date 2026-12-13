// The styles of the components of regions from the field layout of the component specs (docs/spec/components, F2190), for region-styles.mjs. A
// value is a CSS keyword, a percentage, a plain number, the name of a length of the cases, or a form: {prop} a prop of the node, {share} a
// length name that holds a fraction, {sum, less} and {times, negative} of such values.
import { readFileSync, readdirSync } from "node:fs";
import { PROPERTIES } from "./style.mjs";

const SPEC = new URL("../../../docs/spec/", import.meta.url);
const read = (path) => JSON.parse(readFileSync(new URL(path, SPEC), "utf8"));
const PERCENT = /^\d+(\.\d+)?%$/;
const FORMS = ["prop", "share", "sum", "less", "times", "negative"];

/** The CSS value of a value of layout for the props of a node and the lengths by name; an unknown name, form or prop is refused. */
export function cssValue(property, value, props, lengths) {
  const length = (name) => {
    if (!Object.hasOwn(lengths, name)) throw new Error(`${property}: no case states the length ${name}`);
    return lengths[name];
  };
  const number = (each) => {
    if (typeof each === "number") return each;
    if (typeof each === "string") return length(each);
    const unknown = Object.keys(each).filter((key) => !FORMS.includes(key));
    if (unknown.length > 0) throw new Error(`${property}: the value has the unknown form ${unknown[0]}`);
    if (each.prop !== undefined) {
      if (typeof props[each.prop] !== "number") throw new Error(`${property}: the prop ${each.prop} is no number`);
      return props[each.prop];
    }
    if (each.sum !== undefined) return each.sum.reduce((sum, part) => sum + number(part), 0) - (each.less ?? []).reduce((sum, part) => sum + number(part), 0);
    if (each.times !== undefined) return each.times.reduce((product, part) => product * number(part), each.negative === true ? -1 : 1);
    throw new Error(`${property}: ${JSON.stringify(each)} is no value`);
  };
  if (typeof value === "string" && (PROPERTIES[property]?.words?.includes(value) || PERCENT.test(value))) return value;
  if (value.share !== undefined) return `${length(value.share) * 100}%`;
  return number(value);
}

/**
 * The table STYLES of region-styles.mjs for regions: each component gives its layout, that of each modifier that its props hold, and the layout
 * that its holder gives each child (items). A component of children without layout is refused; a leaf without layout has the styles of every node.
 */
export function specStyles(regions) {
  const lengths = {};
  for (const region of regions) {
    for (const [name, value] of Object.entries(read(`cases/regions/${region}.json`).lengths)) {
      if (lengths[name] !== undefined && lengths[name] !== value) throw new Error(`the cases of ${region} state ${name} ${value}, others ${lengths[name]}`);
      lengths[name] = value;
    }
  }
  const components = new Map(readdirSync(new URL("components/", SPEC)).flatMap((file) => read(`components/${file}`).components ?? []).map((each) => [each.name, each]));
  const styles = (layout, props) => Object.fromEntries(Object.entries(layout ?? {}).map(([property, value]) => {
    if (PROPERTIES[property] === undefined) throw new Error(`${property} is no property of a style`);
    return [property, cssValue(property, value, props, lengths)];
  }));
  const held = ({ modifier, value }, props) => (value === undefined ? Boolean(props[modifier]) : props[modifier] === value);
  return Object.fromEntries([...components].map(([name, component]) => [name, (props = {}, holder = undefined) => {
    if (component.parts.kind === "row" && Array.isArray(component.parts.children) === false && component.layout === undefined) throw new Error(`the component ${name} holds children and states no layout`);
    const modifiers = (component.modifiers ?? []).filter((modifier) => modifier.layout !== undefined && held(modifier, props));
    return Object.assign(styles(component.layout, props), ...modifiers.map(({ layout }) => styles(layout, props)), styles(components.get(holder?.kind)?.items?.layout, {}));
  }]));
}
