// The occurrences of an error shown as toasts: equal text from two origins shares one toast, each recovery leaves the other origin's error
// open, and a dismissed occurrence reopens after its origin recovers. The error display runs on a notice store of the page clock
// (test/runtime/page-clock.js), so the remaining time moves only by `clock.advance`, not by the run time of the test.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { createErrorDisplay } from "../shown-errors.js";
import { showInstallErrors } from "../environment.js";
import { beginSettings, onSettingsChange } from "../settings.js";
import { createPageNotices } from "../tab-reports.js";
import { createPageClock } from "./runtime/page-clock.js";
import { connectSettingsWithAppearance } from "./support/settings-connect.mjs";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

function fixture(t) {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  const { document } = dom.window;
  // The settings install their values on the global document of the page.
  Object.assign(globalThis, { window: dom.window, document });
  beginSettings({ common: {}, projects: [] }, null);
  const clock = createPageClock();
  const view = {
    setTimeout: (callback, ms) => {
      const timer = { cancelled: false };
      clock.after(() => { if (!timer.cancelled) callback(); }, ms);
      return timer;
    },
    clearTimeout: (timer) => { timer.cancelled = true; },
  };
  const records = [];
  let display = null;
  const store = createPageNotices({
    view,
    now: clock.now,
    record: (level, line) => { if (level === "error") records.push(line); },
    onChange: () => display?.redraw(),
  });
  // The store follows the common settings as the page store does (tab-reports.js notificationStore).
  t.after(onSettingsChange(() => store.settingsChanged()));
  display = createErrorDisplay(document, store);
  return {
    document, clock, store,
    show: display.show, clear: display.withdraw, dismiss: display.dismiss, place: display.place, text: display.text,
    open: () => [...document.querySelectorAll("#toasts > .toast")].map((toast) => toast.querySelector(".toast__title").textContent),
    records: () => records,
  };
}

test("equal text from two origins shares a toast and records both occurrences", (t) => {
  const display = fixture(t);
  display.show("failed", " from layout", "layout");
  display.show("failed", " from activity", "activity tab");
  display.show("failed", " from layout", "layout");
  assert.deepEqual(display.open(), ["failed ×2"], "the merged notice reads its occurrence count (docs/spec/notifications.md#toasts)");
  assert.deepEqual(display.records(), ["workbench: failed from layout", "workbench: failed from activity"]);
});

test("recovering either origin leaves another origin's equal error open", (t) => {
  const display = fixture(t);
  // The second round merges into the entry of the first, so its count goes on (docs/spec/notifications.md#notices).
  for (const [first, second, title] of [["layout", "activity tab", "failed ×2"], ["activity tab", "layout", "failed ×4"]]) {
    display.show("failed", "", first);
    display.show("failed", "", second);
    display.clear(second);
    assert.deepEqual(display.open(), [title], `clearing ${second} removed the error of ${first}`);
    display.clear(first);
    assert.deepEqual(display.open(), []);
  }
});

test("a dismissed occurrence stays closed on repaint and can reopen after recovery", (t) => {
  const display = fixture(t);
  display.show("failed", " from layout", "layout");
  display.show("failed", " from activity", "activity tab");
  assert.equal(display.dismiss("failed"), true);
  display.show("failed", " from layout", "layout");
  display.show("failed", " from activity", "activity tab");
  assert.deepEqual(display.open(), []);
  assert.deepEqual(display.records(), ["workbench: failed from layout", "workbench: failed from activity"]);

  display.clear("activity tab");
  display.show("failed", " after activity recovered", "activity tab");
  assert.deepEqual(display.open(), ["failed ×3"], "the occurrence after recovery shows the entry again and counts");
  assert.deepEqual(display.records(), [
    "workbench: failed from layout", "workbench: failed from activity", "workbench: failed after activity recovered",
  ]);
});

test("a toast expires after four seconds across repaint and movement into a dialog", async (t) => {
  const display = fixture(t);
  const dismissal = await connectDismissal(t);
  const { document, clock } = display;
  const dialog = document.createElement("div");
  dialog.setAttribute("role", "dialog");
  document.body.append(dialog);
  await dismissal(true, 4);
  display.show("failed", "", "layout");
  clock.advance(2000);
  display.show("failed", "", "layout");
  display.place(dialog);
  assert.ok(dialog.querySelector(".toast"));
  clock.advance(1999);
  assert.deepEqual(display.open(), ["failed"]);
  clock.advance(1);
  assert.deepEqual(display.open(), []);
  assert.equal(display.text("layout"), "failed", "the occurrence remains current after the toast expires");
  display.show("failed", "", "layout");
  display.place(document.body);
  assert.deepEqual(display.open(), []);
  assert.deepEqual(display.records(), ["workbench: failed"]);
});

test("a cancelled toast timer leaves a later occurrence of the same text open", async (t) => {
  const display = fixture(t);
  const dismissal = await connectDismissal(t);
  const { clock } = display;
  await dismissal(true, 4);
  display.show("failed", "", "layout");
  clock.advance(1000);
  assert.equal(display.dismiss("failed"), true);
  display.clear("layout");
  display.show("failed", "", "layout");
  clock.advance(3000);
  assert.deepEqual(display.open(), ["failed ×2"]);
  clock.advance(1000);
  assert.deepEqual(display.open(), []);
  assert.deepEqual(display.records(), ["workbench: failed", "workbench: failed"]);
});

