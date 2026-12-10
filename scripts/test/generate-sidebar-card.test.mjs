// The body of a card sidebar (F1987-42.16, docs/spec/example-model.md#example-model) is the generated sidebarCard on every host: a column
// on the card color that clips its set and its grip, with a line of the border width in edge on the inner edge of its side, the right
// edge of a left side, the left edge of a right side, the bottom edge of a top side and the top edge of a bottom side. Its place is the
// layout of each host, which the part does not hold. The test reads the spec and runs the writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const SIDEBAR = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/sidebar.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const card = () => readSpec({ components: [SIDEBAR.components.find((each) => each.name === "sidebarCard")] }, DECLARATION)[0];

test("the sidebar card is a clipped column on the card color with its line on the inner edge of its side", () => {
  const component = card();
  assert.equal(component.look.background, "card");
  assert.equal(component.look.clip, true);
  assert.deepEqual(component.look.border, { sides: ["right"], color: "edge" });
  assert.deepEqual(component.modifiers.map((each) => [each.value, each.look.sides]), [["right", ["left"]], ["top", ["bottom"]], ["bottom", ["top"]], ["left", undefined]]);
  // Each side stands in its track of the grid of the card, the rows and columns that cardFrame draws with a sidebar (F1987-52.01).
  assert.deepEqual(Object.fromEntries(component.modifiers.map((each) => [each.value, each.look.gridArea])), { right: [2, -1, 3, 4], top: [2, 3, 2, 3], bottom: [4, 5, 2, 3], left: [2, -1, 1, 2] });
  assert.equal(component.look.place, undefined, "the part holds no place");
});

test("every host draws the line of the side on its inner edge", () => {
  const component = card();
  const css = writerOf("page", 1)(component);
  assert.match(css, /\.card-sidebar\{[^}]*overflow:hidden[^}]*\}/);
  assert.match(css, /\.card-sidebar\[data-side="top"\]\{border-width:0 0 var\(--bw\) 0/);
  assert.match(css, /\.card-sidebar\[data-side="left"\]\{grid-row:2 \/ -1;grid-column:1\}/);
  const go = writerOf("mygo")(component);
  assert.match(go, /func \(s \*Shell\) sidebarCard\(c \*ui\.Context, children func\(\), side string\) ui\.Element \{/);
  const rust = writerOf("gpuikit")(component);
  assert.match(rust, /pub struct SidebarCard \{/);
});
