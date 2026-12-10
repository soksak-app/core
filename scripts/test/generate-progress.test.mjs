// The progress bar of the components spec (F1987-6.22, docs/spec/host-parity.md#components-from-one-spec): a bar of the role progressbar
// as wide as its holder, of a height of a space step, whose fill covers the share of a fraction parameter from its start, and which draws
// the empty track and reports no value while the fraction is null.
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

/** A progress bar of the family notice: the track in line2 and the fill in rail, u-2 high. */
const sampleBar = (change = {}) => ({
  name: "sampleBar",
  family: "notice",
  summary: "a sample progress bar",
  element: null,
  role: "progressbar",
  params: [{ name: "fraction", kind: "fraction" }],
  parts: { kind: "progress", fraction: "fraction" },
  look: { height: "u-2", track: "line2", fill: "rail" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-bar" } },
  ...change,
});

test("the reader takes a progress bar of a height step, a track and a fill token, and refuses the rest", () => {
  const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
  assert.equal(readOne(sampleBar()).length, 1);
  const text = { name: "label", kind: "text" };
  for (const [component, refusal] of [
    [sampleBar({ look: { height: "notice-prog-h", track: "line2", fill: "rail" } }), /the look height notice-prog-h is no step u- of the scale/],
    [sampleBar({ look: { height: "u-3", track: "line2", fill: "rail" } }), /the look height u-3 has no step u- of half of it/],
    [sampleBar({ look: { height: "u-2", track: "lines", fill: "rail" } }), /the look track lines is no theme token/],
    [sampleBar({ look: { height: "u-2", track: "line2", fill: "rails" } }), /the look fill rails is no theme token/],
    [sampleBar({ look: { height: "u-2", track: "line2", fill: "rail", radius: "r-4" } }), /the look has the unknown field radius/],
    [sampleBar({ role: null }), /a progress bar needs the role progressbar/],
    [sampleBar({ parts: { kind: "progress", fraction: "share" } }), /its bar fills share, which is no fraction parameter/],
    [sampleBar({ params: [{ name: "fraction", kind: "fraction", optional: true }] }), /the fraction parameter fraction is never optional and has no default/],
    [sampleBar({ params: [{ name: "fraction", kind: "fraction", default: 0 }] }), /the fraction parameter fraction is never optional and has no default/],
    [sampleBar({ element: "name", params: [{ name: "name", kind: "element" }, { name: "fraction", kind: "fraction" }] }), /a progress bar has no element name/],
    [sampleBar({ states: [{ state: "hover", look: {} }] }), /a progress bar has no state/],
    [{ ...sampleBar(), params: [text], parts: { kind: "text", text: "label" }, look: {} }, /the role progressbar needs a progress part/],
    [{ ...sampleBar(), role: null, params: [text, { name: "fraction", kind: "fraction" }], parts: { kind: "text", text: "label" }, look: {} },
      /the fraction parameter fraction is read by no progress bar/],
  ]) {
    assert.throws(() => readOne(component), refusal);
  }
});

const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

// The page draws a div of the role progressbar with its range and the share as its value, around a span of the fill at the width of the
// share, which the flex box stretches to its height; a fraction null leaves the fill empty and sets no value. The ends are round at the
// step of half the height, so no rule holds a literal (packages/workbench/test/workbench-declaration.test.mjs).
test("a progress bar of the page is a div of the role progressbar around the span of its fill", () => {
  const [component] = readSpec({ components: [sampleBar()] }, DECLARATION);
  assert.equal(writerOf("page", 0)(component), [
    "/** Creates a sample progress bar in the document doc, filled by the share fraction of 0 to 1, or empty while fraction is null. */",
    "export function sampleBarElement(doc, fraction) {",
    '  const el = doc.createElement("div");',
    '  el.className = "sample-bar";',
    '  el.setAttribute("role", "progressbar");',
    '  el.setAttribute("aria-valuemin", "0");',
    '  el.setAttribute("aria-valuemax", "1");',
    "  const share = fraction === null ? 0 : Math.min(Math.max(fraction, 0), 1);",
    '  if (fraction !== null) el.setAttribute("aria-valuenow", String(share));',
    '  const fill = doc.createElement("span");',
    '  fill.className = "sample-bar-fill";',
    "  fill.style.width = `${share * 100}%`;",
    "  el.append(fill);",
    "  return el;",
    "}",
  ].join("\n"));
  assert.equal(writerOf("page", 1)(component), [
    ".sample-bar{display:flex;height:var(--u-2);border-radius:var(--u-1);background:var(--line2)}",
    ".sample-bar-fill{border-radius:inherit;background:var(--rail)}",
  ].join("\n"));
});

// mygo draws a row of RoleProgress with its range, around a box of the fill that grows by the share and a rest that grows by the remainder.
test("a progress bar of mygo is a row of RoleProgress whose fill grows by the share", () => {
  const [component] = readSpec({ components: [sampleBar()] }, DECLARATION);
  assert.equal(writerOf("mygo")(component), [
    "// sampleBar draws a sample progress bar, filled by the share fraction of 0 to 1, or empty while fraction is nil, and returns it.",
    "func (s *Shell) sampleBar(c *ui.Context, fraction *float64) ui.Element {",
    '\theight, radius := s.step("u-2"), s.step("u-1")',
    "\tbar := ui.Row(c).FillWidth().Height(height).Radius(radius).Background(s.palette.Line2).Role(ui.RoleProgress)",
    "\tshare := float32(0)",
    "\tif fraction != nil {",
    "\t\tshare = float32(min(max(*fraction, 0), 1))",
    "\t\tbar = bar.Range(0, 1, float64(share))",
    "\t}",
    "\treturn bar.Children(func() {",
    "\t\tif share > 0 {",
    "\t\t\tui.Box(c).Grow(share).Height(height).Radius(radius).Background(s.palette.Rail)",
    "\t\t}",
    "\t\tui.Box(c).Grow(1 - share)",
    "\t})",
    "}",
  ].join("\n"));
});

// gpuikit draws a div of the id of the name of the component with progressbar of components.rs, the role ProgressIndicator with the share
// as its numeric value, around a div of the fill at the relative width of the share.
test("a progress bar of gpuikit is a div of ProgressIndicator around the div of its fill", () => {
  const [component] = readSpec({ components: [sampleBar()] }, DECLARATION);
  assert.equal(writerOf("gpuikit")(component), [
    "/// SampleBar is a sample progress bar, filled by the share fraction of 0 to 1, or empty while fraction is None.",
    "#[derive(IntoElement)]",
    "pub struct SampleBar {",
    "    fraction: Option<f32>,",
    "    look: FrameLook,",
    "}",
    "",
    "impl SampleBar {",
    "    pub fn new(fraction: Option<f32>, look: FrameLook) -> Self {",
    "        Self { fraction, look }",
    "    }",
    "}",
    "",
    "impl RenderOnce for SampleBar {",
    "    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    '        let (height, radius) = (self.look.step("u-2"), self.look.step("u-1"));',
    "        let share = self.fraction.map(|share| share.clamp(0., 1.));",
    '        let id = ElementId::Name("sampleBar".into());',
    "        crate::components::progressbar(div().id(id), share)",
    "            .w_full()",
    "            .h(height)",
    "            .flex()",
    "            .flex_row()",
    "            .rounded(radius)",
    "            .bg(self.look.palette.line2)",
    "            .child(",
    "                div()",
    "                    // default: a bar without a known share is empty, its fill at no width.",
    "                    .w(relative(share.unwrap_or(0.)))",
    "                    .h_full()",
    "                    .rounded(radius)",
    "                    .bg(self.look.palette.rail),",
    "            )",
    "    }",
    "}",
  ].join("\n"));
  const components = read("packages/workbench-gpuikit/src/components.rs");
  assert.match(components, /pub fn progressbar\(element: Stateful<Div>, share: Option<f32>\) -> ObservedElement<Stateful<Div>> \{/);
  assert.match(components, /\.role\(Role::ProgressIndicator\)/);
});

// The bar of a progress entry of the notice center is noticeProgressBar of the spec: the design bar .vs-prog decides its colors, the
// track line2 and the fill acc (rail), where the hosts drew the native bar of the page and edge and focus in mygo and gpuikit; the hosts
// agree on its height 4, u-2, which stays (the design draws 3).
test("the bar of a progress entry is noticeProgressBar of the spec, which every host draws", () => {
  const notice = JSON.parse(read("docs/spec/components/notice.json")).components;
  const bar = notice.find((component) => component.name === "noticeProgressBar");
  assert.deepEqual(bar && { parts: bar.parts, look: bar.look, role: bar.role, element: bar.element },
    { parts: { kind: "progress", fraction: "fraction" }, look: { height: "u-2", track: "line2", fill: "rail" }, role: "progressbar", element: null });
  assert.match(read("packages/workbench/notice-view.js"), /noticeProgressBarElement\(document, entry\.progress\)/);
  assert.doesNotMatch(read("packages/workbench/components-notice.js"), /function noticeCenterProgress/);
  assert.match(read("packages/workbench-mygo/src/notice_center_draw.go"), /s\.noticeProgressBar\(c, toast\.progress\)/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_notice.go"), /func noticeProgress(Bar|Fill|Rest)\(/);
  assert.match(read("packages/workbench-gpuikit/src/screens.rs"), /NoticeProgressBar::new\(/);
});

// A holder places a progress bar it holds, as it places a row (F1987-56.05): a holder entry {holder, direct, look: {margin}} gives the
// held flag in<holder>, which the page writes as .<holder> > .<bar>{margin:…}, mygo as the Margin of the bar and gpuikit as its mt while
// the caller sets the flag. The body of an entry of the notice center keeps notice-act-top above its bar, as the hand rule
// .notice-center__body > .notice-center__progress of app.css did.
const heldBar = (look = { margin: ["notice-act-top", "u-0", "u-0", "u-0"] }) => sampleBar({ holders: [{ holder: "sampleBody", direct: true, look }] });
const sampleBody = { name: "sampleBody", family: "notice", summary: "a sample body", element: null, role: null, params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" }, look: { direction: "column" }, states: [], behaviors: [], targets: { page: { class: "sample-body" } } };
const readHeld = (bar) => readSpec({ components: [sampleBody, bar] }, DECLARATION).find((each) => each.name === "sampleBar");

test("a holder places a progress bar by its margin and draws nothing else over it", () => {
  assert.doesNotThrow(() => readHeld(heldBar()));
  assert.throws(() => readHeld(heldBar({ background: "bg2" })), /draws over a progress bar only margin/);
  const css = generator.TARGETS.find((each) => each.target === "page" && each.comment === "css").write(readHeld(heldBar())).split("\n");
  assert.ok(css.includes(".sample-body > .sample-bar{margin:var(--notice-act-top) 0 0 0}"), css.join("\n"));
  const go = generator.TARGETS.find((each) => each.target === "mygo" && each.comment === "go").write(readHeld(heldBar()));
  assert.match(go, /func \(s \*Shell\) sampleBar\(c \*ui\.Context, fraction \*float64, insamplebody bool\) ui\.Element \{/);
  assert.match(go, /if insamplebody \{\n\t\tbar = bar\.Margin\(float32\(s\.options\.Declared\.ChromeNumber\("notice-act-top", "px"\)\), 0, 0, 0\)\n\t\}/);
  const rust = generator.TARGETS.find((each) => each.target === "gpuikit" && each.comment === "rust").write(readHeld(heldBar()));
  assert.match(rust, /pub fn new\(fraction: Option<f32>, insamplebody: bool, look: FrameLook\) -> Self \{/);
  assert.match(rust, /\.when\(self\.insamplebody, \|bar\| bar\.mt\(self\.look\.length\("notice-act-top"\)\)\)/);
});

test("the body of a progress entry keeps notice-act-top above its bar by the spec in every host", () => {
  const notice = JSON.parse(read("docs/spec/components/notice.json")).components;
  assert.deepEqual(notice.find((component) => component.name === "noticeProgressBar").holders,
    [{ holder: "noticeEntryBody", direct: true, look: { margin: ["notice-act-top", "u-0", "u-0", "u-0"] } }]);
  assert.match(read("packages/workbench/app.css"), /^\.notice-center__body > \.notice-center__progress\{margin:var\(--notice-act-top\) 0 0 0\}$/m);
  assert.doesNotMatch(read("packages/workbench/app.css"), /\.notice-center__body > \.notice-center__progress \{ margin-top/);
  assert.match(read("packages/workbench-mygo/src/notice_center_draw.go"), /s\.noticeProgressBar\(c, toast\.progress, true\)/);
  assert.match(read("packages/workbench-gpuikit/src/screens.rs"), /NoticeProgressBar::new\(share, true, draw\.frame\)/);
});
