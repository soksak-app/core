// Compares the rects that the cases of the workbench regions state (docs/spec/cases/regions, F2190) with those of Chrome, for the trees of
// docs/spec/regions and the CSS of each component in regions/<group>.mjs. No page component and no engine takes part, so a component that
// no host draws yet is compared too.
//
//   node packages/layout/css/region-styles.mjs [--write] [--drop] [<group>...]
//
// --write writes the trees of styles with the rects of Chrome as cases/regions-<group>.json. --drop leaves each declaration out alone and
// prints how many stated rects then differ; a declaration of 0 is an initial value of CSS or has no case.
//
// The exit code is 1 when a stated rect differs, and 3 when Chrome ended twice without an answer, so nothing was compared.
import { readFileSync, readdirSync } from "node:fs";
import { ChromeStopped, chromeVersion, measure } from "./chrome.mjs";
import { writeCases } from "./cases.mjs";
import { isProgram } from "../../../scripts/program.mjs";
import { SpecSurface } from "../../workbench/spec-surface.js";

const SPEC = new URL("../../../docs/spec/", import.meta.url);
const read = (path) => JSON.parse(readFileSync(new URL(path, SPEC), "utf8"));
/** What every node has when its component states nothing else. */
const NODE = Object.freeze({ display: "flex", "box-sizing": "border-box", position: "relative" });
const SEAT = Object.freeze({ width: "100%", height: "100%" });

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
  const { REGIONS, STYLES } = await import(new URL(`regions/${group}.mjs`, import.meta.url));
  return REGIONS.flatMap((region) => {
    const tree = withRegions(read(`regions/${region}.json`));
    return read(`cases/regions/${region}.json`).cases.map((each) => {
      const kinds = {};
      const sizes = Object.fromEntries(Object.entries(each.measure).map(([path, [width, height]]) => [path, [width, height, 0]]));
      const styled = (node, holder, outer) => {
        if (STYLES[node.kind] === undefined) throw new Error(`${group}: the component ${node.kind} has no styles`);
        kinds[node.path] = node.kind;
        const style = { ...NODE, ...STYLES[node.kind](node.props, holder, outer) };
        // A leaf that does not shrink is never cut, so its least width is its width.
        if (style["flex-shrink"] === 0 && sizes[node.path] !== undefined) sizes[node.path][2] = sizes[node.path][0];
        // The root of a region takes its seat, unless it stands out of the flow.
        if (holder === undefined && style.position !== "absolute") Object.assign(style, SEAT);
        return { id: node.path, style, ...(node.children.length > 0 ? { children: node.children.map((child) => styled(child, node, holder)) } : {}) };
      };
      const nodes = drawn(region, tree, each.state).map((node) => styled(node));
      return { name: `${region}: ${each.name}`, seat: each.seat, tree: { id: "seat", style: { ...NODE, ...SEAT }, ...(nodes.length > 0 ? { children: nodes } : {}) },
        measure: sizes, hand: each.rects, kinds };
    });
  });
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

/** The exit code of a run in which Chrome gave no answer. */
export const STOPPED = 3;

/** The exit code of an error that says nothing about a rect; null for every other error. */
export const exitCodeOf = (error) => (error instanceof ChromeStopped ? STOPPED : null);

async function main() {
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

if (isProgram(import.meta.url)) {
  await main().catch((error) => {
    if (exitCodeOf(error) === null) throw error;
    console.error(error.message);
    process.exitCode = exitCodeOf(error);
  });
}
