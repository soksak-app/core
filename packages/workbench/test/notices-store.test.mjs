// The notice store (docs/spec/notifications.md): places, merging, redraws of origins, pauses, withdrawal, groups and the log lines.
import assert from "node:assert/strict";
import { test } from "node:test";
import { createNotices } from "../notices.js";

// Settings of the store, read by the store at each use; a test changes them through the object.
function fixture(overrides = {}) {
  const settingValues = { autoDismissProblemToasts: false, problemToastDismissSeconds: 5, quietToasts: false, noticeCenterStyle: "popover", ...overrides };
  const logs = [];
  let changes = 0;
  const store = createNotices({
    settings: (key) => settingValues[key],
    view: globalThis,
    log: (level, line) => logs.push([level, line]),
    onChange: () => { changes += 1; },
  });
  return { store, logs, settingValues, changes: () => changes };
}

test("an error is a notice of its origin: a redraw of the same text opens nothing and logs nothing", () => {
  const { store, logs } = fixture();
  const first = store.show({ kind: "error", title: "registry failed", text: "registry failed", origin: "home" });
  const again = store.show({ kind: "error", title: "registry failed", text: "registry failed", origin: "home" });
  assert.equal(again, first);
  assert.equal(store.toasts().length, 1);
  assert.deepEqual(logs, [["error", "workbench: registry failed"]]);
  store.withdrawOrigin("home");
  assert.equal(store.toasts().length, 0);
});

test("a closed occurrence stays closed on redraw, and the next occurrence of a changed origin opens a toast and a center entry", () => {
  const { store } = fixture();
  const id = store.show({ kind: "error", title: "a", text: "a", origin: "tab-1" });
  store.close(id);
  store.show({ kind: "error", title: "a", text: "a", origin: "tab-1" });
  assert.equal(store.toasts().length, 0, "the redraw of the closed occurrence leaves it closed");
  store.show({ kind: "error", title: "b", text: "b", origin: "tab-1" });
  assert.equal(store.toasts().length, 1);
  assert.equal(store.status().entries.length, 2, "the new occurrence adds a center entry; the closed one stays");
});

test("an occurrence with the kind and title of a shown notice merges into it and takes the newest text", () => {
  const { store, logs } = fixture();
  const id = store.show({ kind: "warning", title: "disk full", text: "first" });
  const merged = store.show({ kind: "warning", title: "disk full", text: "second" });
  assert.equal(merged, id);
  const [toast] = store.toasts();
  assert.equal(toast.title, "disk full ×2");
  assert.equal(toast.count, 2);
  assert.equal(store.status().entries[0].text, "second");
  assert.deepEqual(logs.map(([, line]) => line), ["notice warning: workbench: disk full", "notice warning: workbench: disk full ×2"]);
});

test("a success notice shows as a toast for four seconds and reports its remaining time", () => {
  const { store } = fixture();
  store.show({ kind: "success", title: "saved" });
  const [toast] = store.toasts();
  assert.ok(toast.remaining <= 4000 && toast.remaining > 3000, `remaining ${toast.remaining}`);
});

test("the timer of a shown notice pauses while it is held and resumes with the time left", async () => {
  const { store } = fixture();
  const id = store.show({ kind: "info", title: "ready" });
  await new Promise((resolve) => setTimeout(resolve, 150));
  store.hold(id, true);
  const held = store.toasts()[0].remaining;
  await new Promise((resolve) => setTimeout(resolve, 150));
  assert.equal(store.toasts()[0].remaining, held, "the remaining time does not run while held");
  store.hold(id, false);
  await new Promise((resolve) => setTimeout(resolve, 150));
  assert.ok(store.toasts()[0].remaining < held, "the remaining time runs again after the release");
  store.close(id);
});

test("a warning or error toast stays open until closed unless the setting asks for the delay", async () => {
  const { store, settingValues } = fixture();
  store.show({ kind: "error", title: "stuck", text: "stuck" });
  assert.equal(store.toasts()[0].remaining, null);
  settingValues.autoDismissProblemToasts = true;
  settingValues.problemToastDismissSeconds = 1;
  store.settingsChanged();
  assert.ok(store.toasts()[0].remaining <= 1000 && store.toasts()[0].remaining > 0);
  await new Promise((resolve) => setTimeout(resolve, 1100));
  assert.equal(store.toasts().length, 0, "the delay closes the toast");
  assert.equal(store.status().entries.length, 1, "the entry stays");
});

