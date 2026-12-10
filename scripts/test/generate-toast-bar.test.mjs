// The bar of the remaining time of a toast (F1987-6.34, docs/spec/host-parity.md#components-from-one-spec): a new part kind countdown, a
// bar along the bottom edge of its holder that shrinks from the share left of its full width to none over the time left and stands while
// the holder is held, and that no host draws while the motion is reduced; the head row of a toast, a row whose items align at the start;
// and the mark of a toast, which stands still under reduced motion in gpuikit too. Each is a component of docs/spec/components/toast.json
// that the page, mygo and gpuikit draw (docs/spec/notifications.md#toasts).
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

/** A countdown of the family toast: the share left, the time left in milliseconds, the hold and the color of its holder. */
const sampleBar = (change = {}) => ({
  name: "sampleBar",
  family: "toast",
  summary: "a sample bar",
  element: null,
  role: null,
  params: [
    { name: "left", kind: "fraction" },
    { name: "time", kind: "number" },
    { name: "held", kind: "flag" },
    { name: "color", kind: "color" },
  ],
  parts: { kind: "countdown", left: "left", time: "time", hold: "held" },
  look: { height: "toast-bar", color: "color", opacity: "toast-bar-opacity" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-bar" } },
  ...change,
});

/** A row of the family toast whose items align at the start, as the head of a toast holds its mark at the first line of its title. */
const sampleHead = (change = {}) => ({
  name: "sampleHead",
  family: "toast",
  summary: "a sample head",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { gap: "toast-gap", align: "start" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-head" } },
  ...change,
});

/** The components that the reader gives for component, or the message of its error, so a refusal fails by assertion. */
const readOne = (component) => {
  try {
    return readSpec({ components: [component] }, DECLARATION);
  } catch (error) {
    return `the reader refused: ${error.message}`;
  }
};
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
/** The text that a writer gives for component, or the message of its error, so a writer that cannot draw it fails by assertion. */
const written = (target, component, index = 0) => {
  try {
    return writerOf(target, index)(component);
  } catch (error) {
    return `the writer failed: ${error.message}`;
  }
};
const readFirst = (component) => {
  const out = readOne(component);
  assert.ok(Array.isArray(out), out);
  return out[0];
};
const holds = (out, lines, where) => assert.ok(out.includes(lines.join("\n")), `${where} lacks:\n${lines.join("\n")}\n--- in ---\n${out}`);

test("the reader takes a countdown of a fraction left, a number of time and a flag of hold, and refuses the rest", () => {
  readFirst(sampleBar());
  const refused = (component, refusal) => assert.match(String(readOne(component)), refusal);
  refused(sampleBar({ element: "left" }), /a countdown has no element name/);
  refused(sampleBar({ role: "progressbar" }), /a countdown has no role|the role progressbar needs a progress part/);
  refused(sampleBar({ parts: { kind: "countdown", left: "time", time: "time", hold: "held" } }), /its countdown shrinks from time, which is no fraction parameter/);
  refused(sampleBar({ parts: { kind: "countdown", left: "left", time: "left", hold: "held" } }), /its countdown runs for left, which is no number parameter/);
  refused(sampleBar({ parts: { kind: "countdown", left: "left", time: "time", hold: "color" } }), /its countdown stands by color, which is no flag parameter/);
  refused(sampleBar({ look: { height: "toast-bar", color: "color" } }), /the look of a countdown needs a height, a color and an opacity/);
  refused(sampleBar({ look: { height: "toast-bar", color: "color", opacity: "toast-bar-opacity", radius: "r-2" } }), /the look has the unknown field radius/);
  refused(sampleBar({ states: [{ state: "hover", look: { color: "fg" } }] }), /a countdown has no state/);
});

// The page runs one CSS animation from the share left to none over the time left, which stands while the bar is held or its holder is
// under the pointer or holds the focus, and which no rule draws while the motion is reduced.
test("a countdown of the page is a div that an animation shrinks from the share left over the time left, and reduced motion hides", () => {
  const component = readFirst(sampleBar());
  const factory = written("page", component);
  holds(factory, [
    "export function sampleBarElement(doc, { left, time, held = false } = {}) {",
    '  const el = doc.createElement("div");',
    '  el.className = "sample-bar";',
    "  if (left === null) el.hidden = true;",
    '  else el.style.setProperty("--countdown-left", String(Math.min(Math.max(left, 0), 1)));',
    "  el.style.animationDuration = `${time}ms`;",
    '  if (held) el.dataset.held = "";',
    "  return el;",
    "}",
  ], "the page factory");
  assert.equal(written("page", component, 1), [
    ".sample-bar{position:absolute;left:0;right:0;bottom:0;height:var(--toast-bar);background:currentColor;opacity:var(--toast-bar-opacity);transform-origin:left;animation:sampleBar-countdown linear forwards}",
    ".sample-bar[data-held],:hover > .sample-bar,:focus-within > .sample-bar{animation-play-state:paused}",
    "@keyframes sampleBar-countdown{from{transform:scaleX(var(--countdown-left))}to{transform:scaleX(0)}}",
    "@media (prefers-reduced-motion: reduce){:root:not([data-reduce-motion]) .sample-bar{display:none}}",
    ':root[data-reduce-motion="true"] .sample-bar{display:none}',
  ].join("\n"));
});

test("a countdown of mygo draws the share left now and keeps frames coming while it runs, and nothing while the motion is reduced", () => {
  const out = written("mygo", readFirst(sampleBar()));
  holds(out, [
    "func (s *Shell) sampleBar(c *ui.Context, left *float64, time float64, held bool, color ui.Color) {",
    "\tif left == nil || effectiveReduceMotion(s.reduceMotionOverride(), c.Preferences().ReduceMotion) {",
    "\t\treturn",
    "\t}",
    "\tshare := float32(min(max(*left, 0), 1))",
    '\tui.Box(c).Absolute().Left(0).Bottom(0).WidthPercent(share * 100).Height(s.metrics.toastBar).Background(color).Opacity(float32(s.options.Declared.ChromeNumber("toast-bar-opacity", "")))',
    "\tif !held && time > 0 {",
    "\t\tc.AnimationFrame()",
    "\t}",
    "}",
  ], "mygo");
});

test("a countdown of gpuikit draws the share left now and asks for frames while it runs, and nothing while the motion is reduced", () => {
  const out = written("gpuikit", readFirst(sampleBar()));
  holds(out, ["pub struct SampleBar {", "    left: Option<f32>,", "    time: f32,", "    held: bool,", "    color: Rgba,", "    look: FrameLook,", "}"], "gpuikit");
  holds(out, [
    "    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {",
    "        let Some(left) = self.left else {",
    "            return div();",
    "        };",
    "        if crate::components::reduce_motion(window, cx) {",
    "            return div();",
    "        }",
    "        if !self.held && self.time > 0. {",
    "            window.request_animation_frame();",
    "        }",
    "        div()",
    "            .absolute()",
    "            .left_0()",
    "            .bottom_0()",
    "            .w(relative(left.clamp(0., 1.)))",
    '            .h(self.look.length("toast-bar"))',
    "            .bg(self.color)",
    '            .opacity(declarations().number("toast-bar-opacity"))',
    "    }",
  ], "gpuikit");
});

// The mark of a progress toast turns, and stands still while the motion is reduced in every host: gpuikit reads the override of the window
// and else the platform value that gpui_base reads into App::reduce_motion.
test("a turning mark of gpuikit stands still while the motion of its window is reduced", () => {
  const mark = readFirst({
    name: "sampleMark", family: "toast", summary: "a sample mark", element: null, role: null,
    params: [{ name: "icon", kind: "icon" }, { name: "turning", kind: "flag" }],
    parts: { kind: "mark", icon: "icon", turn: "turning" },
    look: { size: "notice-glyph", stroke: "icon", color: "focus" },
    states: [], behaviors: [], targets: { page: { class: "sample-mark" } },
  });
  const out = written("gpuikit", mark);
  holds(out, ["    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {"], "gpuikit");
  holds(out, ["        if !self.turning || crate::components::reduce_motion(window, cx) {",
    "            return div().flex_none().child(icon).into_any_element();", "        }"], "gpuikit");
  const components = read("packages/workbench-gpuikit/src/components.rs");
  assert.match(components, /pub fn reduce_motion\(window: &Window, cx: &App\) -> bool \{/);
  assert.match(components, /pub fn set_reduce_motion\(window: &mut Window, payload: &Value, cx: &mut App\) \{/);
  assert.match(read("packages/workbench-gpuikit/src/app.rs"), /"motion" => \{/);
  assert.match(read("packages/host/gpuikit/src/host.rs"), /gpui_kit::base::apply_system_reduce_motion\(cx\);/);
});

test("a row may align its items at the start: flex-start on the page, ui.Start in mygo and items_start in gpuikit", () => {
  const row = readFirst(sampleHead());
  assert.match(written("page", row, 1), /^\.sample-head\{display:flex;align-items:flex-start;gap:var\(--toast-gap\)\}$/);
  assert.match(written("mygo", row), /ui\.Row\(c\)\.AlignItems\(ui\.Start\)\.Gap\(s\.metrics\.toastGap\)\.Children\(children\)/);
  holds(written("gpuikit", row), ["        div()", "            .flex()", "            .items_start()", '            .gap(self.look.length("toast-gap"))'], "gpuikit");
  // A row may align at the end and stretch too (F1987-6.61), so only another word is refused.
  assert.match(String(readOne(sampleHead({ look: { align: "middle" } }))), /the look align middle is not center, start, end or stretch/);
});

/** The components of toast.json by name. */
const toastSpec = () => Object.fromEntries(JSON.parse(read("docs/spec/components/toast.json")).components.map((component) => [component.name, component]));

test("the bar and the head of a toast are the components toastBar and toastHead of toast.json", () => {
  const spec = toastSpec();
  assert.deepEqual(spec.toastBar?.parts, { kind: "countdown", left: "left", time: "time", hold: "held" });
  assert.deepEqual(spec.toastBar?.look, { height: "toast-bar", color: "color", opacity: "toast-bar-opacity" });
  assert.equal(spec.toastBar?.targets?.page?.class, "toast__bar");
  assert.deepEqual(spec.toastHead?.parts, { kind: "row", children: "children" });
  assert.deepEqual(spec.toastHead?.look, { gap: "toast-gap", align: "start" });
  assert.equal(spec.toastHead?.targets?.page?.class, "toast__head");
});

test("the page, mygo and gpuikit draw the bar and the head of a toast by the spec, and gpuikit keeps the deadline of each toast", () => {
  const view = read("packages/workbench/notice-view.js");
  for (const factory of ["toastBarElement", "toastHeadElement"]) assert.match(view, new RegExp(`${factory}\\(`), `notice-view.js does not call ${factory}`);
  const notice = read("packages/workbench/components-notice.js");
  for (const hand of ["noticeToastBar", "runToastBar", "noticeToastHead"]) assert.doesNotMatch(notice, new RegExp(`export function ${hand}\\(`), `${hand} stays by hand`);
  const css = read("packages/workbench/app.css");
  for (const rule of [/^\.toast__bar \{/m, /^\.toast__head \{/m, /@keyframes toast-bar /, /^\.toast:hover \.toast__bar/m]) assert.doesNotMatch(css, rule, `app.css keeps the hand rule ${rule}`);
  const go = read("packages/workbench-mygo/src/errors_screen.go");
  for (const call of [/s\.toastBar\(c, /, /s\.toastHead\(c, /]) assert.match(go, call, `errors_screen.go lacks ${call}`);
  assert.match(go, /full int64/, "a toast of mygo keeps the full span of its bar");
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  for (const type of ["ToastBar", "ToastHead"]) assert.match(screens, new RegExp(`${type}::new\\(`), `screens.rs does not draw ${type}`);
  assert.ok(!read("packages/workbench-gpuikit/src/components_errors.rs").includes("pub fn toast_head("), "components_errors.rs keeps toast_head");
  const toasts = read("packages/workbench-gpuikit/src/toasts.rs");
  assert.doesNotMatch(toasts, /"remaining": null/, "core.toasts of gpuikit reports no remaining time");
  assert.match(toasts, /pub struct Deadline \{/);
  assert.match(toasts, /pub fn hold_toast\(&mut self, id: &str, held: bool, now: Instant\)/);
  assert.match(toasts, /pub fn expire_toasts\(&mut self, now: Instant\)/);
});
