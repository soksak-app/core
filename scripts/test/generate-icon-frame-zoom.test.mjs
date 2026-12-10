// The frame zoom of an icon button (F1987-46.4, docs/spec/text-size.md): a button of the frame that no zoomed row holds zooms by the
// frame text factor itself, as the logo of the title bar in .chrome-bar__lead did by the hand rule
// `:root[data-frame-text] .chrome-bar__lead > .brand{zoom:var(--frame-text)}`. A button that a zoomed row holds, as the icon buttons in
// the tools of the title bar, names inherits frame on its page target and writes no zoom. mygo and gpuikit scale the lengths of a part of
// the frame by the factor already, so they write the same.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const MENU = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/menu.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const of = (name) => structuredClone(MENU.components.find((each) => each.name === name));
const read = (component) => readSpec({ components: [component] }, DECLARATION)[0];
const inherited = (component) => ({ ...component, targets: { ...component.targets, page: { ...component.targets.page, inherits: ["frame"], reason: "a zoomed row holds it" } } });

test("an icon button of the frame zooms by the frame text factor on the page", () => {
  const css = write("page", "css")(read(of("chromeBrand"))).split("\n");
  assert.ok(css.includes(":root[data-frame-text] button.brand{zoom:var(--frame-text)}"), css.join("\n"));
});

test("an icon button of the frame that a zoomed row holds inherits the frame and writes no zoom", () => {
  assert.doesNotMatch(write("page", "css")(read(inherited(of("chromeBrand")))), /zoom/);
  for (const name of ["chromeAct", "chromeSwitch", "chromeBell"]) {
    assert.deepEqual(of(name).targets.page.inherits, ["frame"], `${name} stands in the zoomed tools of the title bar`);
    assert.doesNotMatch(write("page", "css")(read(of(name))), /zoom/, name);
  }
});

test("mygo and gpuikit draw the same with and without the inherited frame of the page", () => {
  const brand = read(of("chromeBrand"));
  const held = read(inherited(of("chromeBrand")));
  assert.equal(write("mygo", "go")(held), write("mygo", "go")(brand));
  assert.equal(write("gpuikit", "rust")(held), write("gpuikit", "rust")(brand));
});
