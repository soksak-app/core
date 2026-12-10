// The grid lines of a part in the grid of its holder (F1987-46.3): a card with sidebars places its sides, its status line and its body
// in rows and columns, as `.card-sidebar[data-side=top]{grid-row:2;grid-column:2}` of app.css drew it by hand. The look fields gridRow and
// gridColumn name a line, or a start line and an end line, and a modifier of a choice gives each value its own lines. The page writes
// grid-row and grid-column; mygo and gpuikit seat these parts at the rectangles that their layout gives (drawSidebarCard of mygo, sided
// of gpuikit), so they write no call. The test runs only the writers of scripts/generate-components.mjs on sample components.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

/** A row of a side choice whose look is look and whose modifiers are modifiers. */
const side = (look, modifiers = []) => ({
  name: "sampleSide",
  family: "debug",
  summary: "a sample side",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }, { name: "side", kind: "choice", values: ["left", "top"], default: "left" }],
  parts: { kind: "row", children: "children" },
  look: { direction: "column", ...look },
  states: [],
  modifiers: [{ modifier: "side", value: "top", look: { align: "end" } }, ...modifiers],
  behaviors: [],
  targets: { page: { class: "sample-side" } },
});
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const LINES = [{ modifier: "side", value: "left", look: { gridRow: "2 / -1", gridColumn: "1" } }];

test("the reader takes a line or a start and an end line and refuses another value", () => {
  assert.doesNotThrow(() => read(side({ gridRow: "-2 / -1" })));
  assert.doesNotThrow(() => read(side({}, LINES)));
  assert.throws(() => read(side({ gridRow: "span 2" })), /the look gridRow span 2 is no grid line or start and end line/);
  assert.throws(() => read(side({ gridColumn: 2 })), /the look gridColumn 2 is no grid line or start and end line/);
  assert.throws(() => read(side({}, [{ modifier: "side", value: "left", look: { gridRow: "1 /" } }])), /the modifier side gridRow 1 \/ is no grid line or start and end line/);
});

test("the page writes the grid lines of the look and of a modifier of the choice", () => {
  const css = write("page", "css")(read(side({ gridRow: "-2 / -1" }, LINES))).split("\n");
  assert.match(css[0], /^\.sample-side\{[^}]*grid-row:-2 \/ -1[;}]/);
  assert.ok(css.includes('.sample-side[data-side="left"]{grid-row:2 / -1;grid-column:1}'), css.join("\n"));
});

test("mygo and gpuikit write no call of the grid lines, as their layout seats the part at its rectangle", () => {
  const plain = read(side({}));
  const lined = read(side({ gridRow: "-2 / -1" }, LINES));
  assert.equal(write("mygo", "go")(lined), write("mygo", "go")(plain));
  assert.equal(write("gpuikit", "rust")(lined), write("gpuikit", "rust")(plain));
});
