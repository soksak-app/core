// The field css of a component spec (docs/spec/spec-layout.md#css-of-a-component, F2190): its one reader, its JSON schema and its table in
// packages/layout/kinds.json. The properties and their keywords are those of packages/layout/css/style.mjs, the form of the Chrome cases.
// The writers of the hosts read the look of a component and not this field, so takeCss takes it out of the component that they get.
import { PLAIN } from "../packages/layout/css/chrome.mjs";
import { PROPERTIES } from "../packages/layout/css/style.mjs";

const SPEC_DIR = "docs/spec/components";
export const SCHEMA_PATH = "docs/spec/component-css.schema.json";
const STYLES = Symbol("the styles of a component");
/** The kinds of a param whose value is a number that css may read. */
const NUMBERS = Object.freeze(["length", "number", "depth"]);
/** The kinds of a param that only css reads (cssParams): a writer of today gives its host no such param. */
const CSS_PARAM_KINDS = Object.freeze(["length", "number", "flag"]);
/** Who still reads the field place of a component that has css: the kit of the view documents, or the hand code of a host. */
const PLACE_READERS = Object.freeze(["view-document", "host"]);
const SIDES = ["top", "right", "bottom", "left"];
const CORNERS = (name) => SIDES.map((side) => `${name}-${side}`);
const SHORTHANDS = Object.freeze({
  padding: CORNERS("padding"), margin: CORNERS("margin"), inset: SIDES, gap: ["row-gap", "column-gap"], overflow: ["overflow-x", "overflow-y"],
  flex: ["flex-grow", "flex-shrink", "flex-basis"], "flex-flow": ["flex-direction", "flex-wrap"], "border-width": SIDES.map((side) => `border-${side}-width`),
  border: SIDES.map((side) => `border-${side}-width`), "place-items": ["align-items"], "place-content": ["align-content", "justify-content"], "place-self": ["align-self"],
});
const VALUE_FORMS = ["prop", "share", "sum", "times"];
const VALUE_FIELDS = [...VALUE_FORMS, "less", "negative"];
const PERCENT = /^\d+(\.\d+)?%$/;
const list = (words) => (words.length === 1 ? words[0] : `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`);

/** The names that a css value may hold: the chrome metrics of the declaration, the steps of the scale and the border width bw. */
export const cssNames = (declaration, steps) => new Set([...Object.keys(declaration.chrome ?? {}), ...steps, "bw"]);

/** The styles that takeCss took out of a component, {css, items, parts, modifiers}, or undefined for a component that states no css. */
export const stylesOf = (component) => component[STYLES];

