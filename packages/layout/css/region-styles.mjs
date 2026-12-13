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
import { caseValue, styleFindings } from "./style.mjs";
import { isProgram } from "../../../scripts/program.mjs";
import { SpecSurface } from "../../workbench/spec-surface.js";

const SPEC = new URL("../../../docs/spec/", import.meta.url);
const read = (path) => JSON.parse(readFileSync(new URL(path, SPEC), "utf8"));
/** What every node has when its component states nothing else. */
const NODE = Object.freeze({ display: "flex", "box-sizing": "border-box", position: "relative" });
const SEAT = Object.freeze({ width: "100%", height: "100%" });

/** The groups that have a table of styles. */
export const groups = () => readdirSync(new URL("regions/", import.meta.url)).filter((name) => name.endsWith(".mjs")).map((name) => name.slice(0, -".mjs".length)).sort();

/** The value of a pointer of a tree ("/a/b", "item:/a", "item:") or of an object of pointers; every other value is itself. */
function valueOf(value, state, row) {
  if (value !== null && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([key, each]) => [key, valueOf(each, state, row)]));
  if (typeof value !== "string" || !/^(item:|\/)/.test(value)) return value;
  const inRow = value.startsWith("item:");
  return value.slice(inRow ? "item:".length : 0).split("/").slice(1).reduce((held, token) => held?.[token.replaceAll("~1", "/").replaceAll("~0", "~")] ?? null, inRow ? row : state);
}

/** The place of the drawn node at path: its node in the tree, the row that it reads and the slot of its holder that takes it. */
function placeOf(tree, path, state) {
  let [node, row, slot] = [tree, null, tree.slot];
  for (const step of path.split("/").slice(1)) {
    const drawsNone = node.kind === "Each" || node.kind === "Switch";
    if (node.kind === "Each") [row, node] = [valueOf(node.props.items, state, row)[Number(step)], node.item];
    else if (node.kind === "Switch") node = node.cases[step] ?? node.default;
    else node = node.children[Number(step)];
    // Each and Switch draw no node, so what they draw takes their slot unless it names its own.
    slot = node.slot ?? (drawsNone ? slot : undefined);
  }
  return { node, row, slot: slot ?? "children" };
}

/** The tree as the renderer of the page takes it, which has no Region and no slot yet: a Region is an empty Row. */
const plain = (node) => {
  if (Array.isArray(node)) return node.map(plain);
  if (node === null || typeof node !== "object") return node;
  if (node.kind === "Region") return { kind: "Row", ...(node.when === undefined ? {} : { when: node.when }) };
  return Object.fromEntries(Object.entries(node).filter(([key, value]) => !(key === "slot" && node.kind !== undefined && typeof value === "string")).map(([key, value]) => [key, plain(value)]));
};

/** The drawn nodes {kind, path, props, slot, children} of the tree of a region in a state, at the path at. A Region gives its tree its state. */
export function drawn(region, state, treeOf = (name) => read(`regions/${name}.json`), at = "0") {
  const tree = treeOf(region);
  const surface = new SpecSurface("core", region, plain(tree));
  const problems = [];
  surface.offer("ui.state", { surface: region, revision: 1, state, lists: {} }, (_reply, error) => { if (error) problems.push(error.message); });
  surface.frame();
  problems.push(...surface.problems());
  if (problems.length > 0) throw new Error(`${region}: ${problems.join("; ")}`);
  const take = (node) => {
    const { node: spec, row, slot } = placeOf(tree, node.path, state);
    const path = `${at}${node.path.slice(1)}`;
    if (spec.kind === "Region") return drawn(spec.props.name, valueOf(spec.props.state ?? null, state, row), treeOf, path).map((each) => ({ ...each, slot }));
    return [{ kind: node.kind, path, props: node.props, slot, children: node.children.flatMap(take) }];
  };
  return surface.tree().flatMap(take);
}

