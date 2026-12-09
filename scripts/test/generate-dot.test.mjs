// The dot of the components spec (F1987-6.8, docs/spec/host-parity.md#components-from-one-spec): a round mark of state of one diameter,
// a space step, filled with a theme token, a color parameter or a tone parameter, whose values each name a theme token.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

/** A dot of the family status in the color of the state of a member: rail while it works, warn while it waits, edge otherwise. */
const stateDot = (change = {}) => ({
  name: "sampleDot",
  family: "status",
  summary: "a sample state dot",
  element: null,
  role: null,
  params: [{ name: "state", kind: "tone", tones: { work: "rail", wait: "warn" }, default: "edge" }],
  parts: { kind: "dot" },
  look: { diameter: "u-3", fill: "state" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-dot" } },
  ...change,
});

test("the reader takes a dot of a diameter step filled with a token or a tone, and refuses the rest", () => {
  const read = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(read(stateDot()).length, 1);
  assert.equal(read(stateDot({ params: [], look: { diameter: "u-3", fill: "ok" } })).length, 1);
  for (const [component, refusal] of [
    [stateDot({ look: { diameter: "set-dot", fill: "state" } }), /the look diameter set-dot is no step u- of the scale/],
    [stateDot({ look: { diameter: "r-3", fill: "state" } }), /the look diameter r-3 is no step u- of the scale/],
    [stateDot({ look: { diameter: "u-3", fill: "state", width: "w-1" } }), /the look has the unknown field width/],
    [stateDot({ element: "name", params: [{ name: "name", kind: "element" }, ...stateDot().params] }), /a dot is no element/],
    [stateDot({ params: [{ name: "state", kind: "tone", tones: { work: "railway" }, default: "edge" }] }), /the tone work of state is railway, which is no theme token/],
    [stateDot({ params: [{ name: "state", kind: "tone", tones: { work: "rail" }, default: "edges" }] }), /the parameter state defaults to edges, which is no theme token/],
    [stateDot({ params: [{ name: "state", kind: "tone", tones: { work: "rail" } }] }), /the tone parameter state has no default/],
    [stateDot({ params: [{ name: "state", kind: "tone", tones: {}, default: "edge" }] }), /the tone parameter state names no tones/],
    [stateDot({ look: { diameter: "u-3", fill: "ok" } }), /the tone parameter state is read by no fill/],
    [stateDot({ look: { diameter: "u-3", fill: "tone" } }), /color tone is no color parameter and no theme token/],
    [stateDot({ states: [{ state: "hover", look: { color: "fg" } }] }), /a dot has no state/],
  ]) {
    assert.throws(() => read(component), refusal);
  }
});

const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

// F1987-6.8: the page draws a dot as a span of its class whose rule holds the diameter and the default fill, with one rule for each
// value of its tone, which the factory sets as a data attribute.
test("a dot of a tone is a span of its class on the page with a rule for each value of the tone", () => {
  const [component] = readSpec({ components: [stateDot()] }, DECLARATION);
  assert.equal(writerOf("page", 0)(component), [
    "/** Creates a sample state dot in the document doc, in the tone of state. */",
    "export function sampleDotElement(doc, state) {",
    '  const el = doc.createElement("span");',
    '  el.className = "sample-dot";',
    "  el.dataset.state = state;",
    "  return el;",
    "}",
  ].join("\n"));
  assert.equal(writerOf("page", 1)(component), [
    ".sample-dot{flex:none;width:var(--u-3);height:var(--u-3);border-radius:var(--circle);background:var(--edge)}",
    '.sample-dot[data-state="work"]{background:var(--rail)}',
    '.sample-dot[data-state="wait"]{background:var(--warn)}',
  ].join("\n"));
});

test("a dot of a token is a span of its class on the page filled with the token", () => {
  const [component] = readSpec({ components: [stateDot({ params: [], look: { diameter: "u-3", fill: "ok" } })] }, DECLARATION);
  assert.ok(writerOf("page", 0)(component).includes("export function sampleDotElement(doc) {"));
  assert.equal(writerOf("page", 1)(component),
    ".sample-dot{flex:none;width:var(--u-3);height:var(--u-3);border-radius:var(--circle);background:var(--ok)}");
});

// mygo draws a dot as a box of the diameter with half of it as its radius, and returns it, so a caller places it.
test("a dot of mygo is a box of its diameter that the tone fills and that the caller places", () => {
  const [component] = readSpec({ components: [stateDot()] }, DECLARATION);
  assert.equal(writerOf("mygo")(component), [
    "// sampleDot draws a sample state dot, in the tone of state, and returns it.",
    "func (s *Shell) sampleDot(c *ui.Context, state string) ui.Element {",
    "\tfill := s.palette.Edge",
    "\tswitch state {",
    '\tcase "work":',
    "\t\tfill = s.palette.Rail",
    '\tcase "wait":',
    "\t\tfill = s.palette.Warn",
    "\t}",
    '\tdiameter := s.step("u-3")',
    "\treturn ui.Box(c).Size(diameter, diameter).Radius(diameter / 2).Shrink(0).Background(fill)",
    "}",
  ].join("\n"));
  const [plain] = readSpec({ components: [stateDot({ params: [], look: { diameter: "u-3", fill: "ok" } })] }, DECLARATION);
  assert.ok(writerOf("mygo")(plain).includes("func (s *Shell) sampleDot(c *ui.Context) ui.Element {\n\tfill := s.palette.Ok\n"));
});

// gpuikit draws a dot as a div of the diameter, rounded in full, that a match on the tone fills.
test("a dot of gpuikit is a rounded div of its diameter that a match on the tone fills", () => {
  const [component] = readSpec({ components: [stateDot()] }, DECLARATION);
  assert.equal(writerOf("gpuikit")(component), [
    "/// SampleDot is a sample state dot, in the tone of state.",
    "#[derive(IntoElement)]",
    "pub struct SampleDot {",
    "    state: SharedString,",
    "    look: FrameLook,",
    "}",
    "",
    "impl SampleDot {",
    "    pub fn new(state: impl Into<SharedString>, look: FrameLook) -> Self {",
    "        Self {",
    "            state: state.into(),",
    "            look: look.unframed(),",
    "        }",
    "    }",
    "}",
    "",
    "impl RenderOnce for SampleDot {",
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    "        let fill = match self.state.as_ref() {",
    '            "work" => self.look.palette.rail,',
    '            "wait" => self.look.palette.warn,',
    "            _ => self.look.palette.edge,",
    "        };",
    '        let diameter = self.look.step("u-3");',
    "        div().flex_none().size(diameter).rounded_full().bg(fill)",
    "    }",
    "}",
  ].join("\n"));
  const [plain] = readSpec({ components: [stateDot({ params: [], look: { diameter: "u-3", fill: "ok" } })] }, DECLARATION);
  const rust = writerOf("gpuikit")(plain);
  assert.ok(rust.includes("    pub fn new(look: FrameLook) -> Self {\n        Self {\n            look: look.unframed(),\n        }\n    }"), rust);
  assert.ok(rust.includes("        let fill = self.look.palette.ok;\n"), rust);
});

// The four dots of state draw one role, so the spec draws them at one diameter, u-3, the 6px of the design dot .c-dot.
test("the four dots of state are dots of the spec at the diameter u-3", () => {
  const dots = ["status", "notice", "settings", "card"].flatMap((family) => {
    const file = join(REPOSITORY, "docs/spec/components", `${family}.json`);
    return JSON.parse(readFileSync(file, "utf8")).components.filter((component) => component.parts.kind === "dot");
  });
  assert.deepEqual(dots.map((dot) => [dot.name, dot.look.diameter]).sort(),
    [["cardHeadDot", "u-3"], ["noticeUnreadDot", "u-3"], ["settingsMenuDot", "u-3"], ["statusDot", "u-3"]]);
});