/** Takes the css out of a raw component, or returns it as it is when it states none. A finding names the file, the component and the path. */
export function takeCss(component, names) {
  const fail = (path, text) => {
    throw new Error(`${SPEC_DIR}/${component.family}.json: component ${component.name}: ${path}: ${text}`);
  };
  const { css, items, cssParams, placeFor, ...rest } = component;
  // A component that the reader has read already keeps its styles.
  if (rest[STYLES] !== undefined) return component;
  const parts = {};
  const takeParts = (value, path) => {
    if (Array.isArray(value)) return value.map((each, index) => takeParts(each, `${path}[${index}]`));
    if (value === null || typeof value !== "object") return value;
    return Object.fromEntries(Object.entries(value).flatMap(([key, each]) => {
      if (key !== "css") return [[key, takeParts(each, path === "" ? key : `${path}.${key}`)]];
      parts[path] = each;
      return [];
    }));
  };
  const bare = takeParts(component.parts, "");
  const modifiers = component.modifiers ?? [];
  const stated = css !== undefined || items !== undefined || Object.keys(parts).length > 0 || modifiers.some((modifier) => modifier.css !== undefined);
  if (!stated) {
    if (cssParams !== undefined) fail("cssParams", "stands only beside css");
    if (placeFor !== undefined) fail("placeFor", "stands only beside css");
    return component;
  }

  const params = new Map((component.params ?? []).map((param) => [param.name, param]));
  for (const [index, param] of (cssParams ?? []).entries()) {
    const path = `cssParams[${index}]`;
    const unknown = Object.keys(param).find((key) => !["name", "kind"].includes(key));
    if (unknown !== undefined) fail(path, `the unknown field ${unknown}`);
    if (typeof param.name !== "string" || !/^[a-z][A-Za-z0-9]*$/.test(param.name)) fail(path, `${JSON.stringify(param.name)} is no name`);
    if (params.has(param.name)) fail(path, `${param.name} is a param of the component already`);
    if (!CSS_PARAM_KINDS.includes(param.kind)) fail(path, `the kind ${param.kind} is none of ${list(CSS_PARAM_KINDS)}`);
    params.set(param.name, param);
  }
  // A drawn node holds the value of a param under its prop.
  const propOf = (param) => param.prop ?? param.name;
  const checkForm = (path, property, value) => {
    const unknown = Object.keys(value).find((key) => !VALUE_FIELDS.includes(key));
    if (unknown !== undefined) fail(path, `the unknown field ${unknown}`);
    if (VALUE_FORMS.filter((form) => value[form] !== undefined).length !== 1 || (value.less !== undefined && value.sum === undefined) || (value.negative !== undefined && value.times === undefined)) {
      fail(path, `one of ${list(VALUE_FORMS)}, with less beside sum and negative beside times`);
    }
    if (value.negative !== undefined && value.negative !== true) fail(path, "negative is not true");
    if (value.prop !== undefined) {
      const param = params.get(value.prop);
      if (param === undefined) fail(path, `the prop ${value.prop} is no param of the component`);
      if (!NUMBERS.includes(param.kind)) fail(path, `the prop ${value.prop} is of the kind ${param.kind}, no number`);
      return { prop: propOf(param) };
    }
    if (value.share !== undefined) {
      if (!PROPERTIES[property].percent) fail(path, "takes no percentage");
      if (!names.has(value.share)) fail(path, `${value.share} is no declared share`);
      return value;
    }
    const out = { ...value };
    for (const key of ["sum", "less", "times"]) {
      if (value[key] === undefined) continue;
      if (!Array.isArray(value[key]) || value[key].length === 0) fail(path, `an empty ${key}`);
      out[key] = value[key].map((each) => {
        if (typeof each === "number") return each;
        if (typeof each === "string") return names.has(each) ? each : fail(path, `${JSON.stringify(each)} is no declared length`);
        if (each === null || typeof each !== "object" || each.share !== undefined) return fail(path, `${JSON.stringify(each)} is no part of a ${key}`);
        return checkForm(path, property, each);
      });
    }
    return out;
  };
  const checkValue = (path, property, value) => {
    const form = PROPERTIES[property];
    if (typeof value === "number") {
      if (!form.number) fail(path, `${value} is no keyword of ${property}`);
      if (value !== 0 && !PLAIN.includes(property)) fail(path, `the number ${value} is no token; only 0 stands as a number`);
      if (value < 0) fail(path, `${value} is below 0`);
      return value;
    }
    if (typeof value === "string") {
      if (form.words?.includes(value)) return value;
      if (PERCENT.test(value)) return form.percent ? value : fail(path, "takes no percentage");
      const length = form.number === true && !PLAIN.includes(property);
      if (length && names.has(value)) return value;
      return fail(path, `${JSON.stringify(value)} is no keyword of ${property}${length ? " and no declared length" : ""}`);
    }
    if (value === null || typeof value !== "object" || Array.isArray(value)) return fail(path, `${JSON.stringify(value)} is no value`);
    if (!form.number) fail(path, `${property} takes a keyword`);
    return checkForm(path, property, value);
  };
  const check = (path, object) => {
    if (object === null || typeof object !== "object" || Array.isArray(object)) fail(path, "is no object");
    if (Object.keys(object).length === 0) fail(path, "states nothing");
    return Object.fromEntries(Object.entries(object).map(([property, value]) => {
      const at = `${path}.${property}`;
      if (SHORTHANDS[property] !== undefined) fail(at, `a shorthand; write ${list(SHORTHANDS[property])}`);
      if (!Object.hasOwn(PROPERTIES, property)) fail(at, "no property of a style");
      return [property, checkValue(at, property, value)];
    }));
  };

  const styles = {};
  if (css !== undefined) styles.css = check("css", css);
  if (items !== undefined) {
    const unknown = Object.keys(items).find((key) => key !== "css");
    if (unknown !== undefined) fail("items", `the unknown field ${unknown}`);
    styles.items = check("items.css", items.css);
  }
  if (Object.keys(parts).length > 0) styles.parts = Object.fromEntries(Object.entries(parts).map(([path, each]) => [path, check(`parts${path === "" ? "" : "."}${path}.css`, each)]));
  const styled = modifiers.flatMap((modifier, index) => {
    if (modifier.css === undefined) return [];
    const param = params.get(modifier.modifier);
    if (param === undefined) fail(`modifiers[${index}]`, `${modifier.modifier} is no param of the component`);
    return [{ prop: propOf(param), ...(modifier.value === undefined ? {} : { value: modifier.value }), css: check(`modifiers[${index}].css`, modifier.css) }];
  });
  if (styled.length > 0) styles.modifiers = styled;

  const places = [...(component.place === undefined ? [] : ["place"]), ...(component.look?.place === undefined ? [] : ["look.place"]),
    ...modifiers.flatMap((modifier, index) => [...(modifier.place === undefined ? [] : [`modifiers[${index}].place`]), ...(modifier.look?.place === undefined ? [] : [`modifiers[${index}].look.place`])])];
  if (placeFor !== undefined && !PLACE_READERS.includes(placeFor)) fail("placeFor", `${JSON.stringify(placeFor)} is none of ${list(PLACE_READERS)}`);
  if (placeFor === undefined && places.length > 0) fail(places[0], `stands beside css; css states the place, unless placeFor names who still reads it (${list(PLACE_READERS)})`);
  if (placeFor !== undefined && places.length === 0) fail("placeFor", "the component has no place");

  const read = { ...rest, parts: bare, [STYLES]: styles };
  if (component.modifiers !== undefined) {
    // A modifier that states css alone draws nothing in a host of today.
    read.modifiers = modifiers.map(({ css: _, ...modifier }) => modifier).filter((modifier, index) => modifiers[index].css === undefined || Object.keys(modifier).some((key) => !["modifier", "value"].includes(key)));
    if (read.modifiers.length === 0) delete read.modifiers;
  }
  return read;
}

