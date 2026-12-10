// The level of a plate (F1987-46.5): the drop preview stands over the cards and the dividers of the plane at the level drop of LAYERS, as
// `.plane > .drop{z-index:40}` of app.css drew it by hand. A plate is placed by its caller at its rectangle, so it takes a level without a
// place or a stage: the page writes its z-index, mygo its ZIndex on the box of a named plate, and gpuikit the constant LEVEL. The test runs
// only the writers of scripts/generate-components.mjs on the plate of the spec.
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
// The plate of the spec without a level, whatever level the repository gives it.
const drop = () => {
  const component = structuredClone(CARD.components.find((each) => each.name === "planeDropPreview"));
  delete component.look.level;
  return component;
};
const withLook = (look) => ({ ...drop(), look: { ...drop().look, ...look } });
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];

test("a plate takes a level of LAYERS and refuses another level, a place and a stage", () => {
  assert.doesNotThrow(() => read(withLook({ level: "drop" })));
  assert.throws(() => read(withLook({ level: "nothing" })), /the look level nothing is not one of/);
  assert.throws(() => read(withLook({ stage: true })), /the look has the unknown field stage/);
});

test("the page writes the z-index of the level on the rule of the plate", () => {
  const css = write("page", "css")(read(withLook({ level: "drop" }))).split("\n");
  assert.match(css[0], /^\.drop\{position:absolute;[^}]*;z-index:40\}$/);
  assert.doesNotMatch(write("page", "css")(read(drop())), /z-index/);
});

test("mygo orders the box of a named plate by the ZIndex of its level", () => {
  assert.match(write("mygo", "go")(read(withLook({ level: "drop" }))), /\.Absolute\(\)\.Left\(rect\.X\)\.Top\(rect\.Y\)\.Size\(rect\.W, rect\.H\)\.ZIndex\(40\)\./);
  assert.doesNotMatch(write("mygo", "go")(read(drop())), /ZIndex/);
});

test("gpuikit gives the plate the constant LEVEL of its level", () => {
  assert.match(write("gpuikit", "rust")(read(withLook({ level: "drop" }))), /impl PlaneDropPreview \{\n {4}\/\/\/ LEVEL is the level of LAYERS of the part: its holder adds the siblings in the order of their LEVEL\.\n {4}pub const LEVEL: u8 = 40;/);
  assert.doesNotMatch(write("gpuikit", "rust")(read(drop())), /LEVEL/);
});
