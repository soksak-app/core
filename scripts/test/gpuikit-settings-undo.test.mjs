// The undo toast of the settings tab in gpuikit (F1987-7.58, docs/spec/settings.md#saving-and-undo): the page and mygo keep the toast of
// the last change of the open tab for five seconds and run core.settings-tab.undo; gpuikit kept no such state, so its foot never showed
// the toast. Hosts complete each other: gpuikit keeps the same state, runs the same command and draws the toast in its foot.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const GPUIKIT = "packages/workbench-gpuikit/src/";

test("gpuikit keeps the undo toast of the open settings tab, runs core.settings-tab.undo and draws the toast in its foot", () => {
  const undo = read(`${GPUIKIT}settings_undo.rs`);
  for (const part of ["pub const DELAY: Duration = Duration::from_millis(5000);", "pub fn undo_of(&self, command: &str, params: &Value, serial: u64) -> Option<Undo>",
    "pub fn command(&self) -> (&'static str, Value)", "pub fn quiet(key: &str) -> bool"]) assert.ok(undo.includes(part), `settings_undo.rs lacks ${part}`);
  const shell = read(`${GPUIKIT}shell.rs`);
  assert.ok(shell.includes("pub undo: Option<Undo>,"), "SettingsTab keeps no undo toast");
  assert.ok(shell.includes('SettingsTabUndo = "core.settings-tab.undo"') || read(`${GPUIKIT}commands.rs`).includes('SettingsTabUndo = "core.settings-tab.undo"'),
    "gpuikit does not run core.settings-tab.undo");
  assert.ok(shell.includes("fn show_undo("), "the shell does not show the undo toast with its deadline");
  const view = read(`${GPUIKIT}settings_tab_view.rs`);
  assert.ok(!/"바꾼 값은 바로 저장된다",\s*None::<Caption>/.test(view), "the foot of gpuikit never holds the undo toast");
  assert.ok(view.includes("ToastUndo::new("), "the foot of gpuikit does not draw ToastUndo");
});

// F1987-7.59: the undo toast keeps no timer of its own; it runs on the deadlines of the toasts (drive_toasts), which stand while the
// pointer is on it or the focus is in it (hold_toasts), and core.settings-tab reports it as undo {key, label, old, new}.
test("the gpuikit undo toast runs on the deadlines of the toasts and core.settings-tab reports it", () => {
  const shell = read(`${GPUIKIT}shell.rs`);
  assert.ok(!shell.includes("undo_expiry"), "the shell keeps a timer of its own for the undo toast");
  assert.ok(!shell.includes("settings_undo::DELAY"), "the shell times the undo toast apart from the toasts");
  assert.ok(shell.includes('"core.settings-tab" => Some(Ok(model.settings_tab_status()))'), "gpuikit reports no core.settings-tab");
  const toasts = read(`${GPUIKIT}toasts.rs`);
  assert.ok(toasts.includes("settings_undo::toast_id("), "the deadlines of the toasts do not hold the undo toast");
  const view = read(`${GPUIKIT}settings_tab_view.rs`);
  assert.ok(view.includes("point_toast("), "the undo toast does not hold its deadline under the pointer");
});
