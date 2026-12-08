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
    const store = createNotices({ settings: () => false, view: globalThis, log: () => {} });
    store.focusCard("c");
    const ids = [];
    for (const step of each.steps) {
      if (step.restore) {
        store.restore(step.restore);
        ids.push(null);
      } else if (step.show) {
        const { kind, title, source } = step.show;
        ids.push(source === "plugin"
          ? store.show({ kind, title, source: { kind: "plugin", plugin: "acme" } })
          : store.showTab({ kind, title, text: "" }, tabs[source]));
      } else {
        store.close(ids[step.close]);
        ids.push(null);
      }
    }
    assert.deepEqual(store.status().entries.map(({ title, count, read }) => ({ title, count, read })), each.entries);
    assert.deepEqual(store.toastStatus().toasts.map(({ kind, title, count }) => ({ kind, title, count })), each.toasts);
  });
}