/** The styles of the components that state css, by the name of the component, as packages/layout/kinds.json carries them. */
export const styleTable = (components) => Object.fromEntries(components.filter((component) => stylesOf(component) !== undefined).map((component) => [component.name, stylesOf(component)]));

/** The names of the lengths and shares that a table of styles reads, sorted. */
export function styleTokens(table) {
  const found = new Set();
  const visit = (value) => {
    if (typeof value === "string") found.add(value);
    else if (value !== null && typeof value === "object") for (const key of ["share", "sum", "less", "times"]) [value[key] ?? []].flat().forEach(visit);
  };
  for (const { css = {}, items = {}, parts = {}, modifiers = [] } of Object.values(table)) {
    for (const style of [css, items, ...Object.values(parts), ...modifiers.map((modifier) => modifier.css)]) {
      for (const [property, value] of Object.entries(style)) if (typeof value !== "string" || !(PROPERTIES[property].words?.includes(value) || PERCENT.test(value))) visit(value);
    }
  }
  return [...found].sort();
}

/** The JSON schema of the fields of a component spec that css adds; names and params need the declaration and stand in takeCss alone. */
export function cssSchema() {
  const ref = (name) => ({ $ref: `#/$defs/${name}` });
  const property = ({ number, percent, words }, plain) => {
    const forms = [];
    if (number && plain) forms.push({ type: "number", minimum: 0 });
    if (number && !plain) forms.push({ const: 0 }, ref("name"));
    if (number) forms.push(ref("form"));
    if (percent) forms.push({ type: "string", pattern: PERCENT.source });
    if (words !== undefined) forms.push({ enum: words });
    return forms.length === 1 ? forms[0] : { anyOf: forms };
  };
  return {
    $schema: "https://json-schema.org/draft/2020-12/schema",
    $id: "component-css.schema.json",
    description: "The fields of a component of docs/spec/components that its CSS adds (docs/spec/spec-layout.md#css-of-a-component). Written by scripts/generate-components.mjs; do not edit.",
    type: "object",
    properties: {
      css: ref("css"),
      items: { type: "object", description: "The CSS of each child of the component.", required: ["css"], additionalProperties: false, properties: { css: ref("css") } },
      cssParams: { type: "array", description: "The props that only css reads.", items: { type: "object", required: ["name", "kind"], additionalProperties: false,
        properties: { name: { type: "string", pattern: "^[a-z][A-Za-z0-9]*$" }, kind: { enum: CSS_PARAM_KINDS } } } },
      modifiers: { type: "array", items: { type: "object", properties: { css: ref("css") } } },
      placeFor: { description: "The exception of a component that keeps place beside css: view-document, whose kit does not read css yet, or host, whose hand code still reads place.", enum: PLACE_READERS },
    },
    if: { required: ["css", "place"] },
    then: { required: ["placeFor"] },
    $defs: {
      name: { type: "string", pattern: "^[a-z][a-z0-9-]*$", description: "A chrome metric, a step of the scale or bw." },
      form: {
        type: "object", additionalProperties: false,
        oneOf: VALUE_FORMS.map((form) => ({ required: [form] })),
        dependentRequired: { less: ["sum"], negative: ["times"] },
        properties: { prop: { type: "string" }, share: ref("name"), sum: ref("terms"), less: ref("terms"), times: ref("terms"), negative: { const: true } },
      },
      terms: { type: "array", minItems: 1, items: { anyOf: [{ type: "number" }, ref("name"), ref("form")] } },
      css: { type: "object", minProperties: 1, additionalProperties: false,
        properties: Object.fromEntries(Object.entries(PROPERTIES).map(([name, form]) => [name, property(form, PLAIN.includes(name))])) },
    },
  };
}
