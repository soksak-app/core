// Compares the rects of the card grid (packages/soksak) with those of Chrome for the styles of grid-css.mjs, on random slicing trees:
//   node packages/placement/css/compare.mjs [--seed <n>] [--count <n>] [--show <n>] [--write <file>]
// A tree is named by the seed and its number, so a run gives the same trees again. --show prints the first trees that differ. Chrome
// rounds each length to 1/64 of a point, so rects are equal within 0.25 points. --write records the trees with room and the rects of
// Chrome as cases of packages/placement (docs/spec/cases/placement/card-grid-chrome.json), with the lines of the library.
// --crate compares the library with the native crate instead of Chrome and counts the trees whose answer the crate changes.
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { cargoCommand } from "@soksak/window-check/cargo.mjs";
import { Soksak } from "../../soksak/dist/index.js";
import { measure } from "../../layout/css/chrome.mjs";
import { gridStyles } from "./grid-css.mjs";

const { values } = parseArgs({ options: { seed: { type: "string", default: "7" }, count: { type: "string", default: "300" }, show: { type: "string", default: "0" }, write: { type: "string" }, crate: { type: "boolean", default: false } } });
const [seed, count, show] = [values.seed, values.count, values.show].map(Number);
const LEAST = { width: 126, height: 96 };
const HEAD = 28;
const GRAB = 11;
const NEAR = 0.25;
const KINDS = { shares: {}, "px sizes": { px: true }, "group cards": { boxes: true }, "px sizes and group cards": { px: true, boxes: true } };

