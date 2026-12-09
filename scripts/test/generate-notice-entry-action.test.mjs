// The action of an entry of the notice center (F1987-7.56, docs/spec/host-parity.md#components-from-one-spec): the component toastAction of
// docs/spec/components/toast.json, which the page drew already by its class toast__action, so every host draws it from the spec.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("every host draws the action of a notice center entry as toastAction of the spec, and none by hand", () => {
  const view = read("packages/workbench/notice-view.js");
  assert.ok(!view.includes('noticeButton(document, "toast__action"'), "the page still draws the action of an entry by hand");
  assert.ok(/actions\.append\(toastActionElement\(document, \{ name: "core\.notices\.action", text: action\.label \}\)\)|const button = toastActionElement\(document, \{ name: "core\.notices\.action", text: action\.label \}\);\n\s+bind\(button, action\.command, action\.params \?\? \{\}\);\n\s+actions\.append\(button\);/.test(view),
    "the page does not draw toastAction for an entry");
  const go = read("packages/workbench-mygo/src/notice_center_draw.go");
  assert.ok(go.includes("s.toastAction(c, \"core.notices.action\", action.Command, action.Label, toast.id, action.Params)"), "mygo does not draw toastAction for an entry");
  assert.ok(!go.includes('noticeTextButton(c, s.binder.Press(c, "core.notices.action"'), "mygo still draws the action of an entry by hand");
  const screens = read("packages/workbench-gpuikit/src/screens.rs");
  assert.ok(!screens.includes("NoticeButton::Action"), "gpuikit still draws the action of an entry by hand");
  assert.ok(!read("packages/workbench-gpuikit/src/components_notice.rs").includes("NoticeButton::Action =>"), "gpuikit still keeps the hand look of an entry action");
  assert.ok(/fn center_entry[\s\S]*ToastAction::new\(/.test(screens), "gpuikit does not draw ToastAction for an entry");
  const part = JSON.parse(read("docs/spec/component-inventory.json")).parts.find((each) => each.name === "noticeEntryAction");
  assert.equal(part?.spec, "toastAction");
});
