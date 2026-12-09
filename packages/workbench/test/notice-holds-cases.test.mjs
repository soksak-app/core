// The hold of the timers of a shown notice by the pointer and the keyboard focus on its drawn toast or status line: each case of
// docs/spec/cases/notice-holds.json, which the mygo and gpuikit workbenches run through their drawn windows as well
// (docs/spec/notifications.md#places). The page draws the toasts with mountNoticeView and the status line of the card a with
// cardNoticeLine, and the store keeps its timers on the clock of the page (test/runtime/page-clock.js).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { registry } from "../exposure.js";
import { createPageClock } from "./runtime/page-clock.js";
import { createNotices } from "../notices.js";
import { cardNoticeLine, mountNoticeView } from "../notice-view.js";

// The core declaration, which the toasts and the status line bind.
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);

const file = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/notice-holds.json", import.meta.url), "utf8"));

for (const each of file.cases) {
  // contract: notice.holds.cases-hold-the-timers
  test(each.name, () => {
    const dom = new JSDOM("<body></body>");
    const { document } = dom.window;
    const clock = createPageClock();
    const view = {
      setTimeout: (callback, ms) => {
        const timer = { cancelled: false };
        clock.after(() => { if (!timer.cancelled) callback(); }, ms);
        return timer;
      },
      clearTimeout: (timer) => { timer.cancelled = true; },
    };
    const settings = { autoDismissProblemToasts: false, problemToastDismissSeconds: 5, quietToasts: false, noticeCenterStyle: "popover" };
    const store = createNotices({ settings: (key) => settings[key], view, log: () => {}, now: clock.now });
    store.focusCard("c");
    const toasts = mountNoticeView(document, store);
    // The foot of the card a keeps its line while the line shows the same notice, as plane.js paints it.
    const foot = document.createElement("div");
    document.body.append(foot);
    const paint = () => {
      toasts.redraw();
      const notice = store.lineOf("a");
      const line = foot.querySelector(".notice-line");
      if (notice === null) { line?.release?.(); line?.remove(); return; }
      if (line?.dataset.notice === notice.id) return;
      line?.release?.();
      line?.remove();
      foot.append(cardNoticeLine(document, store, notice));
    };
    // The drawn place of the notice id, or null when it no longer shows: the pointer and the focus that leave a place that is gone
    // leave nothing.
    const placeOf = (id, place) => (place === "toast"
      ? [...document.querySelectorAll("#toasts .toast")].find((toast) => toast.querySelector(".toast__close")?.dataset.key === id) ?? null
      : foot.querySelector(`.notice-line[data-notice="${id}"]`));
    const enters = (step) => step.pointer === "on" || step.focus === "in";
    const ids = [];
    for (const step of each.steps) {
      if (step.show) {
        const { kind, title, source } = step.show;
        ids.push(source === "plugin"
          ? store.show({ kind, title, source: { kind: "plugin", plugin: "acme" } })
          : store.showTab({ kind, title, text: "" }, { card: "a", tab: "t1", plugin: "acme", label: "build" }));
      } else if (step.pointer || step.focus) {
        const node = placeOf(ids[step.at], step.place);
        if (enters(step)) assert.ok(node, `the ${step.place} of ${ids[step.at]} is drawn when the pointer or the focus enters it`);
        if (step.pointer) node?.dispatchEvent(new dom.window.Event(step.pointer === "on" ? "pointerenter" : "pointerleave"));
        const close = node?.querySelector(step.place === "toast" ? ".toast__close" : ".notice-line__close");
        if (step.focus) close?.dispatchEvent(new dom.window.FocusEvent(step.focus === "in" ? "focusin" : "focusout", { bubbles: true }));
        ids.push(null);
      } else {
        clock.advance(step.advance);
        ids.push(null);
      }
      paint();
    }
    assert.deepEqual(store.toastStatus().toasts.map(({ kind, title, count, remaining }) => ({ kind, title, count, remaining })), each.toasts);
    const line = store.lineOf("a");
    assert.deepEqual(line === null ? [] : [{ card: "a", title: line.count > 1 ? `${line.base} ×${line.count}` : line.base }], each.lines);
  });
}
