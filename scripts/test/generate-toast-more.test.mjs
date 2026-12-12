// The box of a button (F1987-6.26, docs/spec/host-parity.md#structure-fields): a button part may take a fill, a theme token or a tone, with
// its padding and its radius, and a tone of such a box may set the fill and the color of its text together, each value an object
// {fill, color} of theme tokens. The count of the toasts that the stack does not show, toastMore, is that button: a pill of card with
// muted text, and of no with bg text in the line form (docs/spec/notifications.md#toasts).
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

/** A tone of a box of a button: card with muted text, and no with bg text for the value error. */
const TONE = { name: "tone", kind: "tone", tones: { error: { fill: "no", color: "bg" } }, default: { fill: "card", color: "muted" } };

/** A button of a box of the family toast: caption text in the color of its tone on the fill of its tone, a pill of toast-line-h. */
const sampleMore = (look = {}, change = {}) => ({
  name: "sampleMore",
  family: "toast",
  summary: "a sample count",
  element: "name",
  role: "button",
  params: [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, TONE],
  parts: { kind: "button", text: "text" },
  look: { scale: "text-caption-at-base", wrap: "none", color: "tone", fill: "tone", padding: ["u-0", "toast-more-pad-x"], radius: "toast-line-h", ...look },
  states: [],
  behaviors: ["press"],
  targets: { page: { class: "sample-more" } },
  ...change,
});

const readOne = (component) => readSpec({ components: [component] }, DECLARATION);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
/** The text that a writer gives for component, or the message of its error, so a writer that cannot draw it fails by assertion. */
const written = (target, component, index = 0) => {
  try {
    return writerOf(target, index)(component);
  } catch (error) {
    return `the writer failed: ${error.message}`;
  }
};

test("the reader takes a button of a box and a tone of a fill and a color, and refuses them elsewhere", () => {
  assert.equal(readOne(sampleMore()).length, 1);
  // A text takes a tone of objects as a button of a box does, so only another part kind refuses it.
  assert.equal(readOne(sampleMore({}, { parts: { kind: "text", text: "text" }, role: null, behaviors: [], element: null, params: [{ name: "text", kind: "text" }, TONE] })).length, 1);
  // A fill of a token, and a tone of tokens that fills the box of a button and leaves its color to the look.
  assert.equal(readOne(sampleMore({ fill: "card", color: "muted" }, { params: sampleMore().params.slice(0, 2) })).length, 1);
  assert.equal(readOne(sampleMore({ color: "muted" }, { params: [...sampleMore().params.slice(0, 2), { ...TONE, tones: { error: "no" }, default: "card" }] })).length, 1);
  const tone = (change) => ({ params: [...sampleMore().params.slice(0, 2), { ...TONE, ...change }] });
  for (const [component, refusal] of [
    [sampleMore({ padding: undefined }), /the fill of a button needs padding and radius/],
    [sampleMore({ radius: undefined }), /the fill of a button needs padding and radius/],
    [sampleMore({ fill: "tones" }), /the look fill tones is no theme token and no tone parameter/],
    [sampleMore({}, tone({ tones: { error: { fill: "no" } } })), /the tone error of tone sets fill, and the look names the tone in fill and color/],
    [sampleMore({ color: "muted" }), /the tone error of tone sets fill and color, and the look names the tone in fill/],
    [sampleMore({}, tone({ default: { fill: "card", color: "muted", shade: "edge" } })), /the default of the tone parameter tone has the unknown field shade/],
    [sampleMore({}, tone({ tones: { error: { fill: "nos", color: "bg" } } })), /the tone error of tone fill nos is no theme token/],
    [sampleMore({}, tone({ tones: { error: "no" } })), /the tone error of tone is no object of the tokens of a fill and a color/],
    [sampleMore({ color: "tone" }, tone({ tones: { error: "no" }, default: "card" })), /the look color tone is a tone of tokens, which only a fill reads/],
    [sampleMore({}, { states: [{ state: "hover", look: { color: "fg" } }] }), /the color of the tone tone takes no color of a state or a modifier/],
    [sampleMore({ color: "muted" }, { ...tone({ tones: { error: "no" }, default: "card" }), states: [{ state: "hover", look: { background: "bg4" } }] }),
      /a state or a modifier draws a background over the fill of a button/],
  ]) {
    assert.throws(() => readOne(component), refusal);
  }
});

// The page fills the button in the default of its tone in place of background:none, and a rule of each value of the tone sets both its fill
// and its color.
test("a button of a box of the page draws the fill and the color of its tone in place of no background", () => {
  const [component] = readOne(sampleMore());
  assert.equal(written("page", component, 1), [
    "button.sample-more{font-family:var(--font);font-size:var(--text-caption);font-weight:var(--weight-regular);line-height:var(--line-height);letter-spacing:var(--letter-spacing);flex:none;white-space:nowrap;padding:0 var(--toast-more-pad-x);border-radius:var(--toast-line-h);"
      + "background:var(--card);border:0;color:var(--muted);cursor:pointer}",
    'button.sample-more[data-tone="error"]{background:var(--no);color:var(--bg)}',
    "button.sample-more:focus-visible{outline:var(--bw) solid var(--rail);outline-offset:0;box-shadow:0 0 0 calc(var(--bw) + var(--set-focus-ring)) var(--acc-soft)}",
  ].join("\n"));
  assert.match(written("page", component), /if \(tone !== null\) el\.dataset\.tone = tone;/);
});

