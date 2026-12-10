// An icon button of the frame zooms by the frame text factor (F1987-51.02, docs/spec/text-size.md#rendering): the logo of the title
// bar stands in a lead that does not zoom, so its own rule zooms it, as a row of the frame does; a button in a container that zooms
// inherits frame and writes no zoom of its own, so it takes the factor once. mygo and gpuikit draw every frame part at the factor.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
/** The components of menu.json with planeGutter of card.json, the holder of pickerLayer (F1987-60.08). */
const menuWithHolders = (read) => {
  const menu = JSON.parse(read("docs/spec/components/menu.json"));
  const gutter = JSON.parse(read("docs/spec/components/card.json")).components.find((each) => each.name === "planeGutter");
  return { ...menu, components: [...menu.components, gutter] };
};
const MENU = menuWithHolders((path) => readFileSync(join(REPOSITORY, path), "utf8"));
const css = TARGETS.find((each) => each.target === "page" && each.comment === "css").write;
const spec = readSpec({ components: MENU.components }, DECLARATION);
const rules = (name) => css(spec.find((each) => each.name === name)).split("\n");

test("the logo of the title bar zooms by the frame text factor on its own rule", () => {
  assert.ok(rules("chromeBrand").includes(":root[data-frame-text] button.brand{zoom:var(--frame-text)}"), rules("chromeBrand").join("\n"));
});

test("the icon buttons of the zoomed tools inherit frame and write no zoom", () => {
  for (const name of ["chromeAct", "chromeSwitch", "chromeBell"]) {
    assert.deepEqual(MENU.components.find((each) => each.name === name).targets.page.inherits, ["frame"], name);
    assert.ok(!rules(name).some((rule) => rule.includes("zoom")), name);
  }
});
