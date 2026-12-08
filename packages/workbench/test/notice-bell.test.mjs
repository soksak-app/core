// The bell of the title bar (docs/spec/notifications.md#bell): the count of unread notices, the error token while an unread notice is a
// warning or an error and the accent otherwise, and the tooltip.
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { registry } from "../exposure.js";
import { createBell } from "../notice-view.js";
import { createNotices } from "../notices.js";

// The bell runs core.notices.toggle, the one command this test needs.
registry.declare("core", { status: [], element: [], commands: [{
  name: "core.notices.toggle", description: "Opens or closes the center.", params: { type: "object", properties: {} }, result: { type: "null" },
}] });

function fixture(t) {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  const store = createNotices({ settings: () => "popover", view: globalThis, log: () => {}, onChange: () => {} });
  const bell = createBell(dom.window.document, store);
  return { store, bell, count: () => bell.querySelector(".notice-bell__count") };
}

test("the bell shows the unread count in the accent, and in the error token while an unread notice is a warning or an error", (t) => {
  const { store, bell, count } = fixture(t);
  bell.refresh();
  assert.equal(count().hidden, true, "no number while every notice is read");
  assert.equal(bell.title, "알림 센터");
  store.show({ kind: "info", title: "built" });
  bell.refresh();
  assert.equal(count().textContent, "1");
  assert.equal(bell.dataset.tone, "accent");
  assert.equal(bell.title, "알림 센터, 읽지 않음 1개");
  store.show({ kind: "warning", title: "waits" });
  bell.refresh();
  assert.equal(count().textContent, "2");
  assert.equal(bell.dataset.tone, "problem");
});

// The count is the .tb-n of the design (docs/design/settings-projects-plugins.html line 90) in the tone of the spec: a pill of the
// height bell-count-h at bell-count-offset over the corner of the bell, its text at bell-count-text and bell-count-weight with the
// padding bell-count-pad and the radius bell-count-r, filled with the accent rail and its text acc-fg, or the error token no while an unread problem is shown.
test("the bell count is the design pill in rail, or in no while an unread problem is shown", async () => {
  const { readFile } = await import("node:fs/promises");
  const css = await readFile(new URL("../app.css", import.meta.url), "utf8");
  const declarations = (selector) => {
    const rule = new RegExp(`(?:^|\\n)${selector.replace(/[.[\]="]/g, "\\$&")}\\s*\\{([^}]*)\\}`).exec(css);
    assert.ok(rule, `app.css has no rule ${selector}`);
    return Object.fromEntries(rule[1].split(";").map((item) => item.trim()).filter(Boolean).map((item) => {
      const at = item.indexOf(":");
      return [item.slice(0, at).trim(), item.slice(at + 1).trim()];
    }));
  };
  const count = declarations(".notice-bell__count");
  assert.equal(count.top, "var(--bell-count-offset)");
  assert.equal(count.right, "var(--bell-count-offset)");
  assert.equal(count["min-width"], "var(--bell-count-h)");
  assert.equal(count.height, "var(--bell-count-h)");
  assert.equal(count["line-height"], "var(--bell-count-h)");
  assert.equal(count.padding, "0 var(--bell-count-pad)");
  assert.equal(count["border-radius"], "var(--bell-count-r)");
  assert.equal(count["font-size"], "var(--bell-count-text)");
  assert.equal(count["font-weight"], "var(--bell-count-weight)");
  assert.equal(count.background, "var(--rail)");
  assert.equal(count.color, "var(--acc-fg)");
  assert.equal(declarations('.notice-bell[data-tone="problem"] .notice-bell__count').background, "var(--no)");
  const { chrome } = JSON.parse(await readFile(new URL("../workbench.json", import.meta.url), "utf8"));
  assert.deepEqual(
    ["bell-count-h", "bell-count-offset", "bell-count-pad", "bell-count-r", "bell-count-text", "bell-count-weight"].map((name) => chrome[name]),
    ["14px", "-3px", "3px", "7px", "9.5px", "600"],
  );
});
