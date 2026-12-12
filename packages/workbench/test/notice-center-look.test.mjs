// The notice center draws the head with icon buttons, the filter segment with the quiet switch, the item with its side column,
// the empty state and the foot.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { registry, installExposure } from "../exposure.js";
import { beginSettings } from "../settings.js";
import { errorToasts } from "../shown-errors.js";
import { notificationStore } from "../tab-reports.js";

const declared = JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8"));
installExposure(declared);
const invalid = (action) => action();
const handlers = {
  "core.notices.toggle": () => notificationStore().toggle(),
  "core.notices.filter": ({ filter }) => invalid(() => notificationStore().setFilter(filter)),
  "core.notices.read-all": () => notificationStore().readAll(),
  "core.notices.read": ({ id }) => invalid(() => notificationStore().read(id)),
  "core.notices.clear": ({ group }) => invalid(() => notificationStore().clear(group)),
  "core.notices.clear-all": () => notificationStore().clearAll(),
  "core.notices.close": ({ id }) => invalid(() => notificationStore().close(id)),
};
for (const [name, run] of Object.entries(handlers)) registry.command(name, run);

function fixture(t) {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  const { document } = dom.window;
  Object.assign(globalThis, { window: dom.window, document });
  beginSettings({ common: {}, projects: [] }, null);
  const store = notificationStore();
  store.clearAll();
  if (store.status().open) store.toggle();
  store.setFilter("all");
  errorToasts(document);
  return { document, store, center: () => document.querySelector(".notice-center") };
}

test("the head holds three icon buttons, read-all, settings and close, and no text button for read-all", (t) => {
  const { store, center, document } = fixture(t);
  store.show({ kind: "info", title: "one" });
  store.toggle();
  const readAll = center().querySelector('[data-expose="core.notices.read-all"]');
  assert.equal(readAll.textContent.trim(), "", "read-all is an icon button, without the text 모두 읽음");
  assert.equal(readAll.getAttribute("aria-label"), "모두 읽음으로");
  assert.equal(center().querySelector('[data-expose="core.notices.toggle"]').getAttribute("aria-label"), "알림 센터 닫기");
  assert.ok(document.querySelector('.notice-center [data-expose="core.notices.panel"]') || center().dataset.expose === "core.notices.panel");
});

test("the filter is a segment of three radio buttons, and the quiet control is a switch", (t) => {
  const { store, center } = fixture(t);
  store.show({ kind: "info", title: "one" });
  store.toggle();
  const segment = center().querySelector('[data-expose="core.notices.filters"]');
  assert.equal(segment.getAttribute("role"), "radiogroup");
  assert.deepEqual([...segment.querySelectorAll('[data-expose="core.notices.filter"]')].map((b) => [b.getAttribute("role"), b.dataset.key]),
    [["radio", "filter:all"], ["radio", "filter:problems"], ["radio", "filter:progress"]]);
  // The quiet control is the shared Toggle (controlsToggle) of the element core.notices.quiet.
  const quiet = center().querySelector("[data-expose=\"core.notices.quiet\"]");
  assert.equal(quiet.getAttribute("role"), "switch", "the quiet control is a switch of the do-not-disturb setting");
  assert.ok(quiet.getAttribute("aria-checked") === "true" || quiet.getAttribute("aria-checked") === "false");
});

test("an item has a side column with its time and a close control", (t) => {
  const { store, center } = fixture(t);
  store.show({ kind: "info", title: "one" });
  store.toggle();
  const side = center().querySelector(".notice-center__entry .notice-center__side");
  assert.ok(side, "the entry has a side column");
  assert.ok(side.querySelector("time"), "the side column holds the time");
  assert.ok(side.querySelector("button.toast__close[data-expose=\"core.notices.close\"]"), "the side column holds the close control of the entry");
});

test("an entry shows its close control only while its notice is shown", (t) => {
  const { store, center } = fixture(t);
  const id = store.show({ kind: "error", title: "one" });
  store.toggle();
  assert.ok(center().querySelector(`.notice-center__entry[data-id="${id}"] button[data-expose="core.notices.close"]`), "a shown notice has its close control");
  store.close(id);
  assert.equal(center().querySelector(`.notice-center__entry[data-id="${id}"] button[data-expose="core.notices.close"]`), null, "a closed notice has no close control");
  assert.ok(center().querySelector(`.notice-center__entry[data-id="${id}"]`), "the center entry remains after closing the notice");
});

test("with no entry the center shows the empty state, and the foot has the lifetime rule without a trailing period", (t) => {
  const { store, center } = fixture(t);
  store.toggle();
  assert.equal(center().querySelector(".notice-center__empty")?.textContent.trim(), "알림이 없다");
  const foot = center().querySelector(".notice-center__foot").textContent;
  assert.ok(foot.includes("오류는 지울 때까지, 나머지는 7일 동안 남는다"));
  assert.equal(foot.includes("남는다."), false, "the rule has no trailing period");
});

test("read-all is disabled while no notice is unread, and enabled while one is", (t) => {
  const { store, center } = fixture(t);
  store.show({ kind: "info", title: "one" });
  store.toggle();
  assert.equal(center().querySelector('[data-expose="core.notices.read-all"]').disabled, false, "an unread notice enables read-all");
  store.readAll();
  store.toggle();
  store.toggle();
  assert.equal(center().querySelector('[data-expose="core.notices.read-all"]').disabled, true, "no unread notice disables read-all");
});

test("read-all has the disabled look of the Button component in app.css", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  // The head buttons are noticeHeadButton of the spec, whose state disabled dims them (F1987-33.13).
  assert.match(css, /button\.notice-center__head-button:disabled\{opacity:var\(--button-disabled-opacity\);cursor:not-allowed\}/);
});
