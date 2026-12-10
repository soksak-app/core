// The row of a Status is an item of its list: each row of the box carries the role listitem, and the box keeps the role list
// (docs/spec/settings.md#status, F1987-8.85).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

test("each row of a Status is a listitem of its list", async () => {
  const dom = new JSDOM("<!doctype html><body></body>", { url: "http://localhost/" });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  try {
    const { status } = await import("../settings-components.js");
    const rows = [
      { key: "path", badge: { text: "설치됨", tone: "ok" }, title: "명령 경로", path: "/usr/local/bin/sok" },
      { key: "skill", badge: { text: "다름", tone: "warn" }, title: "스킬", path: "~/.claude/skills/soksak"},
    ];
    const box = status({ rows, label: "연동 상태" });
    const items = [...box.querySelectorAll(".set-status__row")];
    assert.equal(items.length, 2);
    assert.deepEqual(items.map((item) => item.getAttribute("role")), ["listitem", "listitem"]);
    assert.equal(box.getAttribute("role"), "list");
  } finally {
    dom.window.close();
  }
});
