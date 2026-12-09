// Icon parts (F1987-7.87, F1987-12): an icon part draws a declared icon and names nothing. Its icon is fixed by its look, or chosen from
// a table of the spec by the value of a choice parameter, as the mark of a notice draws notice-<kind>. The table is the same on every
// host, so each host reads it from the spec; a modifier of the choice colors the icon.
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
const KINDS = ["success", "info", "warning", "error", "progress"];

/** A mark whose icon is chosen by its kind from the table notice-<kind>, in the rail and in the token of its kind. */
const mark = (change = {}) => ({
  name: "sampleMark",
  family: "debug",
  summary: "a sample mark",
  element: null,
  role: null,
  params: [{ name: "kind", kind: "choice", values: KINDS, default: "info" }],
  parts: { kind: "icon", icon: "kind", icons: Object.fromEntries(KINDS.map((kind) => [kind, `notice-${kind}`])) },
  look: { stroke: "icon", size: "notice-glyph", color: "rail" },
  states: [],
  modifiers: [
    { modifier: "kind", value: "success", look: { color: "ok" } },
    { modifier: "kind", value: "warning", look: { color: "warn" } },
    { modifier: "kind", value: "error", look: { color: "no" } },
  ],
  behaviors: [],
  targets: { page: { class: "sample-mark" } },
  ...change,
});

const read = (component = mark()) => readSpec({ components: [component] }, DECLARATION)[0];

test("the reader takes a table of a choice and refuses a value without an icon or an undeclared icon", () => {
  assert.doesNotThrow(() => read());
  const icons = (table) => mark({ parts: { kind: "icon", icon: "kind", icons: table } });
  const some = Object.fromEntries(KINDS.slice(1).map((kind) => [kind, `notice-${kind}`]));
  assert.throws(() => read(icons(some)), /the icon table has no icon for the value success of kind/);
  assert.throws(() => read(icons({ ...some, success: "nothing" })), /the icon table names nothing for success, which is no declared icon/);
  assert.throws(() => read(mark({ parts: { kind: "icon", icon: "tone", icons: {} } })), /its icon table reads tone, which is no choice parameter/);
  assert.throws(() => read(mark({ look: { icon: "notice-info", stroke: "icon", size: "notice-glyph", color: "rail" } })),
    /an icon of a table has no look icon/);
  assert.throws(() => read(mark({ modifiers: [{ modifier: "kind", value: "error", look: { weight: "weight-strong" } }] })),
    /a modifier of an icon draws only its color/);
});

test("the page chooses the icon of the kind from the table and marks the kind", () => {
  const component = read();
  const factory = writerOf("page", 0)(component);
  assert.ok(factory.includes("export function sampleMarkElement(doc, { kind, iconOf })"), factory);
  assert.ok(factory.includes('"success":"notice-success"') || factory.includes('"success": "notice-success"'), factory);
  assert.ok(factory.includes('iconOf(icon, "icon")'), factory);
  assert.ok(factory.includes("el.dataset.kind = kind;"), factory);
  const rules = writerOf("page", 1)(component);
  assert.ok(rules.includes(".sample-mark{display:inline-flex;flex:none;width:var(--notice-glyph);height:var(--notice-glyph);color:var(--rail)}"), rules);
  assert.ok(rules.includes('.sample-mark[data-kind="error"]{color:var(--no)}'), rules);
});

test("mygo draws the icon of the kind from the same table in the color of the kind", () => {
  const go = writerOf("mygo")(read());
  assert.ok(go.includes("func (s *Shell) sampleMark(c *ui.Context, kind string) ui.Element {"), go);
  assert.ok(go.includes('case "warning":\n\t\ticon = "notice-warning"'), go);
  assert.ok(go.includes('if kind == "error" {\n\t\tcolor = s.palette.No\n\t}'), go);
  assert.ok(go.includes('s.declaredIcon(icon, "icon")'), go);
});

test("gpuikit draws the icon of the kind from the same table in the color of the kind", () => {
  const rust = writerOf("gpuikit")(read());
  assert.ok(rust.includes("pub fn new(look: FrameLook, kind: impl Into<SharedString>) -> Self {"), rust);
  assert.ok(rust.includes('"warning" => "notice-warning",'), rust);
  assert.ok(rust.includes('if &*self.kind == "error" {'), rust);
  assert.ok(rust.includes("crate::components::Icon::new(icon, size, color)"), rust);
});

test("an icon of its look keeps its one icon and takes no parameter", () => {
  const fixed = mark({ params: [], parts: { kind: "icon" }, modifiers: [], look: { icon: "notice-info", stroke: "icon", size: "notice-glyph", color: "rail" } });
  assert.doesNotThrow(() => read(fixed));
  assert.ok(writerOf("page", 0)(read(fixed)).includes("export function sampleMarkElement(doc, { icon })"));
});

/** The mark of a notice whose icon turns while its kind is progress, once in each spinner-turn. */
const turning = (turn = { value: "progress", period: "spinner-turn" }) => mark({ parts: { ...mark().parts, turn } });

test("the reader takes a turn of a value of the choice over a chrome metric of seconds", () => {
  assert.doesNotThrow(() => read(turning()));
  assert.throws(() => read(turning({ value: "done", period: "spinner-turn" })), /the turn value done is no value of kind/);
  assert.throws(() => read(turning({ value: "progress", period: "notice-glyph" })), /the turn period notice-glyph is no chrome metric of seconds/);
  assert.throws(() => read(mark({ params: [], parts: { kind: "icon", turn: { value: "progress", period: "spinner-turn" } }, modifiers: [],
    look: { icon: "notice-info", stroke: "icon", size: "notice-glyph", color: "rail" } })), /a turn needs the choice of an icon table/);
});

test("the page turns the icon of the value in the period and stands it still for reduced motion", () => {
  const rules = writerOf("page", 1)(read(turning()));
  const turns = '.sample-mark[data-kind="progress"] > svg';
  assert.ok(rules.includes("@keyframes sample-mark-turn{to{transform:rotate(360deg)}}"), rules);
  assert.ok(rules.includes(`${turns}{animation:sample-mark-turn var(--spinner-turn) linear infinite}`), rules);
  assert.ok(rules.includes(`@media (prefers-reduced-motion: reduce){:root:not([data-reduce-motion]) ${turns}{animation:none}}`), rules);
  assert.ok(rules.includes(`:root[data-reduce-motion="true"] ${turns}{animation:none}`), rules);
});

test("mygo turns the icon of the value in the period unless the motion is reduced", () => {
  const go = writerOf("mygo")(read(turning()));
  assert.ok(go.includes('if kind == "progress" && !effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {'), go);
  assert.ok(go.includes('drawn.Rotate(drawn.Loop("sampleMark", s.metrics.spinnerTurn, ui.Linear) * 360)'), go);
});

test("gpuikit turns the icon of the value in the period unless the motion is reduced", () => {
  const rust = writerOf("gpuikit")(read(turning()));
  assert.ok(rust.includes("pub fn new(look: FrameLook, kind: impl Into<SharedString>, reduce_motion: bool, id: impl Into<SharedString>) -> Self {")
    || rust.includes("        reduce_motion: bool,\n        id: impl Into<SharedString>,\n    ) -> Self {"), rust);
  assert.ok(rust.includes('if &*self.kind == "progress" && !self.reduce_motion {'), rust);
  assert.ok(rust.includes('declarations().unit("spinner-turn", "s")'), rust);
  assert.ok(rust.includes('format!("sampleMark:{}", self.id)'), rust);
});