test("quiet toasts show only errors as toasts, and an open center shows no new toast", () => {
  const { store, settingValues } = fixture({ quietToasts: true });
  store.show({ kind: "info", title: "quiet info" });
  store.show({ kind: "error", title: "loud" });
  assert.deepEqual(store.toasts().map((t) => t.title), ["loud"]);
  settingValues.quietToasts = false;
  store.toggle();
  store.show({ kind: "error", title: "center only" });
  assert.deepEqual(store.toasts().map((t) => t.title), ["loud"]);
  assert.equal(store.status().open, true);
});

test("a card notice has a status line; a warning of a card without the focus also shows a toast", () => {
  const { store } = fixture();
  const source = { kind: "card", card: "c1", tab: "t1", plugin: "p" };
  const info = store.show({ kind: "info", title: "built", source });
  assert.equal(store.lineOf("c1")?.id, info);
  assert.equal(store.toasts().length, 0, "an information notice of a card does not toast");
  const warn = store.show({ kind: "warning", title: "waits", source });
  assert.equal(store.lineOf("c1")?.id, warn, "the newest shown notice of the card is on its line");
  assert.equal(store.toasts().map((t) => t.id).includes(warn), true);
  store.focusCard("c1");
  assert.equal(store.status().entries.every((e) => e.read), true, "focusing a card marks its notices read");
});

test("the progress of a notice updates until done, and done ends it as success", () => {
  const { store } = fixture();
  const id = store.show({ kind: "progress", title: "build", progress: null });
  store.progress(id, 0.5);
  assert.equal(store.status().entries[0].progress, 0.5);
  assert.equal(store.toasts()[0].remaining, null, "a progress notice has no timer");
  store.done(id, "success", "build done");
  assert.equal(store.status().entries[0].kind, "success");
  assert.equal(store.status().entries[0].title, "build done");
  assert.ok(store.toasts()[0].remaining > 0, "the success notice has its four seconds");
});

test("withdrawing a tab removes its notices from the places and keeps the entries read", () => {
  const { store } = fixture();
  store.show({ kind: "error", title: "tab broke", source: { kind: "card", card: "c1", tab: "t1", plugin: "p" } });
  store.withdrawTab("t1");
  assert.equal(store.toasts().length, 0);
  assert.equal(store.lineOf("c1"), null);
  assert.equal(store.status().entries[0].read, true);
});

test("the center filters, marks read, clears groups and keeps progress entries", () => {
  const { store } = fixture();
  store.show({ kind: "info", title: "one" });
  store.show({ kind: "error", title: "two" });
  const progressId = store.show({ kind: "progress", title: "three", progress: null });
  store.setFilter("problems");
  assert.throws(() => store.setFilter("nope"), RangeError);
  store.readAll();
  assert.equal(store.status().unread, 0);
  store.clear("today");
  assert.deepEqual(store.status().entries.map((e) => e.id), [progressId], "clearing today keeps the running progress");
  assert.throws(() => store.clear("bogus"), RangeError);
});

test("an error entry stays in the center until cleared, and an info entry expires after seven days", () => {
  const { store } = fixture();
  store.show({ kind: "error", title: "keep" });
  store.show({ kind: "info", title: "old" });
  const old = store.records().find((n) => n.base === "old");
  old.at -= 8 * 24 * 60 * 60 * 1000;
  store.toggle();
  assert.deepEqual(store.status().entries.map((e) => e.title), ["keep"]);
});

test("core.notices reports the entries with their time, kind and the problem flag", () => {
  const { store } = fixture();
  store.show({ kind: "warning", title: "w" });
  const status = store.status();
  assert.equal(status.problems, true);
  assert.equal(status.unread, 1);
  assert.match(status.entries[0].at, /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}[+-]\d{2}:\d{2}$/);
  assert.equal("group" in status.entries[0], false);
});

test("a notice rejects an invalid title, a bad action count and a progress on a finished kind", () => {
  const { store } = fixture();
  assert.throws(() => store.show({ kind: "info", title: "" }), TypeError);
  assert.throws(() => store.show({ kind: "info", title: "x\u0007" }), TypeError);
  assert.throws(() => store.show({ kind: "info", title: "x", actions: [{}, {}, {}] }), TypeError);
  assert.throws(() => store.show({ kind: "info", title: "x", progress: 0.5 }), TypeError);
});