/** A stream of numbers from 0 to 1 of a seed (mulberry32). */
function stream(from) {
  let state = from >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = Math.imul(state ^ (state >>> 15), state | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** A random slicing tree of depth 3 with a cut at its root. */
function randomTree(random, { px = false, boxes = false }) {
  let cards = 0, cuts = 0, groups = 0;
  const node = (depth, axis, inBox) => {
    if (depth === 0 || (depth < 3 && random() < 0.25)) return { card: `c${(cards += 1)}` };
    const parts = Array.from({ length: 2 + Math.floor(random() * 2) }, () => 0.5 + random());
    const sum = parts.reduce((all, part) => all + part, 0);
    const own = `k${(cuts += 1)}`;
    const across = axis === "x" ? "y" : "x";
    return { id: own, cut: axis, kids: parts.map((part) => {
      let kid = node(depth - 1, across, inBox);
      if (boxes && !inBox && kid.card !== undefined && random() < 0.35) kid = { box: `b${(groups += 1)}`, inner: node(1, random() < 0.5 ? "x" : "y", true) };
      if (px && kid.card !== undefined && random() < 0.25) {
        kid[axis === "x" ? "width" : "height"] = 100 + Math.floor(random() * 100);
        if (random() < 0.5) kid.fixed = true;
      }
      return { share: part / sum, node: kid };
    }) };
  };
  return node(3, random() < 0.5 ? "x" : "y", false);
}

const boxesOf = (node) => (node.card !== undefined ? [] : node.box !== undefined ? [node.box, ...boxesOf(node.inner)] : node.kids.flatMap((kid) => boxesOf(kid.node)));
const bare = (node) => (node.card !== undefined ? { ...node } : node.box !== undefined ? { box: node.box, inner: bare(node.inner) } : { cut: node.cut, kids: node.kids.map((kid) => ({ share: kid.share, node: bare(kid.node) })) });

const entries = [];
for (const gap of [1, 12]) for (const plane of [{ w: 1600, h: 1000 }, { w: 900, h: 600 }, { w: 200, h: 150 }]) for (const [kind, options] of Object.entries(KINDS)) {
  for (let number = 0; number < count; number += 1) {
    const tree = randomTree(stream(seed * 1_000_003 + number), options);
    const heads = Object.fromEntries(boxesOf(tree).map((box) => [box, HEAD + gap]));
    const grid = new Soksak({ root: bare(tree) }, { gap, minWidth: LEAST.width, minHeight: LEAST.height, grabSize: GRAB });
    grid.setHeads(heads);
    grid.resize(plane.w, plane.h);
    const want = Object.fromEntries([...grid.rects()].map(([id, rect]) => { const above = grid.headsAbove(id); return [id, { x: rect.x, y: rect.y + above, w: rect.w, h: rect.h - above }]; }));
    // A cut whose room does not hold its costs is laid by its shares alone, which no style states; the library keeps no record of it, so
    // the tree is laid once more with the corridor that it ended with.
    const unit = { ...grid.unit };
    const crowded = Object.values(grid.lay(unit, true)).includes(true);
    entries.push({ name: `${seed}/${number}`, kind, gap, plane, tree, want, crowded, whole: !crowded && unit.x === gap && unit.y === gap, heads, lines: { rules: grid.rules(), dividers: grid.dividers() }, styles: gridStyles(tree, { u: gap, heads, least: LEAST }) });
  }
}
if (values.crate) {
  const requests = entries.map((entry) => JSON.stringify({ run: "sizes", tree: bare(entry.tree), width: entry.plane.w, height: entry.plane.h, gap: entry.gap, least: LEAST, heads: entry.heads, frames: "corridor" }));
  const answers = execFileSync(cargoCommand(), ["run", "--release", "--locked", "-q", "-p", "soksak-placement", "--example", "placement_answer"], { input: `${requests.join("\n")}\n`, encoding: "utf8", maxBuffer: 1 << 28 }).trimEnd().split("\n").map((text) => JSON.parse(text));
  const counts = new Map();
  let printed = 0;
  entries.forEach((entry, index) => {
    const plan = answers[index];
    if (plan.error !== undefined) throw new Error(`${entry.name}: ${plan.error}`);
    const rects = { ...Object.fromEntries(plan.cards.map((card) => [card.id, card])), ...plan.boxes };
    const off = Math.max(...Object.entries(entry.want).flatMap(([id, rect]) => ["x", "y", "w", "h"].map((side) => Math.abs(rect[side] - rects[id][side]))));
    const key = `${entry.plane.w}x${entry.plane.h} gap ${entry.gap} ${entry.kind}`;
    const count = counts.get(key) ?? counts.set(key, { trees: 0, changed: 0, whole: 0, worst: 0 }).get(key);
    count.trees += 1;
    count.worst = Math.max(count.worst, off);
    if (off > 1e-6) { count.changed += 1; if (entry.whole) count.whole += 1; }
    if (off > 1e-6 && printed < show) { printed += 1; console.log(`${key} tree ${entry.name}, corridor ${plan.corridor}: ${requests[index]}\n  library ${JSON.stringify(entry.want)}\n  crate ${JSON.stringify(rects)}`); }
  });
  console.log("trees | changed | changed with room for every cut | largest difference");
  for (const [key, count] of counts) console.log(`${key}: ${count.trees} | ${count.changed} | ${count.whole} | ${count.worst.toFixed(2)}`);
  process.exit(0);
}
const drawn = await measure(entries.map((entry, index) => ({ name: String(index), seat: entry.plane, tree: entry.styles })));
const lines = new Map();
let shown = 0;
entries.forEach((entry, index) => {
  if (drawn[index].error !== undefined) throw new Error(`${entry.name}: ${drawn[index].error}`);
  const off = Object.entries(entry.want).map(([id, rect]) => [id, Math.max(...["x", "y", "w", "h"].map((side) => Math.abs(rect[side] - drawn[index].rects[id][side])))]).sort((a, b) => b[1] - a[1])[0];
  const key = `${entry.kind.padEnd(24)} ${entry.plane.w}x${entry.plane.h} gap ${entry.gap}`;
  const line = lines.get(key) ?? lines.set(key, { trees: 0, crowded: 0, whole: 0, off: 0, offWhole: 0, worst: 0, worstWhole: 0 }).get(key);
  line.trees += 1;
  if (entry.crowded) line.crowded += 1;
  line.worst = Math.max(line.worst, off[1]);
  if (entry.whole) { line.whole += 1; line.worstWhole = Math.max(line.worstWhole, off[1]); }
  if (off[1] > NEAR) {
    line.off += 1;
    if (entry.whole) line.offWhole += 1;
    if (entry.whole && shown < show) {
      shown += 1;
      console.log(`${key} tree ${entry.name}: ${off[0]} wants ${JSON.stringify(entry.want[off[0]])} and has ${JSON.stringify(drawn[index].rects[off[0]])}\n  ${JSON.stringify(bare(entry.tree))}`);
    }
  }
});
console.log("trees | a cut over its room | with room and the full gap | differ | differ with room | largest difference | with room");
for (const [key, line] of lines) console.log(`${key}: ${line.trees} | ${line.crowded} | ${line.whole} | ${line.off} | ${line.offWhole} | ${line.worst.toFixed(2)} | ${line.worstWhole.toFixed(2)}`);

if (values.write !== undefined) {
  // Whole points of Chrome are kept to its 1/64; the lines are those of the library, to a billionth.
  const round = (value) => JSON.parse(JSON.stringify(value, (key, part) => (typeof part === "number" ? Number(part.toFixed(9)) : part)));
  const cases = entries.flatMap((entry, index) => {
    if (!entry.whole) return [];
    const names = new Set([...Object.keys(entry.want), ...Object.keys(entry.heads)]);
    return [round({ name: `${entry.kind}, ${entry.plane.w} x ${entry.plane.h}, gap ${entry.gap}, tree ${entry.name}`,
      input: { tree: bare(entry.tree), width: entry.plane.w, height: entry.plane.h, gap: entry.gap, least: LEAST, heads: entry.heads, frames: "corridor" },
      corridor: [entry.gap, entry.gap], rects: Object.fromEntries(Object.entries(drawn[index].rects).filter(([id]) => names.has(id))), grab: GRAB, lines: entry.lines })];
  });
  const description = `Random card grids of seed ${seed} in which every cut has room. The rects are those of Chrome for the styles of packages/placement/css/grid-css.mjs, equal within ${NEAR} points; the lines are those of packages/soksak. Written by packages/placement/css/compare.mjs.`;
  writeFileSync(values.write, `{"description":${JSON.stringify(description)},"near":${NEAR},"cases":[\n${cases.map((each) => JSON.stringify(each)).join(",\n")}\n]}\n`);
  console.log(`${cases.length} cases in ${values.write}`);
}
