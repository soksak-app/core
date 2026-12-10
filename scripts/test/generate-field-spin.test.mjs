// The spin buttons of a number field (F1987-55.01, docs/spec/host-parity.md#components-from-one-spec): a field of the type number takes the
// look spin none, which hides the arrows that the browser draws inside an input of the type number. The page writes the two pseudo elements
// of the input without a margin and without their appearance; mygo and gpuikit draw no arrows in a field, so they write nothing for it.
// The test reads the spec and runs the writers only.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const CONTROLS = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/controls.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const field = (name, spin) => {
  const raw = structuredClone(CONTROLS.components.find((each) => each.name === name));
  if (spin === undefined) delete raw.look.spin;
  else raw.look.spin = spin;
  return raw;
};
const read = (raw) => readSpec({ components: [raw] }, DECLARATION)[0];

test("the reader takes the look spin none of a number field and refuses another value or another field", () => {
  assert.doesNotThrow(() => read(field("controlsSliderValue", "none")));
  assert.throws(() => read(field("controlsSliderValue", "shown")), /the look spin shown is not none/);
  const text = field("controlsSliderValue", "none");
  text.parts.type = "text";
  text.role = "textbox";
  assert.throws(() => read(text), /the look spin needs a field of the type number/);
});

test("the number fields of the spec hide their spin buttons", () => {
  for (const name of ["controlsSliderValue", "controlsStepValue"]) {
    assert.equal(CONTROLS.components.find((each) => each.name === name).look.spin, "none", name);
  }
});

test("the page hides the two spin buttons of the input, and a field of no spin writes none", () => {
  const css = write("page", "css")(read(field("controlsSliderValue", "none"))).split("\n");
  assert.ok(css.includes("input.set-num-box::-webkit-inner-spin-button,input.set-num-box::-webkit-outer-spin-button{margin:0;-webkit-appearance:none}"), css.join("\n"));
  assert.ok(!write("page", "css")(read(field("controlsSliderValue", undefined))).includes("spin-button"));
});

test("mygo and gpuikit write the same field for a look spin none, since they draw no spin buttons", () => {
  for (const [target, comment] of [["mygo", "go"], ["gpuikit", "rust"]]) {
    assert.equal(write(target, comment)(read(field("controlsSliderValue", "none"))), write(target, comment)(read(field("controlsSliderValue", undefined))), target);
  }
});