test("a settings announcement that moves no toast notifies no watcher, and a new delay still applies to the shown toast", () => {
  const { store, settingValues, changes } = fixture();
  store.show({ kind: "info", title: "quiet" });
  const before = changes();
  store.settingsChanged();
  assert.equal(changes(), before, "nothing that a watcher shows changed");

  store.show({ kind: "error", title: "stuck", text: "stuck" });
  const notified = changes();
  settingValues.autoDismissProblemToasts = true;
  settingValues.problemToastDismissSeconds = 1;
  store.settingsChanged();
  assert.equal(changes(), notified, "the restarted delay is not a change of the toast list");
  const toast = store.toasts().find((t) => t.title === "stuck");
  assert.ok(toast.remaining <= 1000 && toast.remaining > 0, `remaining ${toast.remaining}`);
});

test("read marks one entry read and an id that no entry has is refused", () => {
  const { store, changes } = fixture();
  const first = store.show({ kind: "info", title: "one" });
  store.show({ kind: "info", title: "two" });
  const before = changes();
  store.read(first);
  assert.equal(store.status().entries.find((e) => e.id === first).read, true);
  assert.equal(store.status().unread, 1);
  assert.equal(changes(), before + 1, "a read changes the entries");
  assert.throws(() => store.read("notice-missing"), RangeError);
});

test("a show of the origin that holds a shown notice of the same kind and title is the same occurrence: new content, no new count", () => {
  const { store } = fixture();
  const id = store.show({ kind: "error", title: "sync failed", text: "first", origin: "sync-1" });
  const again = store.show({ kind: "error", title: "sync failed", text: "second", origin: "sync-1",
    actions: [{ label: "retry", command: "core.notices.retry", params: {} }] });
  assert.equal(again, id);
  assert.equal(store.notice(id).count, 1, "a redraw of the same origin does not count again");
  assert.equal(store.notice(id).text, "second", "the content is replaced");
  assert.equal(store.notice(id).actions.length, 1, "the actions are replaced");
});

test("a show of another origin with the same kind and title merges into the shown notice and counts", () => {
  const { store } = fixture();
  const id = store.show({ kind: "warning", title: "low disk", text: "a", origin: "disk-1" });
  assert.equal(store.show({ kind: "warning", title: "low disk", text: "a", origin: "disk-2" }), id);
  assert.equal(store.notice(id).count, 2, "a new origin is a new occurrence");
});

// Two tab errors with one title merge into one notice; a show of either with the text it showed last is a redraw of its own occurrence
// (docs/spec/notifications.md#notices). The owner's log held 257 records of two such tab errors that showed each other again.
test("two origins merged into one notice redraw their own unchanged text without a log line, a count or a change", () => {
  const { store, logs, changes } = fixture();
  const first = "terminal mount failed: attach owned-a: session owned-a is not open";
  const second = "terminal mount failed: attach owned-b: session owned-b is not open";
  const show = (origin, text) => store.show({ kind: "error", title: "terminal mount failed", text: text.slice(23), origin, where: origin, logText: text });
  const id = show("tab error tab-a", first);
  assert.equal(show("tab error tab-b", second), id);
  const shown = { logs: logs.length, changes: changes(), count: store.notice(id).count };
  assert.equal(show("tab error tab-a", first), id);
  assert.equal(show("tab error tab-b", second), id);
  assert.deepEqual({ logs: logs.length, changes: changes(), count: store.notice(id).count }, shown,
    `a redraw of an unchanged origin wrote or changed: ${JSON.stringify(logs.slice(shown.logs))}`);
  assert.equal(store.textOf("tab error tab-a"), first, "the text of an origin is its own text");
  assert.equal(store.textOf("tab error tab-b"), second, "the text of an origin is its own text");
});

test("a watcher that shows every origin again at each change ends after one pass", () => {
  const settingValues = { autoDismissProblemToasts: false, problemToastDismissSeconds: 5, quietToasts: false, noticeCenterStyle: "popover" };
  const logs = [];
  const errors = new Map();
  let depth = 0;
  let deepest = 0;
  // The watcher shows the error of each tab again, as redrawTabReports of plane.js does; the depth bound keeps the test from the
  // recursion that an endless redraw would make.
  const store = createNotices({
    settings: (key) => settingValues[key],
    view: globalThis,
    log: (level, line) => logs.push([level, line]),
    onChange: () => {
      if (depth >= 20) return;
      depth += 1;
      deepest = Math.max(deepest, depth);
      for (const [origin, text] of errors) store.show({ kind: "error", title: "terminal mount failed", text, origin, where: origin });
      depth -= 1;
    },
  });
  const report = (origin, text) => {
    errors.set(origin, text);
    store.show({ kind: "error", title: "terminal mount failed", text, origin, where: origin });
  };
  report("tab error tab-p3cnhp", "attach owned-c105: session owned-c105 is not open");
  report("tab error tab-qknngc", "attach owned-864a: session owned-864a is not open");
  assert.equal(logs.length, 2, `the redraw wrote ${logs.length} records: ${JSON.stringify(logs.slice(0, 4))}`);
  assert.ok(deepest <= 1, `the redraw showed the errors again ${deepest} levels deep`);
});

