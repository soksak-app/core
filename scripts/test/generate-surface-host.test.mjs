// The host of a surface in its slot is a part of the spec (F1987-62.01): a box that fills its slot and clips, which the page creates with the
// surface id and attaches the view to. A holder frame of an identity zooms it by the text factor of the content of the card, as the hand
// rule [data-card-id][data-text-zoom] .surface-module-host did; mygo and gpuikit place the native view at the slot and send it the factor,
// so they draw no element of it. The set of a window sidebar takes the same zoom directly in the frame.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const CARD = JSON.parse(read("docs/spec/components/card.json"));
// The frame of a card without the sidebars it lays, whose component this test does not read.
const frame = (({ sidebars, ...look }) => ({ ...CARD.components.find((each) => each.name === "cardFrame"), look }))(CARD.components.find((each) => each.name === "cardFrame").look);

const host = (holders) => ({ name: "sampleHost", family: "menu", summary: "the host of a sample surface", element: null, role: null,
  params: [{ name: "surface", kind: "text" }], parts: { kind: "host", surface: "surface" }, look: {}, states: [], behaviors: [],
  targets: { page: { class: "sample-host" } }, ...(holders === undefined ? {} : { holders }) });
const css = TARGETS.find((each) => each.target === "page" && each.comment === "css").write;
const page = TARGETS.find((each) => each.target === "page" && each.comment === "js").write;

test("a host fills its slot and clips, and a frame of an identity zooms it by the text factor of its card", () => {
  const [read] = readSpec({ components: [host([{ holder: "cardFrame", look: { zoom: "text" } }]), frame] }, DECLARATION);
  assert.equal(css(read), [
    ".sample-host{position:absolute;inset:0;overflow:hidden}",
    "[data-card-id][data-text-zoom] .sample-host{zoom:var(--text-zoom)}",
  ].join("\n"));
  assert.match(page(read), /export function sampleHostElement\(doc, \{ surface \}\) \{\n  const el = doc\.createElement\("div"\);\n  el\.className = "sample-host";\n  el\.dataset\.surface = surface;\n  return el;\n\}/);
  const [direct] = readSpec({ components: [host([{ holder: "cardFrame", direct: true, look: { zoom: "text" } }]), frame] }, DECLARATION);
  assert.match(css(direct), /^\[data-card-id\]\[data-text-zoom\] > \.sample-host\{zoom:var\(--text-zoom\)\}$/m);
});

test("the reader refuses a zoom of a holder that is no frame of an identity and a zoom that is not text", () => {
  const row = { name: "sampleRow", family: "menu", summary: "a sample row", element: null, role: null, params: [{ name: "children", kind: "children" }],
    parts: { kind: "row", children: "children" }, look: { gap: "u-1" }, states: [], behaviors: [], targets: { page: { class: "sample-row" } } };
  assert.throws(() => readSpec({ components: [host([{ holder: "sampleRow", look: { zoom: "text" } }]), row] }, DECLARATION), /the holder sampleRow zooms no part: it is no frame of an identity/);
  assert.throws(() => readSpec({ components: [host([{ holder: "cardFrame", look: { zoom: "frame" } }]), frame] }, DECLARATION), /the holder cardFrame zoom frame is not text/);
  assert.throws(() => readSpec({ components: [host([{ holder: "cardFrame", look: { color: "fg" } }]), frame] }, DECLARATION), /the holder cardFrame draws over a host only zoom/);
  assert.throws(() => readSpec({ components: [{ ...host(), params: [] }] }, DECLARATION), /a host takes one text parameter, the surface id that its part names/);
});

test("the module host of a surface is surfaceModuleHost of the spec, which the card zooms", () => {
  const spec = JSON.parse(read("docs/spec/components/menu.json")).components.find((each) => each.name === "surfaceModuleHost");
  assert.deepEqual(spec?.holders, [{ holder: "cardFrame", look: { zoom: "text" } }]);
  const sheet = read("packages/workbench/app.css");
  const begin = sheet.indexOf("/* generated:begin surfaceModuleHost");
  const block = sheet.slice(begin, sheet.indexOf("/* generated:end surfaceModuleHost */"));
  assert.ok(begin >= 0, "app.css holds no block surfaceModuleHost");
  assert.match(block, /^\[data-card-id\]\[data-text-zoom\] \.surface-module-host\{zoom:var\(--text-zoom\)\}$/m);
  assert.doesNotMatch(sheet.replace(block, "").replace(/\/\*[\s\S]*?\*\//g, ""), /\.surface-module-host/);
  // The set of a window sidebar is the other content of a card that the card zooms, directly in the frame (sidebarSet).
  const set = JSON.parse(read("docs/spec/components/sidebar.json")).components.find((each) => each.name === "sidebarSet");
  assert.deepEqual(set.holders.filter((each) => each.look.zoom !== undefined), [{ holder: "cardFrame", direct: true, look: { zoom: "text" } }]);
  const setBlock = sheet.slice(sheet.indexOf("/* generated:begin sidebarSet"), sheet.indexOf("/* generated:end sidebarSet */"));
  assert.match(setBlock, /^\[data-card-id\]\[data-text-zoom\] > \.set\{zoom:var\(--text-zoom\)\}$/m);
  // No hand rule outside the two blocks zooms by the text factor; a comment may name it.
  assert.doesNotMatch(sheet.replace(block, "").replace(setBlock, "").replace(/\/\*[\s\S]*?\*\//g, ""), /data-text-zoom/);
  const shell = read("packages/workbench/components-shell.js");
  assert.doesNotMatch(shell, /export function surfaceModuleHost\(/);
  assert.match(shell, /generated:begin surfaceModuleHost/);
  assert.match(read("packages/workbench/surface-modules.js"), /parts\.surfaceModuleHostElement\(document, \{ surface: surface\.surfaceId \}\)/);
});
