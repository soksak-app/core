// The mark of a toast is the icon of its kind drawn from the spec on every host (docs/spec/notifications.md#notices, F1987-16): the
// mark toastMark draws notice-<kind>, info and progress in the rail and the other kinds in their tokens, and turns the ring of a
// progress toast once in spinner-turn unless the motion is reduced (F1987-6.33). A toast shows the icon
// (docs/spec/notifications.md#toasts), so mygo and gpuikit draw it before the title as the page does.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const page = read("../../packages/workbench/components-notice.js");
const view = read("../../packages/workbench/notice-view.js");
const css = read("../../packages/workbench/app.css");
const go = read("../../packages/workbench-mygo/src/components_errors.go");
const goScreen = read("../../packages/workbench-mygo/src/errors_screen.go");
const rust = read("../../packages/workbench-gpuikit/src/components_errors.rs");
const rustScreen = read("../../packages/workbench-gpuikit/src/screens.rs");

/** The generated block of name in source. */
function block(source, name) {
  const match = source.match(new RegExp(`generated:begin ${name} [\\s\\S]*?generated:end ${name}[^\\n]*\\n`));
  assert.ok(match, `no block ${name}`);
  return match[0];
}

/** The text of source outside its generated blocks. */
const hand = (source) => source.replace(/[^\n]*generated:begin [\s\S]*?generated:end [^\n]*\n/g, "");

/** The body of the function or method that starts at head in source, up to the next line that closes a top-level block. */
function body(source, head) {
  const start = source.indexOf(head);
  assert.ok(start >= 0, `no ${head}`);
  return source.slice(start, source.indexOf("\n}\n", start));
}

test("the spec draws the mark of a toast in the rail and turns the ring of progress", () => {
  const spec = JSON.parse(read("../../docs/spec/components/toast.json"));
  const mark = spec.components.find((component) => component.name === "toastMark");
  assert.ok(mark, "no toastMark in toast.json");
  assert.equal(mark.parts.kind, "mark");
  const kind = mark.params.find((param) => param.name === mark.look.color);
  assert.equal(kind.default, "rail");
  assert.deepEqual(kind.tones, { success: "ok", warning: "warn", error: "no" });
  assert.equal(mark.params.find((param) => param.name === mark.parts.turn).kind, "flag");
});

test("the page draws the mark of a toast from the generated factory, by the kind of each fill", () => {
  assert.match(body(view, "  function fill("), /toastMarkElement\(document, markOf\(notice\.kind\)\)/);
  assert.match(view, /function markOf\(kind\) \{\n  return \{ icon: glyphOf\(kind\), kind, turning: kind === "progress" \};/);
  assert.doesNotMatch(view, /noticeToastMark/);
  assert.doesNotMatch(page, /export function noticeToastMark/);
  assert.doesNotMatch(hand(css), /\.toast__mark\{/);
  const rules = block(css, "toastMark");
  assert.match(rules, /\.toast__mark\{[^}]*color:var\(--rail\)\}/);
  assert.match(rules, /\.toast__mark\[data-kind="error"\]\{color:var\(--no\)\}/);
  assert.match(rules, /:root\[data-reduce-motion="true"\] \.toast__mark\[data-turning\] > svg\{animation:none\}/);
  assert.match(block(page, "toastMark"), /export function toastMarkElement\(doc, \{ icon, kind = null, turning = false \} = \{\}\)/);
});

test("mygo draws the mark of a toast before its title from the generated method", () => {
  assert.match(body(goScreen, "func (s *Shell) drawErrorToasts("), /s\.toastMark\(c, s\.toastMarkIcon\(row\.kind\), row\.kind, row\.kind == "progress"\)/);
  assert.match(block(go, "toastMark"), /func \(s \*Shell\) toastMark\(c \*ui\.Context, icon, kind string, turning bool\) ui\.Element \{/);
});

test("gpuikit draws the mark of a toast before its title from the generated component", () => {
  assert.match(body(rustScreen, "pub fn error_toasts("), /ToastMark::new\(\s*format!\("notice-\{\}", toast\.kind\),\s*toast\.kind\.clone\(\),\s*toast\.kind == "progress",/);
  assert.match(block(rust, "toastMark"), /pub struct ToastMark \{/);
});