test("an occurrence of an origin whose notice was closed merges into its entry, counts and shows it again", () => {
  const { store } = fixture();
  const first = store.show({ kind: "error", title: "backup failed", text: "a", origin: "backup-1" });
  store.close(first);
  // A changed text is a new occurrence; an identical redraw of a closed occurrence stays closed (docs/spec/notifications.md#notices).
  const second = store.show({ kind: "error", title: "backup failed", text: "b", origin: "backup-1" });
  assert.notEqual(second, first, "the entry shows again under a new id");
  assert.equal(store.notice(first), null);
  assert.equal(store.notice(second).count, 2, "the occurrence merges into the entry of its key");
  assert.equal(store.toasts().length, 1, "the merged entry shows again as a toast");
  assert.equal(store.status().entries.length, 1);
});

test("titles that differ only in their numbers are one key, and the repeats of one error are one counted entry", () => {
  const { store } = fixture();
  const title = (length) => `document title · the title has ${length} characters, more than the 256 that a tab title takes`;
  store.show({ kind: "error", title: title(312), text: "", origin: "tab error t1" });
  // The origin recovers, so its notice no longer shows; the next occurrence carries another number.
  store.withdrawOrigin("tab error t1");
  for (const length of [300, 4096, 257]) {
    store.show({ kind: "error", title: title(length), text: "", origin: "tab error t1" });
    store.withdrawOrigin("tab error t1");
  }
  const entries = store.status().entries;
  assert.equal(entries.length, 1, `one error made ${entries.length} entries`);
  assert.equal(entries[0].count, 4);
  assert.equal(entries[0].title, `${title(257)} ×4`, "the entry takes the newest title");
  assert.equal(entries[0].read, true, "a withdrawn entry is read");
});

test("a merge into an entry that no longer shows makes it unread and the newest", () => {
  const { store } = fixture();
  const old = store.show({ kind: "warning", title: "port 4000 busy" });
  store.close(old);
  store.readAll();
  store.show({ kind: "warning", title: "other" });
  const merged = store.show({ kind: "warning", title: "port 4100 busy" });
  const [newest] = store.status().entries;
  assert.equal(newest.id, merged, "the merged entry moves to the newest");
  assert.equal(store.notice(old), null, "the entry shows again under a new id");
  assert.equal(newest.read, false);
  assert.equal(newest.count, 2);
});

test("a number does not merge a card notice with another card, nor a progress notice", () => {
  const { store } = fixture();
  const onA = store.showTab({ kind: "warning", title: "row 1 failed", text: "" }, { card: "card-a", tab: "tab-a", plugin: "plugin" });
  const onB = store.showTab({ kind: "warning", title: "row 2 failed", text: "" }, { card: "card-b", tab: "tab-b", plugin: "plugin" });
  assert.notEqual(onB, onA);
  const one = store.show({ kind: "progress", title: "step 1", progress: 0 });
  const two = store.show({ kind: "progress", title: "step 2", progress: 0 });
  assert.notEqual(two, one);
});

test("restored entries of one key merge into one entry with the sum of their counts", () => {
  const { store } = fixture();
  const entry = (id, length, at, read, count = 1) => ({ id, kind: "error", title: `document title · the title has ${length} characters`, text: "",
    source: { kind: "core" }, actions: [], at, count, read });
  store.restore([
    entry("notice-1", 300, "2026-12-08T10:00:00+09:00", true, 2),
    entry("notice-2", 512, "2026-12-08T11:00:00+09:00", false),
    entry("notice-3", 257, "2026-12-08T09:00:00+09:00", true),
  ]);
  const kept = store.persistable();
  assert.equal(kept.length, 1, `restored entries of one key stayed ${kept.length}`);
  assert.equal(kept[0].count, 4);
  assert.equal(kept[0].title, "document title · the title has 512 characters", "the newest entry gives the title");
  assert.equal(kept[0].read, false, "an unread entry keeps the merged entry unread");
});

