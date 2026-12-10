// A holder floats a row it holds over its items at a level of LAYERS (F1987-60.08): the plane holds the picker card absolute at the level
// popup, as the hand rule .plane > .picker did; mygo and gpuikit draw the picker in the popover layer of the window and pass no flag.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

const row = (name, cls, extra = {}) => ({ name, family: "debug", summary: `a ${name}`, element: null, role: null,
  params: [{ name: "children", kind: "children" }], parts: { kind: "row", children: "children" }, look: { gap: "u-1" }, states: [],
  behaviors: [], targets: { page: { class: cls } }, ...extra });

test("the reader takes a holder level of LAYERS and refuses another", () => {
  const spec = (level) => ({ components: [row("sampleHolder", "sample-holder"), row("sampleHeld", "sample-held", { holders: [{ holder: "sampleHolder", direct: true, look: { level } }] })] });
  assert.doesNotThrow(() => readSpec(spec("popup"), DECLARATION));
  assert.throws(() => readSpec(spec("over"), DECLARATION), /the holder sampleHolder level over is not one of/);
});

test("the plane holds the picker over the cards by the spec", () => {
  const picker = JSON.parse(read("docs/spec/components/menu.json")).components.find((each) => each.name === "pickerLayer");
  assert.deepEqual(picker.holders, [{ holder: "planeGutter", direct: true, look: { level: "popup" } }]);
  const css = read("packages/workbench/app.css");
  const begin = css.indexOf("/* generated:begin pickerLayer");
  const block = css.slice(begin, css.indexOf("/* generated:end pickerLayer */"));
  assert.match(block, /^\.plane > \.picker\{position:absolute;z-index:41\}$/m);
  assert.doesNotMatch(css.replace(block, ""), /\.plane > \.picker/);
});
