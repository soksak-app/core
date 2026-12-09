// The hold of a toast by the keyboard focus in gpuikit (F1987-7.52, docs/spec/notifications.md#toasts): the timer of a shown toast
// pauses while the pointer is over it or while it holds the keyboard focus. The page holds it by :hover and :focus-within, mygo by
// Hovered() || FocusWithin(); gpuikit held it by the pointer only. The shell now keeps the toasts under the pointer apart from the hold,
// gives each toast a focus handle that its element tracks, and holds a toast while the pointer is on it or the focus is in it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the gpuikit shell holds a toast while the pointer is on it or it holds the keyboard focus", () => {
  const shell = read("packages/workbench-gpuikit/src/shell.rs");
  assert.ok(shell.includes("toast_pointer: Vec<String>,"), "the shell keeps no toasts under the pointer");
  assert.ok(shell.includes("pub fn point_toast(&mut self, id: &str, on: bool, cx: &mut Context<Self>)"), "the shell has no point_toast");
  assert.ok(shell.includes("fn hold_toasts(&mut self, window: &mut Window, cx: &mut Context<Self>)"), "the shell has no hold_toasts");
  assert.ok(shell.includes("handle.contains_focused(window, cx)"), "hold_toasts reads no keyboard focus of a toast");
  // The holds are read before the deadlines are driven, so a toast that takes the focus stands at once.
  const render = shell.slice(shell.indexOf("fn render(&mut self, window: &mut Window, cx: &mut Context<Self>)"));
  const hold = render.indexOf("self.hold_toasts(window, cx);"), drive = render.indexOf("self.drive_toasts(cx);");
  assert.ok(hold >= 0 && hold < drive, "render does not hold the toasts before it drives their deadlines");
  assert.ok(shell.includes("pub fn toast_focus(&self, id: &str) -> Option<&FocusHandle>"), "the shell gives no focus handle of a toast");
});

test("each gpuikit toast tracks its focus handle and reports the pointer to the shell", () => {
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  assert.ok(screens.includes("shell.point_toast(&id, *hovered, cx)"), "a toast does not report the pointer through point_toast");
  assert.ok(!screens.includes("shell.hold_toast(&id, *hovered, cx)"), "a toast still holds itself by the pointer alone");
  // One holder tracks the focus handle of a toast, and the card and the line forms both hold their toasts in it.
  assert.ok(screens.includes("Some(handle) => held.track_focus(handle),"), "the holder of a toast tracks no focus handle");
  assert.ok((screens.match(/holder\(toast\)/g) ?? []).length >= 2, "the card and the line toasts are not held by the holder");
});
