// The mark of a toast is the icon of its kind drawn from the spec on every host (docs/spec/notifications.md#notices, F1987-16): the
// component toastMark chooses notice-<kind> from the table of the spec, draws info and progress in the rail and the other kinds in
// their tokens, and turns the ring of a progress toast once in spinner-turn unless the motion is reduced. A toast shows the icon
// (docs/spec/notifications.md#toasts), so mygo and gpuikit draw it before the title as the page does.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const page = read("../components-notice.js");
const view = read("../notice-view.js");
const css = read("../app.css");
const go = read("../../workbench-mygo/src/components_errors.go");
const goScreen = read("../../workbench-mygo/src/errors_screen.go");
const rust = read("../../workbench-gpuikit/src/components_errors.rs");
const rustScreen = read("../../workbench-gpuikit/src/screens.rs");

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

test("the spec chooses notice-<kind> for the mark of a toast and turns the ring of progress", () => {
  const spec = JSON.parse(read("../../../docs/spec/components/toast.json"));
  const mark = spec.components.find((component) => component.name === "toastMark");
  assert.ok(mark, "no toastMark in toast.json");
  assert.equal(mark.parts.kind, "icon");
  for (const kind of ["success", "info", "warning", "error", "progress"]) assert.equal(mark.parts.icons[kind], `notice-${kind}`);
  assert.deepEqual(mark.parts.turn, { value: "progress", period: "spinner-turn" });
  assert.equal(mark.look.color, "rail");
});

test("the page draws the mark of a toast from the generated factory, by the kind of each fill", () => {
  assert.match(body(view, "  function fill("), /toastMarkElement\(document, \{ kind: notice\.kind, iconOf: designIcon \}\)/);
  assert.doesNotMatch(view, /noticeToastMark/);
  assert.doesNotMatch(page, /export function noticeToastMark/);
  assert.doesNotMatch(hand(css), /\.toast__mark/);
  const rules = block(css, "toastMark");
  assert.match(rules, /\.toast__mark\{[^}]*color:var\(--rail\)\}/);
  assert.match(rules, /\.toast__mark\[data-kind="error"\]\{color:var\(--no\)\}/);
  assert.match(rules, /:root\[data-reduce-motion="true"\] \.toast__mark\[data-kind="progress"\] > svg\{animation:none\}/);
  assert.match(block(page, "toastMark"), /export function toastMarkElement\(doc, \{ kind, iconOf \}\)/);
});

test("mygo draws the mark of a toast before its title from the generated method", () => {
  assert.match(body(goScreen, "func (s *Shell) drawErrorToasts("), /s\.toastMark\(c, row\.status\.Kind\)/);
  assert.match(block(go, "toastMark"), /func \(s \*Shell\) toastMark\(c \*ui\.Context, kind string\) ui\.Element \{/);
});

test("gpuikit draws the mark of a toast before its title from the generated component", () => {
  assert.match(body(rustScreen, "pub fn error_toasts("), /ToastMark::new\(\s*draw\.frame,\s*toast\.kind\.clone\(\),\s*draw\.reduce_motion,\s*toast\.id\.clone\(\),?\s*\)/);
  assert.match(block(rust, "toastMark"), /pub struct ToastMark \{/);
});
