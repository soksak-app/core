// Converts the A2UI source of a region (docs/spec/a2ui/<region>.json, docs/spec/spec-renderer.md#regions-of-the-workbench, #F2190) to
// the node tree that the hosts read. It runs at the build, so no host reads A2UI. A pure function of (components, catalog): the schema of
// the catalog gives the role of each property, and no component of a screen is named here but Each and Switch, which draw nothing.
const roleOf = (schema) => schema?.$ref?.split("/").at(-1);
const own = (object, name) => Object.hasOwn(object ?? {}, name);
const TESTS = new Set(["eq", "ne", "in"]);
/** The members of a node that A2UI holds as plain properties of a component. */
const MEMBERS = new Set(["expose", "autoFocus"]);
/** The order of the members of a node, so that the tree does not depend on the order of the properties of the source. */
const ORDER = ["kind", "on", "cases", "default", "props", "children", "expose", "when", "press", "commit", "select", "autoFocus"];

/** The path of a value: an absolute path stays, a relative one is a path of the row. */
const path = (text) => (text.startsWith("/") ? text : text === "" ? "item:" : `item:/${text}`);

function value(v) {
  if (typeof v === "string") return /^(\/|item:)/.test(v) ? { text: v } : v;
  if (Array.isArray(v)) return v.map(value);
  if (v === null || typeof v !== "object") return v;
  if (own(v, "@path")) return path(v["@path"]);
  if (v["@call"] === "format") return { format: v.args.template, values: values(v.args.values) };
  if (v["@call"] === "draft") return { draft: v.args.element };
  if (own(v, "@call")) throw new Error(`the function ${v["@call"]} gives no value`);
  return values(v);
}
const values = (object) => Object.fromEntries(Object.entries(object).map(([name, v]) => [name, value(v)]));

function test(v) {
  const { "@call": call, args } = v;
  if (TESTS.has(call)) return { [call]: [value(args.a), value(args.b)] };
  if (call === "not") return { not: test(args.value) };
  if (call === "empty") return { empty: value(args.value) };
  throw new Error(`a condition calls eq, ne, in, not or empty, not ${call}`);
}

/** The node tree of {components, catalog}; a source that the tree cannot state throws with the id of its component. */
export function regionOf({ components }, catalog) {
  const byId = new Map(components.map((component) => [component.id, component]));
  if (byId.size !== components.length) throw new Error("two components have one id");
  const used = new Set();
  const convert = (id) => {
    const component = byId.get(id);
    if (component === undefined) throw new Error(`no component has the id ${id}`);
    if (used.has(id)) throw new Error(`${id} has two places`);
    used.add(id);
    const schema = catalog.components[component.component]?.properties;
    if (schema === undefined) throw new Error(`${id}: the catalog has no component ${component.component}`);
    try {
      return component.component === "Each" ? each(component) : node(component, schema);
    } catch (error) {
      throw new Error(error.message.startsWith(`${id}:`) ? error.message : `${id}: ${error.message}`);
    }
  };
  const each = ({ children, "@metadata": metadata }) => {
    const key = metadata?.extensions?.soksak_key;
    if (typeof key !== "string") throw new Error("a repeat needs @metadata.extensions.soksak_key");
    return { kind: "Each", props: { items: path(children.path), key: path(key) }, item: convert(children.componentId) };
  };
  const node = (component, schema) => {
    const out = { kind: component.component };
    const props = {};
    const children = [];
    for (const [name, v] of Object.entries(component)) {
      if (name === "id" || name === "component") continue;
      if (!own(schema, name)) throw new Error(`the catalog has no property ${name}`);
      const role = roleOf(schema[name]);
      if (role === "ChildList") children.push(...v.map(convert));
      else if (name === "cases") out.cases = Object.fromEntries(v.map((item) => [item.name, convert(item.child)]));
      else if (name === "otherwise") out.default = convert(v);
      else if (name === "on") out.on = value(v);
      else if (name === "when") out.when = test(v);
      else if (role === "Action") {
        const { name: command, context = {} } = v.event;
        out[name] = { command, params: values(context), ...component[`${name}Options`] };
      } else if (own(schema, name.replace(/Options$/, "")) && name.endsWith("Options")) continue;
      else if (MEMBERS.has(name)) out[name] = v;
      else props[name] = value(v);
    }
    if (Object.keys(props).length > 0) out.props = props;
    if (children.length > 0) out.children = children;
    return Object.fromEntries(ORDER.filter((name) => own(out, name)).map((name) => [name, out[name]]));
  };
  const tree = convert("root");
  const unused = components.filter(({ id }) => !used.has(id)).map(({ id }) => id);
  if (unused.length > 0) throw new Error(`no place for ${unused.join(", ")}`);
  return tree;
}
