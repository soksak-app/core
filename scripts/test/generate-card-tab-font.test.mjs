// The name of a card tab and its close mark are drawn in the font of card-tab-font in every host, the font that the page reads as
// --card-tab-font-stack for .tab (#F2181, F2177). The r15 measurement found the room tab name 4.1 points wider on mygo and gpuikit,
// the width of the mono font of the font setting: the Go writer measured and drew the tab in s.fontFamily() and the Rust writer drew
// the name in the window font. The test reads the generated blocks of cardTab; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
// The generated block cardTab of a host file, which node scripts/generate-components.mjs writes from docs/spec/components/card.json.
const block = (path) => {
  const text = read(path);
  const start = text.indexOf("generated:begin cardTab ");
  assert.notEqual(start, -1, `${path} holds no generated block cardTab`);
  return text.slice(start, text.indexOf("generated:end cardTab", start));
};

test("the Go writer of a card tab measures and draws it in the font of card-tab-font", () => {
  const go = block("packages/workbench-mygo/src/components_cards.go");
  assert.match(go, /\tfamily := s\.metrics\.cardTabFont\n/);
  assert.doesNotMatch(go, /family := s\.fontFamily\(\)/);
  assert.match(go, /drawCutText\(c, name, size, m\.lineHeight, family, color, width\)/);
});

test("the Rust writer of a card tab draws and measures its name in the font of card-tab-font", () => {
  // rustfmt breaks the lines, so the code is read without its white space and the trailing comma of a broken call.
  const rust = block("packages/workbench-gpuikit/src/components_cards.rs").replace(/\s+/g, "").replaceAll(",)", ")");
  assert.equal(rust.split('letfont=crate::components::FontStack::declared(declarations().font_stack(declarations().token("card-tab-font")));').length - 1, 2,
    "the width and the render of the tab do not both take the font of card-tab-font");
  assert.match(rust, /letrun=crate::components::stack_run\(&font,window,text\.len\(\)\);/);
  assert.match(rust, /\.truncate\(\)\.stack_font\(&font\)\.text_size\(size\)/);
});
