// The page replay of the shared cases of the workbench regions (docs/spec/cases/regions, F2190): the renderer of the page resolves the
// region tree of docs/spec/regions against the state of the case, and the layout engine gives each drawn node the rect of the case
// exactly. The boxes of the leaves are given by the case, so the test compares the tree and the placement and no font. This test spawns
// cargo.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";
import { layoutWasm } from "../../../scripts/layout-wasm.mjs";
import { layoutEngine } from "../layout-engine.js";
import { SpecSurface } from "../spec-surface.js";

const SPEC = new URL("../../../docs/spec/", import.meta.url);
const read = (path) => JSON.parse(readFileSync(new URL(path, SPEC), "utf8"));
const engine = await layoutEngine(readFileSync(layoutWasm()));

/** The drawn nodes of the region tree in the state of a case. */
function drawnTree(region, state) {
  const surface = new SpecSurface("core", region, read(`regions/${region}.json`));
  const errors = [];
  surface.offer("ui.state", { surface: region, revision: 1, state, lists: {} }, (_reply, error) => { if (error) errors.push(error.message); });
  surface.frame();
  assert.deepEqual([...errors, ...surface.problems()], []);
  return surface.tree();
}

/** The nodes as the engine takes them: a kind that is a leaf of the engine holds no child. */
const engineNodes = (nodes) => nodes.map(({ kind, path, props, children }) => {
  assert.ok(engine.kinds[kind], `the engine has no kind ${kind}`);
  return { kind, path, props, children: engine.kinds[kind].holder ? engineNodes(children) : [] };
});

const flat = (nodes) => nodes.flatMap((node) => [node, ...flat(node.children)]);

for (const file of readdirSync(new URL("cases/regions/", SPEC)).sort()) {
  const { region, lengths, cases } = read(`cases/regions/${file}`);
  for (const each of cases) {
    test(`region ${region}: ${each.name}: the engine places each node at its rect`, () => {
      const answer = engine.solve({ drawn: engineNodes(drawnTree(region, each.state)), seat: each.seat, lengths, measure: each.measure, heights: each.heights });
      assert.equal(answer.error, undefined);
      assert.deepEqual(answer.ask ?? {}, {}, "the case gives no height of these leaves");
      const rects = Object.fromEntries(Object.keys(each.rects).map((path) => {
        const rect = answer.rects[path];
        return [path, rect === undefined ? null : { x: rect.x, y: rect.y, w: rect.w, h: rect.h }];
      }));
      assert.deepEqual(rects, each.rects);
    });
    test(`region ${region}: ${each.name}: each node names its row`, () => {
      const items = new Map(flat(drawnTree(region, each.state)).map((node) => [node.path, node.item]));
      assert.deepEqual(Object.fromEntries(Object.keys(each.items).map((path) => [path, items.get(path)])), each.items);
    });
  }
}