const BOX = /^(padding-|border-)/;
/** The layout with its names of lengths as numbers. A text that is no keyword or percentage of the property is such a name. */
const lengthsIn = (layout, lengths) => Object.fromEntries(Object.entries(layout).map(([property, value]) => {
  if (value?.share !== undefined) return [property, `${lengths[value.share] * 100}%`];
  if (typeof value !== "string" || caseValue(property, value) === value) return [property, value];
  // The form of a case has no grid yet (style.mjs), so a grid is compared with Chrome and not written as a case.
  if (property === "display" && value === "grid") return [property, value];
  if (property === "grid-template-columns") return [property, value.replace(/[a-z][\w-]*(?=,)/g, (name) => (lengths[name] === undefined ? name : `${lengths[name]}px`))];
  if (lengths[value] === undefined) throw new Error(`no case of the group states the length ${value} of ${property}`);
  return [property, lengths[value]];
}));

/** The lengths that the cases of regions state together: a theme gives each name one length. */
function lengthsOf(regions) {
  const held = {};
  for (const region of regions) for (const [name, length] of Object.entries(read(`cases/regions/${region}.json`).lengths ?? {})) {
    if (held[name] !== undefined && held[name] !== length) throw new Error(`${region}: ${name} is ${length} and ${held[name]}`);
    held[name] = length;
  }
  return held;
}

/** The layout that a stated component or part has: its own, then that of each width of the container that it is narrower than. */
const narrowed = ({ layout = {}, below = [] }, lengths, width) => Object.assign({}, layout, ...below.filter((each) => width < lengths[each.width]).map((each) => each.layout));

/**
 * The cases of a group as trees of styles: {name, seat, tree, measure}, hand, the stated rects by the paths of the nodes, and kinds. widths
 * gives the inner width of the holder of a node by case and path, for the layouts of a narrow container; without it none is narrow.
 */
export async function groupCases(group, widths = () => Infinity) {
  const { REGIONS, STYLES } = await import(new URL(`regions/${group}.mjs`, import.meta.url));
  const lengths = lengthsOf(REGIONS);
  return REGIONS.flatMap((region) => {
    const { cases } = read(`cases/regions/${region}.json`);
    return cases.map((each) => {
      const kinds = {};
      const name = `${region}: ${each.name}`;
      const sizes = Object.fromEntries(Object.entries(each.measure).map(([path, [width, height]]) => [path, [width, height, 0]]));
      const box = (id, layout, children) => {
        const style = { ...NODE, ...layout };
        // A measured holder, such as a button around a picture, has the size of its measure.
        if (sizes[id] !== undefined && children.length > 0) {
          const [width, height] = sizes[id];
          delete sizes[id];
          return { id, style: { ...style, width, height }, children };
        }
        if (sizes[id] !== undefined) {
          // A leaf that does not shrink is never cut, so its least width is its width.
          if (style["flex-shrink"] === 0) sizes[id][2] = sizes[id][0];
          // The measure of a leaf is its border box.
          for (const property of Object.keys(style)) if (BOX.test(property)) delete style[property];
          return { id, style };
        }
        return { id, style, ...(children.length > 0 ? { children } : {}) };
      };
      const roots = drawn(region, each.state);
      // The root of a region takes its seat and keeps a height that its component states. Several roots, the rows of an Each, stand under one another in it.
      const rootSize = roots.length === 1 ? SEAT : { width: SEAT.width, "flex-shrink": 0 };
      const styled = (node, holder, outer, index = 0) => {
        const stated = STYLES[node.kind];
        if (stated === undefined) throw new Error(`${group}: the component ${node.kind} has no styles`);
        kinds[node.path] = node.kind;
        const inner = () => node.children.map((child, at) => styled(child, node, holder, at));
        let layout, children;
        if (typeof stated === "function") [layout, children] = [stated(node.props, holder, outer), inner()];
        else {
          const width = widths(name, node.path);
          const own = (stated.modifiers ?? []).filter(({ prop, value = true }) => node.props[prop] === value).map((modifier) => modifier.layout);
          const from = holder === undefined ? undefined : STYLES[holder.kind];
          layout = lengthsIn(Object.assign(narrowed(stated, lengths, width), ...own, index === 0 ? stated.first : {}, index > 0 ? from?.between : {}), lengths);
          const part = (entry) => {
            if (entry.slot !== undefined) return node.children.filter((child) => child.slot === entry.slot).map((child, at) => styled(child, node, holder, at));
            const id = `${node.path}/${entry.key}`;
            const held = (entry.parts ?? []).flatMap(part);
            // A text or an icon without a measure is not drawn in the case.
            return entry.parts === undefined && sizes[id] === undefined ? [] : [box(id, lengthsIn(narrowed(entry, lengths, width), lengths), held)];
          };
          children = stated.parts === undefined ? inner() : stated.parts.flatMap(part);
        }
        if (holder === undefined && (layout.position ?? NODE.position) !== "absolute") layout = { ...layout, ...rootSize, ...(stated.layout?.height === undefined ? {} : { height: layout.height }) };
        return box(node.path, layout, children);
      };
      const nodes = roots.map((node) => styled(node));
      return { name, seat: each.seat, tree: { id: "seat", style: { ...NODE, ...SEAT, ...(roots.length > 1 ? { "flex-direction": "column" } : {}) }, ...(nodes.length > 0 ? { children: nodes } : {}) },
        measure: sizes, hand: each.rects, kinds };
    });
  });
}

