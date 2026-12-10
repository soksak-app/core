import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

// A frame that holds parts on its sides lays them in the tracks of their sizes, from the spec (F1987-52.03).
test("a card with a sidebar lays the head, the sides, the slot and the foot in the grid of the spec", () => {
  const css = readFileSync(new URL("../../packages/workbench/app.css", import.meta.url), "utf8");
  const block = css.slice(css.indexOf("/* generated:begin cardFrame"), css.indexOf("/* generated:end cardFrame */"));
  assert.match(block, /\.card:has\(> \.card-sidebar\)\{grid-template-columns:var\(--pl,0px\) minmax\(0,1fr\) var\(--pr,0px\);/);
  assert.match(block, /\.card:has\(> \.card-sidebar\) > \.chrome\{grid-column:1 \/ -1\}/);
  assert.match(block, /\.card:has\(> \.card-sidebar\) > \.slot\{grid-row:3;grid-column:2\}/);
  assert.doesNotMatch(css.replace(block, ""), /^\.card:has\(> \.card-sidebar\)/m, "no hand rule lays the grid");
});

// The children of a frame take their width, fill and row from the spec (F1987-52.04).
test("the head and the foot of a card are painted with its fill and the foot stays in the last row", () => {
  const css = readFileSync(new URL("../../packages/workbench/app.css", import.meta.url), "utf8");
  const block = css.slice(css.indexOf("/* generated:begin cardFrame"), css.indexOf("/* generated:end cardFrame */"));
  assert.match(block, /\.card > \*\{min-width:0\}/);
  assert.match(block, /\.card > \.chrome,\.card > \.status\{background:var\(--card\)\}/);
  assert.match(block, /\.card > \.status\{grid-row:-2 \/ -1\}/);
  assert.doesNotMatch(css.replace(block, ""), /^\.card > (\*\{min-width|\.chrome,\.card > \.status\{|\.status\{grid-row)/m, "no hand rule of the children");
});
