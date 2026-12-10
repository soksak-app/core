// The vanilla builder of surface specs (docs/spec/plugin-ui.md#authoring): plain functions that return the nodes of a
// surface spec. It holds no state, no lifecycle and no DOM; a plugin's build calls it and writes the result to
// ui/<surface>.json, and the release holds only that JSON. `jsx` maps JSX or TSX to the same calls at build time only.

const isPlain = (value) => value !== null && typeof value === "object" && !Array.isArray(value) && value.kind === undefined;

/** A slot that reads the surface state at the JSON pointer `pointer`. */
export function slot(pointer) {
  if (typeof pointer !== "string" || !pointer.startsWith("/")) throw new Error(`ui builder: slot ${pointer} must be a JSON pointer`);
  return pointer;
}

/** A slot that reads the current row of a list at the JSON pointer `pointer`. */
export function item(pointer) {
  return `item:${slot(pointer)}`;
}

/** A literal text; a text that starts with "/" is written {text} so that it is not read as a slot. */
export function literal(text) {
  return typeof text === "string" && (text.startsWith("/") || text.startsWith("item:/")) ? { text } : text;
}

/** An event slot: the declared command `command` with `params`, whose values may be slots. */
export function command(name, params) {
  if (typeof name !== "string" || name === "") throw new Error("ui builder: an event names a declared command");
  return params === undefined ? { command: name } : { command: name, params };
}

const flat = (children) => children.flat(Infinity).filter((child) => child !== null && child !== undefined && child !== false);

/** A node of kind `kind` with the members `members` (props, expose, press, when ...) and the children `children`. */
export function node(kind, members = {}, children = []) {
  if (typeof kind !== "string" || kind === "") throw new Error("ui builder: a node has a kind");
  const result = { kind, ...members };
  const list = flat(children);
  if (list.length > 0) result.children = list;
  return result;
}

/** A function for the kind `name`: `kind("roomBubble")({text: item("/text")}, {expose: "x"})`. */
export function kind(name) {
  return (props, members = {}, ...children) => node(name, props === undefined ? members : { ...members, props }, children);
}

const container = (name) => (first, ...rest) => (isPlain(first) ? node(name, first, rest) : node(name, {}, [first, ...rest]));

/** A column of children; an optional first argument holds its members. */
export const Column = container("Column");

/** A row of children; an optional first argument holds its members. */
export const Row = container("Row");

/** A list whose rows the service sends as the window of the list `id` (ui.state and ui.rows). */
export function List({ id, item: template, ...members }) {
  if (typeof id !== "string" || !/^[a-z0-9][a-z0-9-]{0,63}$/.test(id)) throw new Error(`ui builder: list id ${id} must match ^[a-z0-9][a-z0-9-]{0,63}$`);
  if (template === undefined) throw new Error(`ui builder: list ${id} has an item`);
  return node("List", { id, ...members, item: template });
}

/** The only choice of a tree: the case of `on` whose name equals the value, else `default`. */
export function Switch({ on, cases, default: otherwise }) {
  const result = node("Switch", { on, cases });
  if (otherwise !== undefined) result.default = otherwise;
  return result;
}

/** A region of the composition placed at the frame of this node. */
export function Region(name) {
  return node("Region", { region: { name } });
}

/** The JSX factory of a build: `<List id="lines" item={...} />` is `List({id: "lines", item})`. */
export function jsx(type, attributes, ...children) {
  // default: an element called without attributes has no members, as h(kind) of the builder reads.
  const members = attributes ?? {};
  if (typeof type === "function") {
    return children.length > 0 ? type({ ...members, children: flat(children) }) : type(members);
  }
  return node(type, members, children);
}
