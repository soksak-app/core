// The merge of notices by their key on the store of the page: each case of docs/spec/cases/notice-merges.json, which the mygo and
// gpuikit workbenches run as well (docs/spec/notifications.md#notices).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { createNotices } from "../notices.js";

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/notice-merges.json", import.meta.url), "utf8"));
const tabs = {
  "card a": { card: "a", tab: "t1", plugin: "acme", label: "build" },
  "card b": { card: "b", tab: "t2", plugin: "acme", label: "logs" },
  "card c": { card: "c", tab: "t3", plugin: "acme", label: "shell" },
};

for (const each of file.cases) {
  test(each.name, () => {
    // The clock of the window and its timers belong to the test: advance runs each timer whose time came, in the order of its time.
    let clock = 0;
    let timers = [];
    let timerId = 0;
    const view = {
      setTimeout: (run, ms) => { timers.push({ id: ++timerId, at: clock + ms, run }); return timerId; },
      clearTimeout: (id) => { timers = timers.filter((timer) => timer.id !== id); },
    };
    const settings = { quietToasts: false, autoDismissProblemToasts: false };
    const store = createNotices({ settings: (key) => settings[key] ?? false, view, log: () => {}, now: () => clock });
    store.focusCard("c");
    const ids = [];
    for (const step of each.steps) {
      if (step.advance !== undefined) {
        const end = clock + step.advance;
        const due = () => timers.filter((timer) => timer.at <= end).sort((x, y) => x.at - y.at)[0];
        for (let timer = due(); timer; timer = due()) {
          timers = timers.filter((other) => other !== timer);
          clock = timer.at;
          timer.run();
        }
        clock = end;
        ids.push(null);
      } else if (step.toggle) {
        store.toggle();
        ids.push(null);
      } else if (step.hold !== undefined || step.release !== undefined) {
        store.hold(ids[step.hold ?? step.release], step.hold !== undefined);
        ids.push(null);
      } else if (step.focus) {
        store.focusCard(step.focus);
        ids.push(null);
      } else if (step.clearAll) {
        store.clearAll();
        ids.push(null);
      } else if (step.quiet) {
        settings.quietToasts = true;
        ids.push(null);
      } else if (step.restore) {
        store.restore(step.restore);
        ids.push(null);
      } else if (step.show) {
        const { kind, title, source } = step.show;
        ids.push(source === "plugin"
          ? store.show({ kind, title, source: { kind: "plugin", plugin: "acme" }, ...(kind === "progress" ? { progress: null } : {}) })
          : store.showTab({ kind, title, text: "" }, tabs[source]));
      } else {
        store.close(ids[step.close]);
        ids.push(null);
      }
    }
    assert.deepEqual(store.status().entries.map(({ title, count, read }) => ({ title, count, read })), each.entries);
    // The status line of a card shows the title of its notice with its count, as the center does.
    const lines = ["a", "b", "c"].map((card) => [card, store.lineOf(card)]).filter(([, notice]) => notice !== null);
    assert.deepEqual(lines.map(([card, notice]) => ({ card, title: notice.count > 1 ? `${notice.base} ×${notice.count}` : notice.base })), each.lines);
    assert.deepEqual(store.toastStatus().toasts.map(({ kind, title, count, remaining }) => ({ kind, title, count, remaining })), each.toasts);
  });
}