// mygo sets fill and color by a switch on the tone, and the pressed element draws the padding, the radius and the fill of the box.
test("a button of a box of mygo is a pressed element of the padding, the radius and the fill of its tone", () => {
  const [component] = readOne(sampleMore());
  assert.equal(written("mygo", component), [
    "// sampleMore draws a sample count, showing text in the color tone, in the tone of tone. It presses the command command with params under",
    "// the element name name.",
    "func (s *Shell) sampleMore(c *ui.Context, name, command, text, tone string, params any) ui.Element {",
    "\tfill, color := s.palette.Card, s.palette.Muted",
    "\tswitch tone {",
    '\tcase "error":',
    "\t\tfill, color = s.palette.No, s.palette.Bg",
    "\t}",
    '\tbutton := s.binder.Press(c, name, command, "", params).Role(ui.RoleButton).Label(text).Cursor(ui.CursorPointer).FontSize(s.textCaption()).Radius(s.metrics.toastLineH)',
    "\ts.partFocus(button, button.FocusVisible(), s.metrics.toastLineH)",
    "\tbutton.Padding(0, s.metrics.toastMorePadX, 0, s.metrics.toastMorePadX).Background(fill)",
    "\tbutton.Children(func() {",
    "\t\tui.Text(c, text).SingleLine().Font(s.fontToken(\"font\")).FontSize(s.textCaption()).FixedLineHeight(lineBox(s.textCaption(), s.metrics.lineHeight)).FontWeight(s.weight(\"weight-regular\")).LetterSpacing(s.textCaption() * float32(s.options.Declared.ChromeNumber(\"letter-spacing\", \"em\"))).TextColor(color)",
    "\t})",
    // The draw method of a press part returns the pressed element (F2071).
    "\treturn button",
    "}",
  ].join("\n"));
});

// gpuikit takes the fill and the color of the tone from one match, and the div of the button draws the padding, the radius and the fill.
test("a button of a box of gpuikit is a div of the padding, the radius and the fill of its tone", () => {
  const [component] = readOne(sampleMore());
  const out = written("gpuikit", component);
  for (const lines of [
    [
      "        let (fill, color) = match self.tone.as_ref() {",
      '            "error" => (self.look.palette.no, self.look.palette.bg),',
      "            _ => (self.look.palette.card, self.look.palette.muted),",
      "        };",
    ],
    [
      "            .track_focus(&focus)",
      "            .cursor_pointer()",
      "            .flex_none()",
      "            .whitespace_nowrap()",
      '            .text_size(self.look.text("text-caption-at-base"))',
      "            .letter_spacing(",
      '                self.look.text("text-caption-at-base")',
      '                    * declarations().unit("letter-spacing", "em"),',
      "            )",
      '            .line_height(self.look.line(self.look.text("text-caption-at-base")))',
      '            .font_weight(self.look.weight("weight-regular"))',
      '            .stack_font(&self.look.palette.font_token("font"))',
      "            .text_color(color)",
      '            .pr(declarations().length("toast-more-pad-x"))',
      '            .pl(declarations().length("toast-more-pad-x"))',
      '            .rounded(declarations().length("toast-line-h"))',
      "            .bg(fill)",
    ],
  ]) {
    assert.ok(out.includes(lines.join("\n")), `gpuikit lacks:\n${lines.join("\n")}\n--- in ---\n${out}`);
  }
});

// The count of the toasts that the stack does not show is the button toastMore of the spec in every host, and the card form shows it,
// as notifications.md#toasts gives the card form a more-count line (+<n>) above its toasts.
test("the count of the other toasts is the button toastMore of the spec, which every host draws", () => {
  assert.ok(existsSync(join(REPOSITORY, "docs/spec/components/toast.json")), "the family toast has no spec file toast.json");
  const spec = JSON.parse(read("docs/spec/components/toast.json")).components.find((component) => component.name === "toastMore");
  assert.ok(spec !== undefined, "toast.json has no toastMore");
  assert.equal(spec.role, "button");
  assert.deepEqual(spec.params, [{ name: "name", kind: "element" }, { name: "text", kind: "text" }, TONE]);
  assert.deepEqual(spec.parts, { kind: "button", text: "text" });
  // The count is an object of the top layer of the window (docs/spec/native-surfaces.md#top-layer).
  assert.deepEqual(spec.look, { scale: "text-caption-at-base", wrap: "none", color: "tone", fill: "tone", padding: ["u-0", "toast-more-pad-x"], radius: "toast-line-h",
    topItem: true });
  assert.deepEqual(spec.states, []);
  assert.equal(spec.targets.page.class, "toast__more");
  assert.match(read("packages/workbench/notice-view.js"), /toastMoreElement\(document, \{ name: "core\.toasts\.more", text: "" \}\)/);
  const css = read("packages/workbench/app.css");
  assert.doesNotMatch(css, /#toasts\[data-style="card"\] \.toast__more/);
  assert.doesNotMatch(css, /\.toast__more \{ border: 0;/);
  const go = read("packages/workbench-mygo/src/errors_screen.go");
  assert.match(go, /s\.toastMore\(c, "core\.toasts\.more", "core\.toasts\.list", text, tone, map\[string\]any\{"open": !s\.errors\.toastListOpen\}\)/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_errors.go"), /func drawToastCount\(/);
  assert.doesNotMatch(read("packages/workbench-gpuikit/src/components_errors.rs"), /pub fn toast_more\(/);
  assert.match(read("packages/workbench-gpuikit/src/screens.rs"), /ToastMore::new\(/);
});
