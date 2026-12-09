// The image of a shown file from the spec (F1987-8.62, docs/spec/debug.md): debugImage of docs/spec/components/debug.json is an image
// part, the generic part kind that shows the picture of its image parameter at most as wide as its container with its edge and corner;
// every workbench draws it in its generated block, named by its label, and the hand image is gone.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const spec = () => JSON.parse(read("docs/spec/components/debug.json")).components;
const inventory = () => JSON.parse(read("docs/spec/component-inventory.json")).parts;
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const image = () => structuredClone(spec().find((each) => each.name === "debugImage"));

test("the spec names the shown image an image part", () => {
  const part = image();
  assert.deepEqual(part.parts, { kind: "image", source: "source", label: "label" });
  assert.equal(part.role, "image");
  assert.deepEqual(part.look, { border: "edge", radius: "r-2" });
  assert.equal(inventory().find((each) => each.name === "debugImage").spec, "debugImage");
});

test("the generator refuses an image without the role image and an image parameter outside an image part", () => {
  const roleless = image();
  roleless.role = null;
  assert.throws(() => readSpec({ components: [roleless] }, DECLARATION), /an image needs the role image/);
  const stray = structuredClone(spec().find((each) => each.name === "debugFileText"));
  stray.params.push({ name: "source", kind: "image" });
  assert.throws(() => readSpec({ components: [stray] }, DECLARATION), /an image parameter needs an image part/);
});

test("the page draws the image from the spec and names it by the path", () => {
  const css = read("packages/workbench/app.css");
  assert.match(css, /generated:begin debugImage[^\n]*\n\.dbg-card__image\{display:block;max-width:var\(--fill\);height:auto;border:var\(--bw\) solid var\(--edge\);border-radius:var\(--r-2\)\}\n/);
  const js = read("packages/workbench/components-debug.js");
  assert.match(js, /export function debugImageElement\(doc, \{ name, label \} = \{\}\) \{\n  const el = doc\.createElement\("img"\);/);
  assert.match(js, /debugImageElement\(document, \{ name: "core\.debug\.image", label: "" \}\)/);
  assert.doesNotMatch(js, /<img class="dbg-card__image"/);
  assert.match(read("packages/workbench/debug-ui.js"), /image\.alt = read\.kind === "image" \? read\.path : "";/);
});

test("mygo draws debugImage with no hand image", () => {
  const go = read("packages/workbench-mygo/src/components_debug.go");
  assert.match(go, /func \(s \*Shell\) debugImage\(c \*ui\.Context, name, label string, source ui\.ImageSource\) \{\n\tui\.Image\([^\n]*\.MaxWidthPercent\(100\)[^\n]*\.Role\(ui\.RoleImage\)\.Label\(label\)\n\}/);
  assert.doesNotMatch(go, /func \(s \*Shell\) drawDebugImage\(/);
  assert.match(read("packages/workbench-mygo/src/debug_screen.go"), /s\.debugImage\(c, "core\.debug\.image", file\.Path, file\.Image\)/);
});

test("gpuikit draws DebugImage with no hand image", () => {
  const rust = read("packages/workbench-gpuikit/src/components_debug.rs");
  assert.match(rust, /pub struct DebugImage \{\n    binder: Rc<Binder>,\n    name: SharedString,\n    label: SharedString,\n    source: Arc<Image>,/);
  assert.match(rust, /pub struct ShownImage\(Arc<Image>\);/);
  assert.doesNotMatch(rust, /pub fn debug_image\(/);
  assert.match(read("packages/workbench-gpuikit/src/screens.rs"), /DebugImage::new\(\s*binder,\s*"core\.debug\.image",/);
});
