// A modifier of a plate on a setting of the window (F1987-50.05): the faded stretch of a boundary line follows the setting fullRule, as
// `:root[data-full-rule=over] .sp-rule[data-virtual=true]{z-index:70}` and `:root[data-full-rule=none] ... {display:none}` of app.css drew
// it by hand. A modifier of a flag of a plate takes setting {name, value}, a declared choice of the settings and one of its values, and
// draws the level of LAYERS ruleOver or hidden while the flag is set and the setting has the value. The page writes it under the data of
// the root that the settings set; mygo and gpuikit paint a plate where its caller paints it, at the layer that the setting chooses
// (drawRules and rule_drawn), so they write the same plate as without it. The test runs only the writers of
// scripts/generate-components.mjs on the plate of the spec.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { LAYERS, readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const CARD = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/card.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
// The plate of the spec with only its modifier of the fill, whatever modifiers of a setting the repository gives it.
const bare = () => {
  const component = structuredClone(CARD.components.find((each) => each.name === "planeRule"));
  component.modifiers = component.modifiers.filter((each) => each.setting === undefined);
  return component;
};
const withModifiers = (...modifiers) => ({ ...bare(), modifiers: [...bare().modifiers, ...modifiers] });
const over = { modifier: "virtual", setting: { name: "fullRule", value: "over" }, look: { level: "ruleOver" } };
const none = { modifier: "virtual", setting: { name: "fullRule", value: "none" }, look: { hidden: true } };
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];

test("the level ruleOver of LAYERS stands over the drop preview and under the focus mark", () => {
  assert.equal(LAYERS.ruleOver, 70);
  assert.ok(LAYERS.popup < LAYERS.ruleOver && LAYERS.ruleOver < LAYERS.focus);
});

test("a modifier of a plate takes a setting of a declared choice, and a level or hidden as its look", () => {
  assert.doesNotThrow(() => read(withModifiers(over, none)));
  assert.throws(() => read(withModifiers({ ...over, setting: { name: "nothing", value: "over" } })), /the setting nothing is no choice of the settings/);
  assert.throws(() => read(withModifiers({ ...over, setting: { name: "fullRule", value: "beside" } })), /the setting fullRule has no value beside/);
  assert.throws(() => read(withModifiers({ ...over, look: { level: "nothing" } })), /level nothing is not one of/);
  assert.throws(() => read(withModifiers({ ...none, look: { hidden: false } })), /hidden is not true/);
  // A level or hidden draws only under a setting: the fill is the one look of a plain modifier of a plate.
  assert.throws(() => read(withModifiers({ modifier: "virtual", look: { level: "ruleOver" } })), /level and hidden need a setting/);
});

test("the page writes a modifier of a setting under the data of the root", () => {
  const css = write("page", "css")(read(withModifiers(over, none))).split("\n");
  assert.ok(css.includes(":root[data-full-rule=over] .sp-rule[data-virtual=true]{z-index:70}"), css.join("\n"));
  assert.ok(css.includes(":root[data-full-rule=none] .sp-rule[data-virtual=true]{display:none}"), css.join("\n"));
  assert.ok(!write("page", "css")(read(bare())).includes(":root[data-full-rule"));
});

test("mygo and gpuikit write the same plate with and without the modifiers of a setting", () => {
  assert.equal(write("mygo", "go")(read(withModifiers(over, none))), write("mygo", "go")(read(bare())));
  assert.equal(write("gpuikit", "rust")(read(withModifiers(over, none))), write("gpuikit", "rust")(read(bare())));
});

test("the plate of the spec takes both modifiers and app.css holds their rules only in its block", () => {
  const rule = CARD.components.find((each) => each.name === "planeRule");
  assert.deepEqual(rule.modifiers.filter((each) => each.setting !== undefined), [over, none]);
  const css = readFileSync(join(REPOSITORY, "packages/workbench/app.css"), "utf8");
  for (const text of [":root[data-full-rule=over] .sp-rule[data-virtual=true]{z-index:70}", ":root[data-full-rule=none] .sp-rule[data-virtual=true]{display:none}"]) {
    assert.equal(css.split(text).length, 2, text);
  }
  assert.match(css, /generated:begin planeRule[^]*:root\[data-full-rule=none\] \.sp-rule\[data-virtual=true\]\{display:none\}\n\/\* generated:end planeRule/);
});
