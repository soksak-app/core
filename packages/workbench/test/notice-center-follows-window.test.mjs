// The open notice center follows the window and the frame text factor (F1987-42.11, docs/spec/notifications.md#notice-center): its
// popover and its drawer start below the drawn title bar row and end at the bottom of the window, so a resize of the window or a change
// of the frame text factor while the center is open moves and sizes it with no redraw of the center. The place is read from the panel
// that the view draws.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { applyFrameText } from "../frame-text.js";
import { beginSettings } from "../settings.js";
import { errorToasts } from "../shown-errors.js";
import { notificationStore } from "../tab-reports.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

function openCenter(t, noticeCenterStyle) {
  const dom = new JSDOM("<body></body>", { pretendToBeVisual: true });
  t.after(() => dom.window.close());
  const { document } = dom.window;
  Object.assign(globalThis, { window: dom.window, document });
  beginSettings({ common: { noticeCenterStyle }, projects: [] }, null);
  const store = notificationStore();
  store.clearAll();
  if (store.status().open) store.toggle();
  errorToasts(document);
  store.toggle();
  const panel = document.querySelector(".notice-center");
  assert.ok(panel, "the open center draws no panel");
  return { dom, panel };
}

for (const style of ["popover", "drawer"]) {
  test(`the ${style} keeps the room of the window after a resize and a change of the frame text factor`, (t) => {
    const { dom, panel } = openCenter(t, style);
    const placed = () => ({ top: panel.style.top, height: panel.style.height, maxHeight: panel.style.maxHeight });
    const before = placed();
    // The window grows and the frame text factor doubles while the center stays open.
    Object.defineProperty(dom.window, "innerHeight", { configurable: true, value: dom.window.innerHeight + 300 });
    dom.window.dispatchEvent(new dom.window.Event("resize"));
    applyFrameText(2);
    t.after(() => applyFrameText(1));
    // The place names the drawn row and the window themselves, so the browser keeps it current; a number of pixels taken at the
    // draw would hold the old window and the old row.
    const after = placed();
    assert.equal(after.top, "var(--chrome-row)", `the ${style} starts at a row height taken at the draw: ${after.top}, at the draw ${before.top}`);
    const room = "calc(100vh - var(--chrome-row))";
    if (style === "drawer") assert.equal(after.height, room, `the drawer ends at a window height taken at the draw: ${after.height}, at the draw ${before.height}`);
    else assert.equal(after.maxHeight, `min(var(--notice-center-max-h), ${room})`, `the popover ends at a window height taken at the draw: ${after.maxHeight}, at the draw ${before.maxHeight}`);
  });
}
