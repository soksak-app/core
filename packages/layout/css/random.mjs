// Random trees of CSS styles from a seed (README.md), for the properties that hold for every input of the layout engine, and the reduction of
// an input that fails to the least one that still fails.
//
//   node packages/layout/css/random.mjs <seed> <count>   prints the input of each tree on a line
import { isProgram } from "../../../scripts/program.mjs";

/** A sequence of numbers from 0 to below 1 that the seed alone decides (mulberry32). */
function sequence(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = Math.imul(state ^ (state >>> 15), state | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 2 ** 32;
  };
}

/** count random cases of seed: {name, seat, tree, measure}. The name tells the seed and the place in its sequence. */
export function randomCases(seed, count) {
  const next = sequence(seed);
  const below = (limit) => Math.floor(next() * limit);
  const pick = (values) => values[below(values.length)];
  const chance = (share) => next() < share;
  // Lengths of a quarter of a px, as a frame factor of 1.25 gives them.
  const length = (most) => below(most * 4 + 1) / 4;
  const sized = (most) => (chance(0.25) ? `${below(21) * 5}%` : length(most));
  const tree = (id, depth, measure, seat) => {
    const style = { display: chance(0.04) && id !== "0" ? "none" : "flex", "box-sizing": chance(0.8) ? "border-box" : "content-box", position: chance(0.08) && id !== "0" ? "absolute" : "relative" };
    // The root of a surface takes its seat, or the height of its content in a seat of none (docs/spec/spec-layout.md#the-solver).
    const held = (property) => id === "0" && /^(flex-(grow|shrink|basis)|align-self|margin-|top|right|bottom|left|(min-|max-)?(width|height))/.test(property);
    const maybe = (share, property, value) => {
      const given = chance(share) ? value() : undefined;
      if (given !== undefined && !held(property)) style[property] = given;
    };
    if (id === "0") Object.assign(style, { "box-sizing": "border-box", width: "100%", ...(seat.h === null ? {} : { height: "100%" }) });
    maybe(0.5, "flex-direction", () => pick(["row", "column", "column", "row-reverse", "column-reverse"]));
    maybe(0.2, "flex-wrap", () => pick(["wrap", "wrap", "wrap-reverse"]));
    maybe(0.3, "flex-grow", () => pick([1, 1, 2, 0.5]));
    maybe(0.3, "flex-shrink", () => pick([0, 0, 2]));
    maybe(0.15, "flex-basis", () => sized(120));
    maybe(0.35, "width", () => sized(200));
    maybe(0.35, "height", () => sized(200));
    for (const property of ["min-width", "min-height"]) maybe(0.15, property, () => (chance(0.5) ? 0 : sized(80)));
    for (const property of ["max-width", "max-height"]) maybe(0.1, property, () => sized(160));
    for (const side of ["top", "right", "bottom", "left"]) {
      maybe(0.15, `padding-${side}`, () => length(16));
      maybe(0.1, `margin-${side}`, () => (chance(0.2) ? "auto" : length(16)));
      maybe(0.1, `border-${side}-width`, () => 1 + below(2));
      maybe(style.position === "absolute" ? 0.4 : 0.02, side, () => sized(40));
    }
    for (const property of ["row-gap", "column-gap"]) maybe(0.25, property, () => length(12));
    maybe(0.35, "align-items", () => pick(["flex-start", "center", "flex-end", "stretch", "start", "end"]));
    maybe(0.1, "align-self", () => pick(["flex-start", "center", "flex-end", "stretch"]));
    maybe(0.25, "justify-content", () => pick(["flex-start", "center", "flex-end", "space-between", "space-around", "space-evenly"]));
    maybe(0.1, "align-content", () => pick(["flex-start", "center", "flex-end", "space-between", "stretch"]));
    if (chance(0.08)) style["overflow-x"] = style["overflow-y"] = "hidden";
    else if (chance(0.05)) style["overflow-x"] = style["overflow-y"] = "scroll";
    const children = depth === 0 ? [] : Array.from({ length: below(5) }, (_, index) => tree(`${id}/${index}`, depth - 1, measure, seat));
    if (children.length === 0 && chance(0.8)) {
      const width = length(120);
      measure[id] = chance(0.5) ? [width, length(40)] : [width, length(40), Math.min(width, length(40))];
    }
    return { id, style, ...(children.length > 0 ? { children } : {}) };
  };
  return Array.from({ length: count }, (_, index) => {
    const measure = {};
    const seat = { w: length(800), h: chance(0.2) ? null : length(600) };
    return { name: `seed ${seed} tree ${index}`, seat, tree: tree("0", 1 + below(3), measure, seat), measure };
  });
}

/** Every input that is one step less than each: without one node, without one property, or without the second half of a measure. */
export function less(each) {
  const smaller = [];
  const measured = (tree) => {
    const ids = new Set();
    const visit = (node) => { ids.add(node.id); for (const child of node.children ?? []) visit(child); };
    visit(tree);
    return Object.fromEntries(Object.entries(each.measure).filter(([id]) => ids.has(id)));
  };
  const add = (tree) => smaller.push({ ...each, tree, measure: measured(tree) });
  const visit = (node, put) => {
    const children = node.children ?? [];
    const withChildren = (list) => { const { children: _, ...rest } = node; return list.length > 0 ? { ...rest, children: list } : rest; };
    children.forEach((child, index) => put(withChildren(children.filter((_, at) => at !== index))));
    for (const property of Object.keys(node.style)) {
      // What every node states stays, and so does the size by which the root takes its seat.
      if (["display", "box-sizing", "position"].includes(property) || (node === each.tree && ["width", "height"].includes(property))) continue;
      const { [property]: _, ...style } = node.style;
      put({ ...node, style });
    }
    children.forEach((child, index) => visit(child, (one) => put(withChildren(children.map((held, at) => (at === index ? one : held))))));
  };
  visit(each.tree, add);
  for (const id of Object.keys(each.measure)) {
    const { [id]: size, ...measure } = each.measure;
    smaller.push({ ...each, measure });
    if (size.length === 3) smaller.push({ ...each, measure: { ...measure, [id]: size.slice(0, 2) } });
  }
  return smaller;
}

/** The least input from each that fails still: fails gets a list of inputs and tells, for each, whether it fails. */
export async function reduced(each, fails) {
  let least = each;
  for (;;) {
    const smaller = less(least);
    const at = (await fails(smaller)).indexOf(true);
    if (at === -1) return least;
    least = smaller[at];
  }
}

if (isProgram(import.meta.url)) {
  const [seed, count] = process.argv.slice(2).map(Number);
  if (!Number.isInteger(seed) || !Number.isInteger(count)) throw new Error("usage: random.mjs <seed> <count>");
  for (const { tree, seat, measure } of randomCases(seed, count)) console.log(JSON.stringify({ tree, seat, measure }));
}
