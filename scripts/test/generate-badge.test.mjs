// The box of a text that is a count badge (F1987-6.23, docs/spec/host-parity.md#structure-fields): a box of a height that is the line of
// its text, at least as wide as a chrome metric, its text in the middle, its lengths at the frame text factor of the title bar, and filled
// by the token of the value of a tone parameter, as the count of the bell is in focus, or in the error color while a warning is unread.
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

/** A count badge of the family menu: caption text in bg on the fill of its tone, notice-glyph high and wide at least, in the middle. */
const sampleBadge = (look = {}, change = {}) => ({
  name: "sampleBadge",
  family: "menu",
  summary: "a sample count badge",
  element: null,
  role: null,
  params: [{ name: "tone", kind: "tone", tones: { problem: "no" }, default: "focus" }, { name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" },
  look: {
    scale: "text-caption-at-base", wrap: "none", color: "bg", fill: "tone", padding: ["u-0", "toast-more-pad-x"], radius: "toast-more-pad-x",
    height: "notice-glyph", minWidth: "notice-glyph", align: "center", frame: true, ...look,
  },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-badge", inherits: ["frame"], reason: "the tools of the title bar that hold it zoom by --frame-text" } },
  ...change,
});

const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;

test("the reader takes the height, the alignment, the frame and a tone fill of a box of a text, and refuses them elsewhere", () => {
  assert.equal(readOne(sampleBadge()).length, 1);
  assert.equal(readOne(sampleBadge({ height: "u-8", minWidth: "w-action" })).length, 1);
  const bare = { fill: undefined, padding: undefined, radius: undefined };
  for (const [component, refusal] of [
    [sampleBadge({ ...bare, height: undefined, minWidth: undefined, align: undefined }), /the tone parameter tone is read by no fill/],
    [sampleBadge({ ...bare, fill: undefined, minWidth: undefined, align: undefined }, { params: [{ name: "text", kind: "text" }] }), /the look height needs a box/],
    [sampleBadge({ ...bare, height: undefined, minWidth: undefined }, { params: [{ name: "text", kind: "text" }] }), /the look align needs a box/],
    [sampleBadge({ ...bare, height: undefined, align: undefined }, { params: [{ name: "text", kind: "text" }] }),
      /the look minWidth notice-glyph is no width step w- of the scale/],
    [sampleBadge({ height: "w-action" }), /the look height w-action is no step u- of the scale and no chrome metric/],
    [sampleBadge({ minWidth: "notice-glyphs" }), /the look minWidth notice-glyphs is no width step w- of the scale and no chrome metric/],
    [sampleBadge({ align: "start" }), /the look align start is not center/],
    [sampleBadge({ frame: false }), /the look frame is not true/],
    [sampleBadge({ fill: "tones" }), /the look fill tones is no theme token and no tone parameter/],
    [sampleBadge({ line: "line-height", size: "notice-src-size", scale: undefined }), /the look has both height and line/],
  ]) {
    assert.throws(() => readOne(component), refusal);
  }
});

// The page draws a span of the class with the tone as a data attribute, whose box is as high as its line, at least as wide as its
// minimum, with the text in the middle; the default token fills it and a rule fills it for each value of the tone. The page zooms the
// row of the frame that holds it, which the page target inherits, so frame adds no rule.
test("a badge of the page is a span with its tone as a data attribute and a rule per value of the tone", () => {
  const [component] = readOne(sampleBadge());
  assert.equal(writerOf("page", 0)(component), [
    "/** Creates a sample count badge in the document doc, showing text, in the tone of tone. */",
    "export function sampleBadgeElement(doc, { tone = null, text } = {}) {",
    '  const el = doc.createElement("span");',
    '  el.className = "sample-badge";',
    "  if (tone !== null) el.dataset.tone = tone;",
    "  el.textContent = text;",
    "  return el;",
    "}",
  ].join("\n"));
  assert.equal(writerOf("page", 1)(component), [
    ".sample-badge{font-family:var(--font);font-size:var(--text-caption);font-weight:var(--weight-regular);letter-spacing:var(--letter-spacing);flex:none;white-space:nowrap;padding:0 var(--toast-more-pad-x);min-width:var(--notice-glyph);"
      + "display:inline-block;height:var(--notice-glyph);line-height:var(--notice-glyph);text-align:center;border-radius:var(--toast-more-pad-x);"
      + "background:var(--focus);color:var(--bg)}",
    '.sample-badge[data-tone="problem"]{background:var(--no)}',
  ].join("\n"));
});

// mygo draws a box of the fill of the tone with its height, its minimum width, its padding and its radius at the frame factor, which
// centers the text, whose line is the height and whose size is the frame size of the caption.
test("a badge of mygo is a box of the fill of its tone that centers its text at the frame factor", () => {
  const [component] = readOne(sampleBadge());
  assert.equal(writerOf("mygo")(component), [
    "// sampleBadge draws a sample count badge, showing text in the color bg, in the tone of tone. It is no element.",
    "func (s *Shell) sampleBadge(c *ui.Context, tone, text string) {",
    "\tfill := s.palette.Focus",
    "\tswitch tone {",
    '\tcase "problem":',
    "\t\tfill = s.palette.No",
    "\t}",
    "\theight := s.frameLength(s.metrics.noticeGlyph)",
    "\tpad := [4]float32{0, s.frameLength(s.metrics.toastMorePadX), 0, s.frameLength(s.metrics.toastMorePadX)}",
    "\tui.Box(c).Shrink(0).Padding(pad[0], pad[1], pad[2], pad[3]).Radius(s.frameLength(s.metrics.toastMorePadX)).Background(fill).Height(height)."
      + "MinWidth(s.frameLength(s.metrics.noticeGlyph)).Center().Children(func() {",
    "\t\tui.Text(c, text).SingleLine().Font(s.fontToken(\"font\")).FontSize(s.frameLength(s.textCaption())).FixedLineHeight(height).FontWeight(s.weight(\"weight-regular\")).LetterSpacing(s.frameLength(s.textCaption()) * float32(s.options.Declared.ChromeNumber(\"letter-spacing\", \"em\"))).TextColor(s.palette.Bg)",
    "\t})",
    "}",
  ].join("\n"));
});

// gpuikit draws a div of the fill of the tone with the lengths of the frame look, as high as its line, which centers its text.
test("a badge of gpuikit is a div of the fill of its tone that centers its text with the lengths of the frame look", () => {
  const [component] = readOne(sampleBadge());
  assert.equal(writerOf("gpuikit")(component), [
    "use crate::components::StackFont as _;",
    "/// SampleBadge is a sample count badge, showing text in the color bg, in the tone of tone. It is no element.",
    "#[derive(IntoElement)]",
    "pub struct SampleBadge {",
    "    tone: SharedString,",
    "    text: SharedString,",
    "    look: FrameLook,",
    "}",
    "",
    "impl SampleBadge {",
    "    pub fn new(",
    "        tone: impl Into<SharedString>,",
    "        text: impl Into<SharedString>,",
    "        look: FrameLook,",
    "    ) -> Self {",
    "        Self {",
    "            tone: tone.into(),",
    "            text: text.into(),",
    "            look,",
    "        }",
    "    }",
    "}",
    "",
    "impl SampleBadge {",
    "    fn drawn(self, _: &mut Window, _: &mut App) -> impl IntoElement {",
    "        let fill = match self.tone.as_ref() {",
    '            "problem" => self.look.palette.no,',
    "            _ => self.look.palette.focus,",
    "        };",
    "        div()",
    "            .flex_none()",
    "            .whitespace_nowrap()",
    '            .text_size(self.look.text("text-caption-at-base"))',
    "            .letter_spacing(",
    '                self.look.text("text-caption-at-base")',
    '                    * declarations().unit("letter-spacing", "em"),',
    "            )",
    '            .font_weight(self.look.weight("weight-regular"))',
    '            .stack_font(&self.look.palette.font_token("font"))',
    "            .text_color(self.look.palette.bg)",
    '            .pr(self.look.length("toast-more-pad-x"))',
    '            .pl(self.look.length("toast-more-pad-x"))',
    '            .min_w(self.look.length("notice-glyph"))',
    '            .h(self.look.length("notice-glyph"))',
    '            .line_height(self.look.length("notice-glyph"))',
    "            .flex()",
    "            .justify_center()",
    '            .rounded(self.look.length("toast-more-pad-x"))',
    "            .bg(fill)",
    "            .child(self.text)",
    "    }",
    "}",
    "",
    "impl RenderOnce for SampleBadge {",
    "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    "        let shown = self.text.clone();",
    "        gpui_kit::base::TestTextExt::test_text(self.drawn(window, cx), shown)",
    "    }",
    "}",
  ].join("\n"));
});

// The count of the bell is the badge chromeBellCount of the spec (design .tb-n, docs/design/settings-projects-plugins.html:90): the hosts
// drew it by hand at two heights, 15 on the page and 12 (notice-glyph) in mygo and gpuikit, so the design decides its height, 14; its
// text is the caption, as on the page and the nearest step to the 9.5 of the design; its ink is bg, as on the page, since the white of
// the design is no token; its side padding and its round ends stay, as every host draws them.
test("the count of the bell is the badge chromeBellCount of the spec, which every host draws", () => {
  const spec = JSON.parse(read("docs/spec/components/menu.json")).components.find((component) => component.name === "chromeBellCount");
  assert.ok(spec !== undefined, "menu.json has no chromeBellCount");
  assert.deepEqual(spec.params, [{ name: "tone", kind: "tone", tones: { problem: "no" }, default: "focus" }, { name: "text", kind: "text" }]);
  assert.deepEqual(spec.look, {
    scale: "text-caption-at-base", wrap: "none", color: "bg", fill: "tone", padding: ["u-0", "toast-more-pad-x"], radius: "notice-badge-radius",
    height: "notice-badge-min", minWidth: "notice-badge-min", align: "center", frame: true,
  });
  assert.equal(spec.targets.page.class, "notice-bell__count");
  assert.equal(DECLARATION.chrome["notice-badge-min"], "14px");
  assert.equal(DECLARATION.chrome["notice-badge-radius"], "7px");
  // The page creates the count with the factory, and the badge of chromeBell places it over the corner of the bell (F1987-7.12).
  assert.match(read("packages/workbench/notice-view.js"), /chromeBellCountElement\(document, \{ tone: problems \? "problem" : null, text: String\(unread\) \}\)/);
  const css = read("packages/workbench/app.css");
  assert.doesNotMatch(css, /\.notice-bell\[data-tone="problem"\] \.notice-bell__count/);
  assert.match(css, /button\.notice-bell > \.notice-bell__badge\{position:absolute;top:var\(--notice-badge-offset\);right:var\(--notice-badge-offset\);display:flex\}/);
  // mygo and gpuikit draw the generated badge in place of the hand box.
  const go = read("packages/workbench-mygo/src/components_chrome.go");
  assert.match(go, /s\.chromeBellCount\(c, tone, strconv\.Itoa\(unread\)\)/);
  assert.doesNotMatch(go, /MinWidth\(h\)\.Height\(h\)/);
  const rust = read("packages/workbench-gpuikit/src/components_chrome.rs");
  assert.match(read("packages/workbench-gpuikit/src/chrome.rs"), /ChromeBellCount::new\(/);
  assert.doesNotMatch(rust, /look\.length\("notice-glyph"\)/);
});
