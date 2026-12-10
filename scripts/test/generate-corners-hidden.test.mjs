// The look hidden of corners (F1987-50.02): the focus mark of a card is hidden by its hidden attribute while no card has the focus, as
// `.focus-mark[hidden]{display:none}` of app.css drew it by hand. Corners of the look hidden write that rule after their arms on the page;
// mygo and gpuikit paint the corners only while their caller paints them, so they write the same code as without it. The test runs only
// the writers of scripts/generate-components.mjs on the corners of the spec.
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
// The corners of the spec without the look hidden, whatever the repository gives them.
const bare = () => {
  const component = structuredClone(CARD.components.find((each) => each.name === "planeFocusMark"));
  delete component.look.hidden;
  return component;
};
const withLook = (look) => ({ ...bare(), look: { ...bare().look, ...look } });
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];

test("corners take the look hidden true and refuse another value", () => {
  assert.doesNotThrow(() => read(withLook({ hidden: true })));
  assert.throws(() => read(withLook({ hidden: false })), /the look hidden of corners is not true/);
  assert.throws(() => read(withLook({ fill: "focus" })), /unknown field fill/);
});

test("the page hides corners of the look hidden by their hidden attribute", () => {
  const css = write("page", "css")(read(withLook({ hidden: true }))).split("\n");
  assert.equal(css.length, 2);
  assert.equal(css[1], ".focus-mark[hidden]{display:none}");
  assert.ok(!write("page", "css")(read(bare())).includes("[hidden]"));
});

test("mygo and gpuikit write the same corners with and without the look hidden", () => {
  assert.equal(write("mygo", "go")(read(withLook({ hidden: true }))), write("mygo", "go")(read(bare())));
  assert.equal(write("gpuikit", "rust")(read(withLook({ hidden: true }))), write("gpuikit", "rust")(read(bare())));
});

test("the focus mark of the spec takes the look hidden and app.css holds the rule only in its block", () => {
  assert.equal(CARD.components.find((each) => each.name === "planeFocusMark").look.hidden, true);
  const css = readFileSync(join(REPOSITORY, "packages/workbench/app.css"), "utf8");
  assert.equal(css.split(".focus-mark[hidden]{display:none}").length, 2);
  assert.match(css, /generated:begin planeFocusMark[^]*\.focus-mark\[hidden\]\{display:none\}\n\/\* generated:end planeFocusMark/);
});