// Connects a settings store and returns the change of the two problem toast settings. The change goes through set, so the refresh of the
// settings applies the values and announces them to the notice store (docs/spec/notifications.md#toasts).
async function connectDismissal(t) {
  const memory = { common: {}, projects: [] };
  const settings = await import("../settings.js");
  await connectSettingsWithAppearance(t, settings.connectSettings, {
    snapshot: async () => structuredClone(memory),
    settings: async (id, values) => { memory.common = { ...memory.common, ...values }; },
    onChange: () => () => {},
  });
  return (autoDismissProblemToasts, problemToastDismissSeconds) => settings.set({ autoDismissProblemToasts, problemToastDismissSeconds }, "common", "test");
}

test("toasts default to manual stacking and live settings replace or cancel their deadlines", async (t) => {
  const display = fixture(t);
  const dismissal = await connectDismissal(t);
  const { clock } = display;
  display.show("earlier", "", "layout");
  display.show("later", "", "activity");
  clock.advance(5000);
  assert.deepEqual(display.open(), ["later", "earlier"], "the default is manual dismissal, newest first");
  assert.equal(display.dismiss("earlier"), true);
  assert.deepEqual(display.open(), ["later"], "one manual close leaves other toasts open");

  await dismissal(true, 5);
  clock.advance(3000);
  await dismissal(true, 2);
  clock.advance(1999);
  assert.deepEqual(display.open(), ["later"]);
  clock.advance(1);
  assert.deepEqual(display.open(), []);

  display.clear("activity");
  display.show("later", "", "activity");
  clock.advance(1000);
  await dismissal(false, 2);
  clock.advance(10000);
  assert.deepEqual(display.open(), ["later ×2"], "turning the switch off cancels an open toast's deadline");
  display.clear("layout");
  display.show("earlier", "", "layout");
  clock.advance(5000);
  assert.deepEqual(display.open(), ["earlier ×2", "later ×2"], "the newest toast is first");
  assert.deepEqual(display.records(), ["workbench: earlier", "workbench: later", "workbench: later", "workbench: earlier"]);
});

test("an error text longer than the title shows its first 120 characters as the title and keeps the whole text in the record", (t) => {
  const display = fixture(t);
  const long = `${"a".repeat(100)}${"b".repeat(40)}`;
  display.show(long, "", "layout");
  const [toast] = display.store.toasts();
  assert.equal(toast.title, `${"a".repeat(100)}${"b".repeat(20)}`, "the title is the first 120 characters of the text");
  assert.equal(display.store.notice(toast.id).text, "b".repeat(20), "the text is the rest of the line");
  assert.deepEqual(display.records(), [`workbench: ${long}`], "the application log keeps the text as it was reported");
});

test("an error line shows the text before its first colon as the title and its reason as the text (F1785)", (t) => {
  const display = fixture(t);
  const line = "installed plugin alpha 0.0.5 (@fixture/alpha): plugin alpha: settingsView is removed; a plugin declares its settings";
  display.show(line, "", "layout");
  const [toast] = display.store.toasts();
  assert.equal(toast.title, "installed plugin alpha 0.0.5 (@fixture/alpha)", "the title is the place of the error");
  assert.equal(display.store.notice(toast.id).text, "plugin alpha: settingsView is removed; a plugin declares its settings", "the text is the reason");
  assert.deepEqual(display.records(), [`workbench: ${line}`], "the application log keeps the line as it was reported");
});

test("an error line with no colon in its first 120 characters ends its title at a word and keeps the rest as the text (F1785)", (t) => {
  const display = fixture(t);
  const words = Array.from({ length: 30 }, (_, index) => `word${index}`).join(" ");
  display.show(words, "", "layout");
  const [toast] = display.store.toasts();
  assert.ok(toast.title.length <= 120 && words.startsWith(`${toast.title} `), `the title ${JSON.stringify(toast.title)} does not end at a word`);
  assert.equal(`${toast.title} ${display.store.notice(toast.id).text}`, words, "the title and the text hold the whole line");
});

test("each refused installed plugin is a notice of its own whose origin is that plugin, titled with the plugin and its version (F1785)", (t) => {
  const display = fixture(t);
  const errors = ["alpha", "beta"].map((id) => ({ plugin: id, text: `installed plugin ${id} 0.0.5 (@fixture/${id}): plugin ${id}: maker is required` }));
  showInstallErrors([...errors, { plugin: null, text: "installed plugins: plugins/installed.json: format must be 3" }], display.show);
  const shown = display.store.toasts().map((toast) => ({ title: toast.title, text: display.store.notice(toast.id).text, origin: display.store.notice(toast.id).origin }));
  assert.deepEqual(shown.toSorted((a, b) => a.title.localeCompare(b.title)), [
    { title: "installed plugin alpha 0.0.5 (@fixture/alpha)", text: "plugin alpha: maker is required", origin: "installed plugin alpha" },
    { title: "installed plugin beta 0.0.5 (@fixture/beta)", text: "plugin beta: maker is required", origin: "installed plugin beta" },
    { title: "installed plugins", text: "plugins/installed.json: format must be 3", origin: null },
  ]);
});