/** The cases of a group with the layouts of the narrow containers, and the answers of Chrome: a container has its width before its content. */
export async function measuredCases(group) {
  let cases = await groupCases(group);
  // Each round settles the containers one level further in.
  for (let round = 0; round < 8; round += 1) {
    const answers = await measure(cases.map(bare));
    const widths = new Map();
    for (const [index, { name, tree }] of cases.entries()) {
      const visit = (node, room) => {
        widths.set(`${name} ${node.id}`, room);
        const rect = answers[index].rects?.[node.id];
        const side = (key) => (typeof node.style[key] === "number" ? node.style[key] : 0);
        const taken = ["left", "right"].reduce((sum, at) => sum + side(`padding-${at}`) + side(`border-${at}-width`), 0);
        for (const child of node.children ?? []) visit(child, rect ? rect.w - taken : Infinity);
      };
      visit(tree, Infinity);
    }
    const next = await groupCases(group, (name, path) => widths.get(`${name} ${path}`) ?? Infinity);
    if (JSON.stringify(next) === JSON.stringify(cases)) return { cases, answers };
    cases = next;
  }
  throw new Error(`${group}: the widths of the containers do not settle`);
}

/** What the styles of a tree state against the form of a case, such as a grid. */
const treeFindings = (node) => [...styleFindings(node), ...(node.children ?? []).flatMap(treeFindings)];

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
    const { cases, answers } = await measuredCases(group);
    const different = apart(cases, answers);
    const stated = cases.reduce((sum, { hand }) => sum + Object.keys(hand).length, 0);
    console.log(`${group}: ${cases.length} cases, ${stated - different.length} of ${stated} stated rects are those of Chrome`);
    for (const { name, path, hand, chrome } of different) console.log(`  ${name} ${path}: stated ${text(hand)}, Chrome ${text(chrome)}`);
    if (different.length > 0) process.exitCode = 1;
    if (argv.includes("--drop")) for (const [drop, count] of await dropped(cases)) console.log(`  without ${drop}: ${count}`);
    if (argv.includes("--write")) {
      const written = cases.map(bare).filter((each) => {
        const findings = treeFindings(each.tree);
        if (findings.length > 0) console.log(`  not written, ${each.name}: ${findings[0]}`);
        return findings.length === 0;
      });
      await writeCases(`regions-${group}.json`, { summary: `The regions of the group ${group} as trees of styles (region-styles.mjs): the trees of docs/spec/regions in the states of docs/spec/cases/regions, the CSS of regions/${group}.mjs and the rects of Chrome.`,
        source: `docs/spec/regions and packages/layout/css/regions/${group}.mjs` }, written);
    }
  }
}
