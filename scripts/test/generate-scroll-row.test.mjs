// A row of the look scroll x (F1987-6.53, docs/spec/host-parity.md#components-from-one-spec): the strip of the tabs of a card head scrolls
// horizontally over the tabs that do not fit, shows no scrollbar and takes the room that the head leaves, in each host from one spec.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

/** A scroll row of the family card of no element name, keyed by its card, whose gap is a length parameter of a chrome metric. */
const sampleStrip = (look = {}, params = []) => ({
  name: "sampleStrip",
  family: "card",
  summary: "a sample strip of tabs",
  element: null,
  role: null,
  params: [{ name: "card", kind: "item" }, { name: "gap", kind: "length", default: "card-tabs-gap" }, { name: "place", kind: "scroll" },
    { name: "children", kind: "children" }, ...params],
  parts: { kind: "row", children: "children" },
  look: { align: "center", gap: "gap", scroll: "x", ...look },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-strip" } },
});

test("a scroll row scrolls horizontally with no scrollbar and takes the room of its row in each host", () => {
  const [component] = readOne(sampleStrip());
  // The page gives the gap of the default metric of the parameter, grows, shrinks to no width and hides the scrollbar.
  const css = writerOf("page", 1)(component);
  assert.match(css, /\.sample-strip\{display:flex;align-items:center;gap:var\(--card-tabs-gap\);flex:1 1 auto;min-width:0;align-self:stretch;overflow-x:auto;overflow-y:hidden;scrollbar-width:none\}/);
  assert.match(css, /\.sample-strip::-webkit-scrollbar\{display:none\}/);
  // mygo draws a horizontal scroll keyed by the name and the card, which tracks the place and holds the row of the items at the gap.
  const mygo = writerOf("mygo")(component);
  assert.match(mygo, /func \(s \*Shell\) sampleStrip\(c \*ui\.Context, card string, gap float32, place \*ui\.ScrollState, children func\(\)\) \{/);
  assert.match(mygo, /ui\.ScrollHorizontal\(c\.Key\("sampleStrip-" \+ card\)\)\.Grow\(1\)\.MinWidth\(0\)\.FillHeight\(\)\.Scrollbars\(false\)\.TrackScroll\(place\)\.Children\(func\(\) \{\n\t\tui\.Row\(c\)\.FillHeight\(\)\.AlignItems\(ui\.Center\)\.Gap\(gap\)\.Children\(children\)\n\t\}\)/);
  // gpuikit draws a div of the id of the name and the card that scrolls horizontally and tracks the place.
  const gpuikit = writerOf("gpuikit")(component);
  assert.match(gpuikit, /place: gpui_kit::ScrollHandle,/);
  assert.match(gpuikit, /\.id\(gpui_kit::ElementId::Name\(\n\s+format!\("sampleStrip\/\{\}", self\.card\)\.into\(\),\n\s+\)\)/);
  assert.match(gpuikit, /\.gap\(self\.gap\)/);
  assert.match(gpuikit, /\.flex_grow\(1\.\)\s+\.min_w\(px\(0\.\)\)\s+\.h_full\(\)\s+\.overflow_x_scroll\(\)\s+\.track_scroll\(&self\.place\)/);
});

test("the reader refuses a scroll row that is not one", () => {
  assert.throws(() => readOne(sampleStrip({ scroll: "y" })), /the look scroll y is not x/);
  assert.throws(() => readOne(sampleStrip({ fixed: true })), /a scroll row has no fixed/);
  assert.throws(() => readOne({ ...sampleStrip(), params: sampleStrip().params.filter((param) => param.kind !== "scroll") }), /one scroll parameter/);
  assert.throws(() => readOne({ ...sampleStrip(), params: sampleStrip().params.filter((param) => param.kind !== "item"), look: { align: "center", gap: "gap" } }), /a scroll parameter needs the look scroll/);
  assert.throws(() => readOne({ ...sampleStrip(), params: sampleStrip().params.map((param) => (param.name === "gap" ? { ...param, default: "bw" } : param)) }),
    /no chrome metric as its default/);
});