test("card notices merge only within one card: the same kind and title on two cards are two notices", () => {
  const { store } = fixture();
  const onA = store.showTab({ kind: "warning", title: "service outdated", text: "a" }, { card: "card-a", tab: "tab-a", plugin: "plugin" });
  const onB = store.showTab({ kind: "warning", title: "service outdated", text: "b" }, { card: "card-b", tab: "tab-b", plugin: "plugin" });
  assert.notEqual(onB, onA);
  assert.equal(store.toasts().length, 2);
  assert.equal(store.notice(onA).count, 1);
  assert.equal(store.notice(onB).count, 1);
});

test("a card notice and an app notice with the same kind and title do not merge", () => {
  const { store } = fixture();
  const app = store.show({ kind: "warning", title: "service outdated", text: "app" });
  const card = store.showTab({ kind: "warning", title: "service outdated", text: "card" }, { card: "card-a", tab: "tab-a", plugin: "plugin" });
  assert.notEqual(card, app);
  assert.equal(store.toasts().length, 2);
});

test("the same card with the same kind and title merges into the shown card notice", () => {
  const { store } = fixture();
  const first = store.showTab({ kind: "warning", title: "service outdated", text: "one" }, { card: "card-a", tab: "tab-a", plugin: "plugin" });
  const again = store.showTab({ kind: "warning", title: "service outdated", text: "two" }, { card: "card-a", tab: "tab-b", plugin: "plugin" });
  assert.equal(again, first);
  assert.equal(store.notice(first).count, 2);
});

test("a card notice with an origin takes the new content of its origin and is withdrawn with it", () => {
  const { store } = fixture();
  const target = { card: "card-a", tab: "tab-a", plugin: "plugin" };
  const first = store.showTab({ kind: "warning", title: "service outdated", text: "one" }, target, "sidecar-outdated:svc:tab-a");
  const again = store.showTab({ kind: "warning", title: "service outdated", text: "two" }, target, "sidecar-outdated:svc:tab-a");
  assert.equal(again, first);
  assert.equal(store.notice(first).count, 1, "a show of the same origin is the same occurrence");
  assert.equal(store.notice(first).text, "two");
  store.withdrawOrigin("sidecar-outdated:svc:tab-a");
  assert.equal(store.toasts().length, 0);
});

// A source passes its failed operation as the first action of its error notice; core adds no retry to an error that it makes
// (docs/spec/notifications.md#toasts).
test("a deadline of a toast that is not a notice runs on the notice clock and pauses while held", () => {
  let at = 0;
  const timers = [];
  const view = {
    setTimeout: (fn, ms) => { timers.push({ fn, ms, live: true }); return timers.length - 1; },
    clearTimeout: (handle) => { if (timers[handle]) timers[handle].live = false; },
  };
  const store = createNotices({ settings: () => false, view, log: () => {}, now: () => at });
  let ended = 0;
  const drop = store.deadline("settings-undo-1", 5000, () => { ended += 1; });
  assert.deepEqual(timers.map((timer) => timer.ms), [5000], "the deadline starts with its span");
  at = 2000;
  store.hold("settings-undo-1", true);
  assert.equal(timers[0].live, false, "a hold stops the running timer");
  store.hold("settings-undo-1", false);
  assert.deepEqual(timers.map((timer) => timer.ms), [5000, 3000], "the release runs the time left");
  assert.equal(store.toasts().length, 0, "the deadline is no toast of core.toasts");
  timers[1].fn();
  assert.equal(ended, 1, "the end of the span runs its end");
  store.deadline("settings-undo-2", 5000, () => { ended += 1; });
  const second = store.deadline("settings-undo-3", 5000, () => { ended += 1; });
  second();
  assert.equal(timers[3].live, false, "dropping a deadline stops its timer");
  drop();
});

test("a source retry is the first action of its error toast, and an error without one has no retry", () => {
  const { store } = fixture();
  const sourced = store.show({ kind: "error", title: "sync failed", origin: "sync-2", actions: [{ label: "다시 시도", command: "core.notices.retry", params: {} }] });
  assert.equal(store.toastActions(sourced)[0].label, "다시 시도");
  const core = store.show({ kind: "error", title: "config unreadable", origin: "config-2" });
  assert.equal(store.toastActions(core).some((action) => action.label === "다시 시도"), false, "core adds no retry");
});
