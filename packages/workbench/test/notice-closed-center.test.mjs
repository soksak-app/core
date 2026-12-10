// While the center is closed, a change of a notice copies no list of the entries for a view: the bell reads its unread count and its
// problem flag in place, and the center is drawn only while it is open (docs/spec/notifications.md#notice-center).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { registry } from "../exposure.js";
import { createBell, mountNoticeView } from "../notice-view.js";
import { createNotices } from "../notices.js";
import { beginSettings } from "../settings.js";

registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);

// The reads of the store that copy every entry.
const COPIES = ["entries", "status", "records", "persistable"];

// A store whose copying reads are counted; every other member is the store's own.
function counted(store) {
  const calls = [];
  const proxy = new Proxy(store, {
    get(target, key, receiver) {
      const value = Reflect.get(target, key, receiver);
      if (typeof value !== "function") return value;
      return (...args) => {
        if (COPIES.includes(key)) calls.push(key);
        return value.apply(target, args);
      };
    },
  });
  return { proxy, calls };
}

test("a redraw of the view and the bell while the center is closed copies no list of the entries", (t) => {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  const { document } = dom.window;
  Object.assign(globalThis, { window: dom.window, document });
  beginSettings({ common: {}, projects: [] }, null);
  const store = createNotices({ settings: (key) => ({ noticeCenterStyle: "popover" })[key] ?? false, view: globalThis, log: () => {}, onChange: () => {} });
  for (let index = 0; index < 50; index += 1) store.show({ kind: "info", title: `built ${"x".repeat(index + 1)}`, text: "run" });
  store.show({ kind: "error", title: "failed" });
  const { proxy, calls } = counted(store);
  const bell = createBell(document, proxy);
  document.body.append(bell);
  const view = mountNoticeView(document, proxy);
  calls.length = 0;
  view.redraw();
  bell.refresh();
  assert.deepEqual(calls, [], "a closed center copied the entries");
  assert.equal(bell.querySelector(".notice-bell__count").textContent, "51", "the bell still counts the unread entries");
  // The tone problem is the tone of the count badge (chromeBellCount), which the bell holds.
  assert.equal(bell.querySelector(".notice-bell__count").dataset.tone, "problem");
  proxy.toggle();
  view.redraw();
  assert.ok(document.querySelector("[data-expose='core.notices.panel']"), "an open center is drawn");
});
