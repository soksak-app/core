// The cover, a form of a layer placed without the Dialog of gpui_base (F1987-8.69, docs/spec/host-parity.md#components-from-one-spec): a
// layer of cover covers the window by itself and takes every pointer under it, as the cover of gpuikit behind a dialog surface does,
// while a layer of no cover fills the holder that the Dialog of gpui_base places. The page and mygo draw a cover as any layer.
// The test reads the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const readOne = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A layer of the family menu over the window, a cover unless look says otherwise. */
const cover = (look = {}, fields = {}) => ({
  name: "sampleCover",
  family: "menu",
  summary: "a sample cover",
  element: "name",
  role: "group",
  params: [{ name: "name", kind: "element" }, { name: "label", kind: "text" }, { name: "card", kind: "children" }],
  parts: { kind: "row", children: "card", label: "label", placed: true },
  look: { layer: "dialog-layer-z", cover: true, ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-cover" } },
  ...fields,
});

/** The same cover with no element name, which a cover of no focus scope may be. */
const bareCover = (look = {}) =>
  cover(look, { element: null, role: undefined, params: [{ name: "card", kind: "children" }], parts: { kind: "row", children: "card", placed: true } });

test("the reader takes a cover of a layer, of an element name or none, and refuses another cover", () => {
  assert.equal(readOne(cover()).look.cover, true);
  assert.equal(readOne(bareCover()).look.cover, true);
  assert.throws(() => readOne(cover({ cover: "yes" })), /the look cover is not true/);
  assert.throws(() => readOne(cover({ layer: undefined })), /the look cover needs a layer/);
  // A layer of no cover still keeps the modal focus by its element name.
  assert.throws(() => readOne(bareCover({ cover: undefined })), /a layer needs an element name/);
});

test("gpuikit places a cover over the window by itself, which takes the pointer, and a layer of no cover fills its Dialog holder", () => {
  const component = writerOf("gpuikit")(readOne(cover()));
  assert.ok(component.includes('.absolute().top_0().left_0().size_full().occlude()') || /\.absolute\(\)\s*\.top_0\(\)\s*\.left_0\(\)\s*\.size_full\(\)\s*\.occlude\(\)/.test(component),
    `the cover is not placed over the window by itself:\n${component}`);
  const bare = writerOf("gpuikit")(readOne(bareCover()));
  assert.ok(/\.absolute\(\)\s*\.top_0\(\)\s*\.left_0\(\)\s*\.size_full\(\)\s*\.occlude\(\)/.test(bare), `the bare cover is not placed:\n${bare}`);
  const held = writerOf("gpuikit")(readOne(cover({ cover: undefined })));
  assert.ok(held.includes(".size_full()") && !held.includes(".occlude()") && !held.includes(".absolute()"), `a held layer places itself:\n${held}`);
});

test("mygo and the page draw a cover as any layer: the same input and the same rules", () => {
  const strip = (text) => text.replaceAll("sampleCover", "x").replaceAll("sample-cover", "x");
  const goCover = writerOf("mygo")(readOne(cover()));
  const goLayer = writerOf("mygo")(readOne(cover({ cover: undefined })));
  assert.ok(goCover.includes(".KeepAll().Modal()") && goCover.includes(".Absolute().Left(0).Top(0).Right(0).Bottom(0)"), goCover);
  assert.equal(strip(goCover).replace(/\/\/[^\n]*\n/g, ""), strip(goLayer).replace(/\/\/[^\n]*\n/g, ""));
  const pageCover = writerOf("page", 1)(readOne(cover()));
  assert.equal(pageCover, writerOf("page", 1)(readOne(cover({ cover: undefined }))));
  assert.ok(pageCover.includes("position:fixed") && pageCover.includes("inset:0"), pageCover);
  const goBare = writerOf("mygo")(readOne(bareCover()));
  assert.ok(goBare.includes("s.binder.Watched(ui.Row(c))"), `the bare cover is not an overlay root:\n${goBare}`);
});
