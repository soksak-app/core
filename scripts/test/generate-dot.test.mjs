// The dot of the components spec (F1987-6.8, docs/spec/host-parity.md#components-from-one-spec): a round mark of state of one diameter,
// a space step, filled with a theme token, a color parameter or a tone parameter, whose values each name a theme token.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

/** A dot of the family status in the color of the state of a member: rail while it works, warn while it waits, edge otherwise. */
const stateDot = (change = {}) => ({
  name: "sampleDot",
  family: "status",
  summary: "a sample state dot",
  element: null,
  role: null,
  params: [{ name: "state", kind: "tone", tones: { work: "rail", wait: "warn" }, default: "edge" }],
  parts: { kind: "dot" },
  look: { diameter: "u-3", fill: "state" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-dot" } },
  ...change,
});

test("the reader takes a dot of a diameter step filled with a token or a tone, and refuses the rest", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(read(stateDot()).length, 1);
  assert.equal(read(stateDot({ params: [], look: { diameter: "u-3", fill: "ok" } })).length, 1);
  for (const [component, refusal] of [
    [stateDot({ look: { diameter: "set-dot", fill: "state" } }), /the look diameter set-dot is no step u- of the scale/],
    [stateDot({ look: { diameter: "r-3", fill: "state" } }), /the look diameter r-3 is no step u- of the scale/],
    [stateDot({ look: { diameter: "u-3", fill: "state", width: "w-1" } }), /the look has the unknown field width/],
    [stateDot({ element: "name", params: [{ name: "name", kind: "element" }, ...stateDot().params] }), /a dot is no element/],
    [stateDot({ params: [{ name: "state", kind: "tone", tones: { work: "railway" }, default: "edge" }] }), /the tone work of state is railway, which is no theme token/],
    [stateDot({ params: [{ name: "state", kind: "tone", tones: { work: "rail" }, default: "edges" }] }), /the parameter state defaults to edges, which is no theme token/],
    [stateDot({ params: [{ name: "state", kind: "tone", tones: { work: "rail" } }] }), /the tone parameter state has no default/],
    [stateDot({ params: [{ name: "state", kind: "tone", tones: {}, default: "edge" }] }), /the tone parameter state names no tones/],
    [stateDot({ look: { diameter: "u-3", fill: "ok" } }), /the tone parameter state is read by no fill/],
    [stateDot({ look: { diameter: "u-3", fill: "tone" } }), /color tone is no color parameter and no theme token/],
    [stateDot({ states: [{ state: "hover", look: { color: "fg" } }] }), /a dot has no state/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
});
