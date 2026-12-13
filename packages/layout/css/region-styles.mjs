// Compares the rects that the cases of the workbench regions state (docs/spec/cases/regions, F2190) with those of Chrome, for the trees of
// docs/spec/regions and the CSS of each component in regions/<group>.mjs. No page component and no engine takes part, so a component that
// no host draws yet is compared too.
//
//   node packages/layout/css/region-styles.mjs [--write] [--drop] [<group>...]
//
// --write writes the trees of styles with the rects of Chrome as cases/regions-<group>.json. --drop leaves each declaration out alone and
// prints how many stated rects then differ; a declaration of 0 is an initial value of CSS or has no case.
import { readFileSync, readdirSync } from "node:fs";
import { chromeVersion, measure } from "./chrome.mjs";
import { writeCases } from "./cases.mjs";
import { isProgram } from "../../../scripts/program.mjs";
import { SpecSurface } from "../../workbench/spec-surface.js";

const SPEC = new URL("../../../docs/spec/", import.meta.url);
const read = (path) => JSON.parse(readFileSync(new URL(path, SPEC), "utf8"));
/** What every node has when its component states nothing else. */
const NODE = Object.freeze({ display: "flex", "box-sizing": "border-box", position: "relative" });
const SEAT = Object.freeze({ width: "100%", height: "100%" });
/** A seat that limits no root, for the size of a root that is placed by it. */
const OPEN = Object.freeze({ w: 4000, h: 4000 });
const OWN = Object.freeze({ "align-self": "flex-start", "flex-shrink": 0 });
/** The properties of the inside of a box. */
const INSIDE = /^(padding-|border-|row-gap$|column-gap$)/;

/** The groups that have a table of styles. */
export const groups = () => readdirSync(new URL("regions/", import.meta.url)).filter((name) => name.endsWith(".mjs")).map((name) => name.slice(0, -".mjs".length)).sort();

/**
 * The tree with the tree of each Region node in its place: a value /x of that tree is the value x of the state that the node gives. The
 * renderer of the page has no Region yet. The row of an inner Each hides the row that a state item:... reads, so /x inside that Each is refused.
 */
export function withRegions(node, tree = (name) => read(`regions/${name}.json`)) {
  if (Array.isArray(node)) return node.map((each) => withRegions(each, tree));
  if (node === null || typeof node !== "object") return node;
  if (node.kind !== "Region") return Object.fromEntries(Object.entries(node).map(([key, value]) => [key, withRegions(value, tree)]));
  const { name, state } = node.props;
  const at = (value, row) => {
    if (typeof value === "string") {
      if (!value.startsWith("/")) return value;
      if (row && state.startsWith("item:")) throw new Error(`the region ${name} reads ${value} of its state inside an Each`);
      return `${state}${value}`;
    }
    if (Array.isArray(value)) return value.map((each) => at(each, row));
    if (value === null || typeof value !== "object") return value;
    return Object.fromEntries(Object.entries(value).map(([key, held]) => [key, at(held, row || (value.kind === "Each" && key === "item"))]));
  };
  const root = withRegions(at(tree(name), false), tree);
  if (node.when !== undefined && root.when !== undefined) throw new Error(`the region ${name} and its place both state when`);
  return { ...root, ...(node.when === undefined ? {} : { when: node.when }) };
}

/** The drawn nodes of the tree of a region in a state. */
function drawn(region, tree, state) {
  const surface = new SpecSurface("core", region, tree);
  const problems = [];
  surface.offer("ui.state", { surface: region, revision: 1, state, lists: {} }, (_reply, error) => { if (error) problems.push(error.message); });
  surface.frame();
  problems.push(...surface.problems());
  if (problems.length > 0) throw new Error(`${region}: ${problems.join("; ")}`);
  return surface.tree();
}

