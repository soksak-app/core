// Finds random trees (random.mjs) to which the layout engine gives other rects than Chrome, takes each down to its least tree that still
// differs, and writes one case of each kind of tree to cases/found.json, where every later run of the engine meets it.
//
//   node packages/layout/css/find.mjs [--write] [--module <file>] <seed> <count>
//
// Without --module it builds the module of the engine with cargo. A refused input is no difference and stops the run.
import { readFileSync } from "node:fs";
import { layoutWasm } from "../../../scripts/layout-wasm.mjs";
import { caseFiles, readCases, writeCases } from "./cases.mjs";
import { measureFine } from "./chrome.mjs";
import { differences, inputText, wasmSolver } from "./engines.mjs";
import { less, randomCases } from "./random.mjs";
import { STATED } from "./style.mjs";

/** The cases that one page lays out: a page of more takes more memory than it saves starts of Chrome. */
const PAGE = 1000;
const FILE = "found.json";

const argv = process.argv.slice(2);
const module = argv.includes("--module") ? argv[argv.indexOf("--module") + 1] : null;
const [seed, count] = argv.filter((each, index) => !each.startsWith("--") && argv[index - 1] !== "--module").map(Number);
if (!Number.isInteger(seed) || !Number.isInteger(count)) throw new Error("usage: find.mjs [--write] [--module <file>] <seed> <count>");
const solve = await wasmSolver(readFileSync(module ?? layoutWasm()));

/** The differences from Chrome of each case. */
async function apart(cases) {
  const found = [];
  for (let at = 0; at < cases.length; at += PAGE) {
    const page = cases.slice(at, at + PAGE);
    const answers = await measureFine(page);
    for (const [index, each] of page.entries()) {
      const texts = differences(answers[index], solve(inputText(each)));
      if (texts[0]?.startsWith("refused")) throw new Error(`${each.name}: ${texts[0]}`);
      found.push(texts);
    }
  }
  return found;
}

/** The kind of a least tree: the properties that it needs, whatever their values and their nodes. */
function kindOf({ tree, measure }) {
  const kind = new Set();
  const visit = (node, root) => {
    for (const [property, value] of Object.entries(node.style)) {
      // What every node states tells nothing, except a place out of the flow; nor does the size by which the root takes its seat.
      if (STATED.includes(property) && value !== "absolute") continue;
      if (root && ["width", "height"].includes(property)) continue;
      if (typeof value === "number") kind.add(property);
      else kind.add(`${property} ${value.endsWith("%") ? "%" : value}`);
    }
    if (measure[node.id] !== undefined) kind.add("content");
    for (const child of node.children ?? []) visit(child, false);
  };
  visit(tree, true);
  return [...kind].sort().join(", ");
}

const random = randomCases(seed, count);
const first = await apart(random);
let open = random.filter((_, index) => first[index].length > 0);
console.log(`seed ${seed}: ${open.length} of ${count} trees differ from Chrome`);
const least = [];
// All trees take their next step in one page of Chrome.
while (open.length > 0) {
  const steps = open.map(less);
  const found = await apart(steps.flat());
  const next = [];
  let at = 0;
  for (const [index, smaller] of steps.entries()) {
    const step = smaller.find((_, place) => found[at + place].length > 0);
    at += smaller.length;
    if (step === undefined) least.push(open[index]);
    else next.push(step);
  }
  open = next;
}
const kinds = Map.groupBy(least, kindOf);
for (const [kind, cases] of [...kinds].sort((a, b) => b[1].length - a[1].length)) console.log(`${cases.length}: ${kind}`);
console.log(`${kinds.size} kinds`);
if (argv.includes("--write")) {
  const held = caseFiles().includes(FILE) ? readCases(FILE).cases.map(({ rects: _, ...each }) => each) : [];
  const names = new Set(held.map((each) => each.name));
  const known = new Set(held.map(kindOf));
  const added = [...kinds].filter(([kind, [each]]) => !known.has(kind) && !names.has(each.name)).map(([, [each]]) => each);
  await writeCases(FILE, { summary: "Random trees to which the engine gave other rects than Chrome, each taken down to its least tree (find.mjs). The name tells the seed and the place of the tree.", source: "find.mjs" }, [...held, ...added]);
  console.log(`${added.length} cases added to ${held.length}`);
}
