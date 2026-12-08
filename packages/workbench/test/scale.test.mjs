// The scale of the workbench: the steps of space, radius, text, line, height, mix and alpha that every component takes its values from,
// derived by fixed rules from the person tokens, the text size and the radius (docs/spec/host-parity.md#the-scale).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declared = () => JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const scaleModule = () => import("../scale.js");

test("the scale gives the steps of space, radius, text, line, mix and alpha at the default text size and radius", async () => {
  const { scaleOf } = await scaleModule();
  assert.deepEqual(scaleOf({ size: 13, radius: 10 }), {
    "u-1": 2, "u-2": 4, "u-3": 6, "u-4": 8, "u-6": 12, "u-8": 16, "u-12": 24, "u-16": 32,
    "r-0": 10, "r-1": 8, "r-2": 6, "r-3": 4, "r-4": 2,
    "size-caption": 10.5, "size-small": 11, "size-control": 12, "size-base": 13, "size-lead": 14, "size-title": 15, "size-heading": 17.5,
    "line-caption": 16, "line-small": 16, "line-control": 18, "line-base": 20, "line-lead": 22, "line-title": 22, "line-heading": 26,
    "mix-1": 8, "mix-2": 15, "mix-3": 25, "mix-4": 40, "mix-5": 55,
    "alpha-1": 0.25, "alpha-2": 0.45, "alpha-3": 0.7,
  });
});

test("the text, line and radius steps follow the text size and the radius, and an inner radius stops at zero", async () => {
  const { scaleOf } = await scaleModule();
  const steps = scaleOf({ size: 16, radius: 4 });
  assert.deepEqual(
    ["caption", "small", "control", "base", "lead", "title", "heading"].map((name) => [steps[`size-${name}`], steps[`line-${name}`]]),
    [[12.5, 20], [13.5, 20], [15, 22], [16, 24], [17.5, 26], [18.5, 28], [22, 32]],
  );
  assert.deepEqual([steps["r-0"], steps["r-1"], steps["r-2"], steps["r-3"], steps["r-4"]], [4, 2, 0, 0, 0]);
  assert.equal(steps["u-4"], 8, "the space steps do not follow the text size");
});

test("a height is the line of a text step and twice a space step", async () => {
  const { scaleOf, heightOf } = await scaleModule();
  const steps = scaleOf({ size: 13, radius: 10 });
  assert.equal(heightOf(steps, "small", "u-2"), 24, "the status bar and a small button");
  assert.equal(heightOf(steps, "base", "u-2"), 28, "a field");
  assert.equal(heightOf(steps, "base", "u-4"), 36, "a settings row");
  assert.throws(() => heightOf(steps, "huge", "u-2"), /huge/);
  assert.throws(() => heightOf(steps, "base", "u-5"), /u-5/);
});

test("workbench.json declares the scale once, and its line ratio is the line height of the chrome metrics", () => {
  const { scale, chrome } = declared();
  assert.deepEqual(Object.keys(scale), ["unit", "space", "inset", "text", "line", "mix", "alpha"]);
  assert.equal(Number(chrome["line-height"]), scale.line);
});