/** The cases of a group as trees of styles: {name, seat, tree, measure}, hand, the stated rects by the paths of the nodes, and kinds. */
export async function groupCases(group) {
  // default: a group may draw no part beside a tree and place no root by its size.
  const { REGIONS, STYLES, PARTS = {}, placed = () => null } = await import(new URL(`regions/${group}.mjs`, import.meta.url));
  const once = REGIONS.flatMap((region) => {
    const tree = withRegions(read(`regions/${region}.json`));
    return read(`cases/regions/${region}.json`).cases.map((each) => {
      const kinds = {};
      const sizes = Object.fromEntries(Object.entries(each.measure).map(([path, [width, height]]) => [path, [width, height, 0]]));
      const place = (size) => placed(region, each.state, size, each.seat);
      const build = (seat, given) => {
        const nodes = drawn(region, tree, each.state).map((node) => styled({ ...node, props: { ...node.props, ...given } }));
        return { name: `${region}: ${each.name}`, seat, tree: { id: "seat", style: { ...NODE, ...SEAT }, ...(nodes.length > 0 ? { children: nodes } : {}) }, measure: sizes };
      };
      const styled = (node, holder, outer) => {
        if (STYLES[node.kind] === undefined) throw new Error(`${group}: the component ${node.kind} has no styles`);
        kinds[node.path] = node.kind;
        const style = { ...NODE, ...STYLES[node.kind](node.props, holder, outer) };
        // A leaf that does not shrink is never cut, so its least width is its width.
        if (style["flex-shrink"] === 0 && sizes[node.path] !== undefined) sizes[node.path][2] = sizes[node.path][0];
        // The size of a leaf is its whole box: the host draws its padding and its border inside it.
        if (node.children.length === 0 && each.measure[node.path] !== undefined) for (const key of Object.keys(style)) if (INSIDE.test(key)) delete style[key];
        const part = PARTS[node.kind];
        if (part !== undefined) sizes[`${node.path}:part`] = [...part.size, part.size[0]];
        const parts = part === undefined ? [] : [{ id: `${node.path}:part`, style: { ...NODE, ...part.style } }];
        // The root of a region takes its seat, unless it stands out of the flow or is placed by its own size.
        if (holder === undefined && style.position !== "absolute") Object.assign(style, place({ w: 0, h: 0 }) === null ? SEAT : OWN);
        const children = [...parts, ...node.children.map((child) => styled(child, node, holder))];
        return { id: node.path, style, ...(children.length > 0 ? { children } : {}) };
      };
      return { ...build(each.seat, {}), hand: each.rects, kinds, build, place };
    });
  });
  // A root that is placed by its size is laid out alone first, in a seat that limits nothing, and then in the box of its place.
  const roots = once.filter(({ place }) => place({ w: 0, h: 0 }) !== null);
  const first = roots.length === 0 ? [] : await measure(roots.map(({ build }) => build(OPEN, {})));
  for (const [index, root] of roots.entries()) {
    if (first[index].error !== undefined) throw new Error(`${root.name}: ${first[index].error}`);
    Object.assign(root, root.build(root.seat, root.place(first[index].rects["0"])));
  }
  return once.map(({ name, seat, tree, measure: held, hand, kinds }) => ({ name, seat, tree, measure: held, hand, kinds }));
}

const bare = ({ name, seat, tree, measure: sizes }) => ({ name, seat, tree, measure: sizes });
const same = (a, b) => (a === null || b === null ? a === b : ["x", "y", "w", "h"].every((key) => a[key] === b[key]));

/** The stated rects of cases that differ from answers, the rects of Chrome: {name, path, hand, chrome}. */
export function apart(cases, answers) {
  return cases.flatMap(({ name, hand }, index) => {
    if (answers[index].error !== undefined) throw new Error(`${name}: ${answers[index].error}`);
    // default: a node that the state does not draw has no box.
    return Object.entries(hand).map(([path, rect]) => ({ name, path, hand: rect, chrome: answers[index].rects[path] ?? null })).filter((entry) => !same(entry.hand, entry.chrome));
  });
}

/** The number of stated rects that differ when a declaration of a component is left out, by "<component> <property>". */
async function dropped(cases) {
  const counts = new Map();
  const runs = [];
  for (const each of cases) {
    const declared = new Set();
    const visit = (node, fn) => { fn(node); for (const child of node.children ?? []) visit(child, fn); };
    visit(each.tree, ({ id, style }) => { if (each.kinds[id] !== undefined) for (const key of Object.keys(style)) if (!(key in NODE)) declared.add(`${each.kinds[id]} ${key}`); });
    for (const drop of declared) {
      counts.set(drop, 0);
      const [kind, key] = drop.split(" ");
      const tree = structuredClone(each.tree);
      visit(tree, ({ id, style }) => { if (each.kinds[id] === kind) delete style[key]; });
      runs.push({ drop, each, tree });
    }
  }
  const answers = await measure(runs.map(({ each, tree }) => ({ ...bare(each), tree })));
  for (const [index, { drop, each }] of runs.entries()) counts.set(drop, counts.get(drop) + apart([each], [answers[index]]).length);
  return counts;
}

if (isProgram(import.meta.url)) {
  const argv = process.argv.slice(2);
  const named = argv.filter((each) => !each.startsWith("--"));
  const text = (rect) => (rect === null ? "no box" : `x ${rect.x} y ${rect.y} w ${rect.w} h ${rect.h}`);
  console.log(await chromeVersion());
  for (const group of named.length > 0 ? named : groups()) {
    const cases = await groupCases(group);
    const different = apart(cases, await measure(cases.map(bare)));
    const stated = cases.reduce((sum, { hand }) => sum + Object.keys(hand).length, 0);
    console.log(`${group}: ${cases.length} cases, ${stated - different.length} of ${stated} stated rects are those of Chrome`);
    for (const { name, path, hand, chrome } of different) console.log(`  ${name} ${path}: stated ${text(hand)}, Chrome ${text(chrome)}`);
    if (different.length > 0) process.exitCode = 1;
    if (argv.includes("--drop")) for (const [drop, count] of await dropped(cases)) console.log(`  without ${drop}: ${count}`);
    if (argv.includes("--write")) {
      await writeCases(`regions-${group}.json`, { summary: `The regions of the group ${group} as trees of styles (region-styles.mjs): the trees of docs/spec/regions in the states of docs/spec/cases/regions, the CSS of regions/${group}.mjs and the rects of Chrome.`,
        source: `docs/spec/regions and packages/layout/css/regions/${group}.mjs` }, cases.map(bare));
    }
  }
}
