// The rule of the components spec (F1987-7.01, docs/spec/host-parity.md#components-from-one-spec): a line one point thick that marks a
// seam between parts, as long as a space step, with a space step on both sides across it, in a theme token, which may follow the frame.
// The separator of the tools of the title bar (the design .tb-sep) is the first rule.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

/** A rule of the family menu: u-8 long, u-2 on both sides, in line2. */
const sampleRule = (change = {}) => ({
  name: "sampleRule",
  family: "menu",
  summary: "a sample rule",
  element: null,
  role: null,
  params: [],
  parts: { kind: "rule" },
  look: { length: "u-8", inset: "u-2", fill: "line2" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-rule" } },
  ...change,
});

test("the reader takes a rule of a length and an inset step and a fill token, and refuses the rest", () => {
  const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(readOne(sampleRule()).length, 1);
  assert.equal(readOne(sampleRule({ look: { length: "u-8", inset: "u-2", fill: "line2", frame: true } })).length, 1);
  for (const [component, refusal] of [
    [sampleRule({ look: { length: "act-h", inset: "u-2", fill: "line2" } }), /the look length act-h is no step u- of the scale/],
    [sampleRule({ look: { length: "u-8", inset: "r-2", fill: "line2" } }), /the look inset r-2 is no step u- of the scale/],
    [sampleRule({ look: { length: "u-8", inset: "u-2", fill: "lines" } }), /lines/],
    [sampleRule({ look: { length: "u-8", inset: "u-2", fill: "line2", frame: false } }), /the look frame is not true/],
    [sampleRule({ look: { length: "u-8", inset: "u-2", fill: "line2", radius: "r-2" } }), /the look has the unknown field radius/],
    [sampleRule({ element: "name", params: [{ name: "name", kind: "element" }] }), /a rule is no element/],
    [sampleRule({ role: "image" }), /a rule has no role/],
    [sampleRule({ params: [{ name: "label", kind: "text" }] }), /a rule has no parameter/],
    [sampleRule({ states: [{ state: "hover", look: {} }] }), /a rule has no state/],
  ]) {
    assert.throws(() => readOne(component), refusal);
  }
});

const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

// The page draws a span that assistive technology does not read, one CSS pixel wide; a rule of the frame zooms while the root holds the
// frame factor, and a rule whose container zooms writes no zoom of its own.
test("a rule of the page is a hidden span one pixel wide with its length, its inset and its fill", () => {
  const [plain] = readSpec({ components: [sampleRule()] }, DECLARATION);
  assert.equal(writerOf("page", 0)(plain), [
    "/** Creates a sample rule in the document doc. */",
    "export function sampleRuleElement(doc) {",
    '  const el = doc.createElement("span");',
    '  el.className = "sample-rule";',
    '  el.setAttribute("aria-hidden", "true");',
    "  return el;",
    "}",
  ].join("\n"));
  assert.equal(writerOf("page", 1)(plain), ".sample-rule{flex:none;width:var(--pixel);height:var(--u-8);margin:0 var(--u-2);background:var(--line2)}");
  const [framed] = readSpec({ components: [sampleRule({ look: { length: "u-8", inset: "u-2", fill: "line2", frame: true } })] }, DECLARATION);
  assert.equal(writerOf("page", 1)(framed), [
    ".sample-rule{flex:none;width:var(--pixel);height:var(--u-8);margin:0 var(--u-2);background:var(--line2)}",
    ":root[data-frame-text] .sample-rule{zoom:var(--frame-text)}",
  ].join("\n"));
  const [held] = readSpec({ components: [sampleRule({ look: { length: "u-8", inset: "u-2", fill: "line2", frame: true },
    targets: { page: { class: "sample-rule", inherits: ["frame"], reason: "its row zooms" } } })] }, DECLARATION);
  assert.equal(writerOf("page", 1)(held), ".sample-rule{flex:none;width:var(--pixel);height:var(--u-8);margin:0 var(--u-2);background:var(--line2)}");
});

// mygo draws a box of no role that does not shrink; a rule of the frame reads each length at the frame factor.
test("a rule of mygo is a box one point wide that reads its lengths at the frame factor of its look", () => {
  const [plain] = readSpec({ components: [sampleRule()] }, DECLARATION);
  assert.equal(writerOf("mygo")(plain), [
    "// sampleRule draws a sample rule.",
    "func (s *Shell) sampleRule(c *ui.Context) {",
    '\tui.Box(c).Size(1, s.step("u-8")).Margin(0, s.step("u-2"), 0, s.step("u-2")).Shrink(0).Background(s.palette.Line2)',
    "}",
  ].join("\n"));
  const [framed] = readSpec({ components: [sampleRule({ look: { length: "u-8", inset: "u-2", fill: "line2", frame: true } })] }, DECLARATION);
  assert.equal(writerOf("mygo")(framed), [
    "// sampleRule draws a sample rule.",
    "func (s *Shell) sampleRule(c *ui.Context) {",
    '\tui.Box(c).Size(s.frameLength(1), s.frameLength(s.step("u-8"))).Margin(0, s.frameLength(s.step("u-2")), 0, s.frameLength(s.step("u-2"))).Shrink(0).Background(s.palette.Line2)',
    "}",
  ].join("\n"));
});

// gpuikit keeps the frame look, or the look at the factor 1 for a rule that is not of the frame, and draws the point at its factor.
test("a rule of gpuikit is a div one point wide at the factor of its frame look", () => {
  const body = (look) => [
    "/// SampleRule is a sample rule.",
    "#[derive(IntoElement)]",
    "pub struct SampleRule {",
    "    look: FrameLook,",
    "}",
    "",
    "impl SampleRule {",
    "    pub fn new(look: FrameLook) -> Self {",
    ...(look === "look"
      ? ["        Self { look }"]
      : ["        Self {", `            ${look},`, "        }"]),
    "    }",
    "}",
    "",
    "impl RenderOnce for SampleRule {",
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    "        div()",
    "            .flex_none()",
    "            .w(px(self.look.frame))",
    '            .h(self.look.step("u-8"))',
    '            .mx(self.look.step("u-2"))',
    "            .bg(self.look.palette.line2)",
    "    }",
    "}",
  ].join("\n");
  const [plain] = readSpec({ components: [sampleRule()] }, DECLARATION);
  assert.equal(writerOf("gpuikit")(plain), body("look: look.unframed()"));
  const [framed] = readSpec({ components: [sampleRule({ look: { length: "u-8", inset: "u-2", fill: "line2", frame: true } })] }, DECLARATION);
  assert.equal(writerOf("gpuikit")(framed), body("look"));
});

// The separator of the tools of the title bar is chromeToolSeparator of menu.json in every host, and no host keeps its hand separator.
test("the separator of the title bar tools is the rule chromeToolSeparator of menu.json in every host", () => {
  const spec = JSON.parse(read("docs/spec/components/menu.json"));
  const separator = spec.components.find((component) => component.name === "chromeToolSeparator");
  assert.ok(separator !== undefined, "menu.json declares no chromeToolSeparator");
  assert.deepEqual([separator.parts.kind, separator.look], ["rule", { length: "u-8", inset: "u-2", fill: "line2", frame: true }]);
  assert.match(read("packages/workbench/index.html"), /chromeToolSeparatorElement\(document\)/, "the page draws no chromeToolSeparatorElement");
  assert.doesNotMatch(read("packages/workbench/index.html"), /"chrome-sep"/, "the page keeps its hand separator");
  assert.doesNotMatch(read("packages/workbench/home.css"), /\.chrome-sep\{/, "home.css keeps the hand rule of the separator");
  assert.match(read("packages/workbench-mygo/src/components_chrome.go"), /\n\t\ts\.chromeToolSeparator\(c\)\n/, "mygo draws no chromeToolSeparator");
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_chrome.go"), /Background\(s\.palette\.Line2\)\n\t}\n\ts\.chromeAct/,
    "mygo keeps its hand separator");
  assert.match(read("packages/workbench-gpuikit/src/chrome.rs"), /ChromeToolSeparator::new\(look\)/, "gpuikit draws no ChromeToolSeparator");
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_chrome.rs"), /pub struct ToolSeparator\b/, "gpuikit keeps its hand ToolSeparator");
});
