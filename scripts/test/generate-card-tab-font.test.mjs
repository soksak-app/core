// The name of a card tab and its close mark are drawn in the font of card-tab-font in every host, the font that the page reads as
// --card-tab-font-stack for .tab (#F2181, F2177). The r15 measurement found the room tab name 4.1 points wider on mygo and gpuikit,
// the width of the mono font of the font setting: the Go writer measured and drew the tab in s.fontFamily() and the Rust writer drew
// the name in the window font. The test runs the writers on cardTab; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target) => generator.TARGETS.find((entry) => entry.target === target).write;
const cardTab = () => {
  const spec = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/card.json"), "utf8"));
  return generator.readSpec(spec, DECLARATION).find((component) => component.name === "cardTab");
};

test("the Go writer of a card tab measures and draws it in the font of card-tab-font", () => {
  const go = writerOf("mygo")(cardTab());
  assert.match(go, /\tfamily := s\.metrics\.cardTabFont\n/);
  assert.doesNotMatch(go, /family := s\.fontFamily\(\)/);
  assert.match(go, /drawCutText\(c, name, size, m\.lineHeight, family, color, width\)/);
});

test("the Rust writer of a card tab draws and measures its name in the font of card-tab-font", () => {
  const rust = writerOf("gpuikit")(cardTab());
  assert.match(rust, /let font = FontStack::declared\(declarations\(\)\.font_stack\(declarations\(\)\.token\("card-tab-font"\)\)\);/);
  assert.match(rust, /\.stack_font\(&font\)\s*\.text_size\(size\)/);
});
