// The notice line of a sidebar from the spec (F1987-10.01, docs/spec/notifications.md#sidebar-notice): the status line of a sidebar shows
// its newest notice as noticeCardLine of docs/spec/components/notice.json, the element core.card.notice keyed by its sidebar, of the role
// alert for an error and status otherwise, with the parts noticeCard* in the page, mygo and gpuikit.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { coverage } from "../component-coverage.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const INVENTORY = JSON.parse(read("docs/spec/component-inventory.json"));

// body returns the text of the function or method named symbol in the source text, up to its closing brace at the start of a line.
const body = (source, start) => {
  const at = source.indexOf(start);
  assert.notEqual(at, -1, `missing ${start}`);
  return source.slice(at, source.indexOf("\n}", at));
};

test("the sidebar notice line is noticeCardLine of the spec", () => {
  const part = INVENTORY.parts.find((p) => p.name === "noticeSidebarLine");
  assert.equal(part.spec, "noticeCardLine");
  const row = coverage(INVENTORY, read).find((p) => p.name === "noticeSidebarLine");
  assert.deepEqual(row.hosts, { page: "spec", mygo: "spec", gpuikit: "spec", plugin: "none" });
});

test("each host draws the sidebar notice through noticeCardLine keyed by its sidebar", () => {
  assert.match(body(read("packages/workbench/sidebar-sections.js"), "function paintFooter"), /cardNoticeLine\(document, notificationStore\(\), notice, null, sidebar\)/);
  assert.match(read("packages/workbench/notice-view.js"), /line\.dataset\.item = item/);
  const mygo = body(read("packages/workbench-mygo/src/notice_center_draw.go"), "func (s *Shell) sidebarNoticeLine(");
  assert.match(mygo, /s\.drawNoticeLine\(c, sidebar, notice\.title, notice\)/);
  assert.match(body(read("packages/workbench-mygo/src/notice_center_draw.go"), "func (s *Shell) drawNoticeLine("), /s\.noticeCardLine\(c, "core\.card\.notice", key, label, toast\.kind/);
  const gpuikit = body(read("packages/workbench-gpuikit/src/components_sidebar.rs"), "pub fn sidebar_notice_line(");
  assert.match(gpuikit, /NoticeCardLine::new\(\s*binder\.clone\(\),\s*"core\.card\.notice",\s*sidebar/);
  assert.match(gpuikit, /NoticeCardClose::new/);
  assert.doesNotMatch(gpuikit, /look\.warn/);
});
