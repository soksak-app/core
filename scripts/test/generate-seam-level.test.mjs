// The level of a seam (F1987-46.1): the grab area of a boundary stands over the cards beside it at the level divider of LAYERS, as
// `.sp-divider{z-index:4}` of app.css drew it by hand. A seam is placed by its caller at its rectangle, so it takes a level without a place
// or a stage: the page writes its z-index, mygo its ZIndex on the box of the seam, and gpuikit the constant LEVEL, by which the plane adds
// the siblings in their order. The test runs only the writers of scripts/generate-components.mjs on the seam of the spec.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const CARD = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/card.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
// The seam of the spec without a level, whatever level the repository gives it.
const divider = () => {
  const component = structuredClone(CARD.components.find((each) => each.name === "planeDivider"));
  delete component.look.level;
  return component;
};
const withLook = (look) => ({ ...divider(), look: { ...divider().look, ...look } });
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];

test("a seam takes a level of LAYERS and refuses another level, a place and a stage", () => {
  assert.doesNotThrow(() => read(withLook({ level: "divider" })));
  assert.throws(() => read(withLook({ level: "nothing" })), /the look level nothing is not one of/);
  assert.throws(() => read(withLook({ stage: true })), /the look has the unknown field stage/);
  assert.throws(() => read(withLook({ place: { anchor: "fill" } })), /the look has the unknown field place/);
});

test("the page writes the z-index of the level on the class of the seam", () => {
  const css = write("page", "css")(read(withLook({ level: "divider" }))).split("\n");
  assert.equal(css[0], ".sp-divider{z-index:4}");
  assert.ok(!write("page", "css")(read(divider())).includes("z-index"));
});

test("mygo orders the box of the seam by the ZIndex of its level", () => {
  const go = write("mygo", "go")(read(withLook({ level: "divider" })));
  assert.match(go, /box := ui\.Box\(c\)\.Role\(ui\.RoleSplitter\)\.Absolute\(\)\.Left\(rect\.X\)\.Top\(rect\.Y\)\.Size\(rect\.W, rect\.H\)\.ZIndex\(4\)\.Cursor/);
  assert.doesNotMatch(write("mygo", "go")(read(divider())), /ZIndex/);
});

test("gpuikit gives the seam the constant LEVEL of its level", () => {
  const rust = write("gpuikit", "rust")(read(withLook({ level: "divider" })));
  assert.match(rust, /impl PlaneDivider \{\n {4}\/\/\/ LEVEL is the level of LAYERS of the part: its holder adds the siblings in the order of their LEVEL\.\n {4}pub const LEVEL: u8 = 4;/);
  assert.doesNotMatch(write("gpuikit", "rust")(read(divider())), /LEVEL/);
});
