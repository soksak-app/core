// The root of a spec surface fills the slot of its tab, layer or section in every host (F2177, docs/spec/spec-renderer.md#seats-without-a-view):
// a Column of fill in the tree takes the height that its siblings leave, so the composer of the clubhouse room stands at the bottom of the
// room as the room design v19 draws it (the room-as-tab board, `.rv-lines` flex 1 above `.composer`). Before, gpuikit drew the root as high
// as its content, so the composer stood under the head and the slot was empty below it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const block = (text, name) => {
  const start = text.indexOf(`generated:begin ${name} `);
  assert.notEqual(start, -1, `no generated block ${name}`);
  return text.slice(start, text.indexOf(`generated:end ${name}`, start));
};

test("the root of a spec surface fills its slot on the page, mygo and gpuikit (F2177)", () => {
  const spec = JSON.parse(read("docs/spec/components/card.json")).components.find((each) => each.name === "cardSpecSurface");
  assert.deepEqual(spec.look, { direction: "column", width: "fill", fillHeight: true });
  assert.match(block(read("packages/workbench/app.css"), "cardSpecSurface"), /\.spec-surface\{display:flex;flex-direction:column;width:var\(--fill\);height:var\(--fill\)\}/);
  assert.match(block(read("packages/workbench-mygo/src/components_cards.go"), "cardSpecSurface"), /ui\.Column\(c\)\.FillHeight\(\)\.FillWidth\(\)\.Children\(children\)/);
  assert.match(block(read("packages/workbench-gpuikit/src/components_cards.rs"), "cardSpecSurface"), /\.flex_col\(\)\s*\.h_full\(\)\s*\.w_full\(\)/);
});

// The generic TextArea fills the width of its row on every host (F2177): the composer of the room design v19 draws its input `flex:1` beside
// the send button (Main.dc.html `.composer textarea`, 373 of 447 points), and mygo drew it as wide as its hint (r12: 220 points, the hint
// broken into two lines).
test("the generic TextArea fills the width of its row on the page, mygo and gpuikit (F2177)", () => {
  const spec = JSON.parse(read("docs/spec/components/generic.json")).components.find((each) => each.name === "genericTextArea");
  assert.equal(spec.look.width, "fill");
  assert.match(block(read("packages/workbench/app.css"), "genericTextArea"), /\.spec-textarea\{[^}]*width:var\(--fill\);min-width:0/);
  assert.match(block(read("packages/workbench-mygo/src/components_generic.go"), "genericTextArea"), /\.FillWidth\(\)/);
  assert.match(block(read("packages/workbench-gpuikit/src/components_generic.rs"), "genericTextArea"), /\.w_full\(\)\s*\.min_w_0\(\)/);
});
