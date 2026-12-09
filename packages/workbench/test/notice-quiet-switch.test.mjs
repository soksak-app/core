// The switch Quiet beside the filter of the notice center (docs/spec/notifications.md#notice-center): the element core.notices.quiet, which
// runs core.settings.set with the patch of quietToasts and the scope common, and shows its state as pressed.
import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { mountNoticeView } from "../notice-view.js";
import { createNotices } from "../notices.js";
import { beginSettings } from "../settings.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

function openCenter(t, quiet) {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  beginSettings({ common: { quietToasts: quiet, noticeCenterStyle: "popover" }, projects: [] }, null);
  const store = createNotices({ settings: () => undefined, view: globalThis, log: () => {}, onChange: () => {} });
  const view = mountNoticeView(dom.window.document, store);
  store.show({ kind: "info", title: "Shown" });
  store.toggle();
  view.redraw();
  return dom.window.document;
}

test("the center has the Quiet switch (core.notices.quiet) that sets quietToasts to its opposite", (t) => {
  const document = openCenter(t, false);
  const quiet = document.querySelector('[data-expose="core.notices.quiet"]');
  assert.ok(quiet, "the open center has no switch core.notices.quiet");
  assert.equal(quiet.getAttribute("aria-checked"), "false");
  assert.equal(quiet.dataset.command, "core.settings.set");
  assert.deepEqual(JSON.parse(quiet.dataset.params), { patch: { quietToasts: true }, scope: "common" });
});

// The switch is the shared Toggle of the component set (.set-toggle of Components.dc.html and settings.css): a button with the role
// switch and no text, named by its label (the quiet-switch label), the text piece noticeQuietLabel just before it (F2011-5).
test("the Quiet switch is the shared Toggle after its label", (t) => {
  for (const quietNow of [false, true]) {
    const document = openCenter(t, quietNow);
    const quiet = document.querySelector('[data-expose="core.notices.quiet"]');
    assert.equal(quiet.tagName, "BUTTON");
    assert.ok(quiet.classList.contains("set-toggle"), `the switch has the classes ${quiet.className}, not set-toggle`);
    assert.equal(quiet.getAttribute("role"), "switch");
    assert.equal(quiet.getAttribute("aria-checked"), String(quietNow));
    assert.equal(quiet.getAttribute("aria-label"), "조용히");
    assert.equal(quiet.textContent, "", "the Toggle shows no text of its own");
    const label = quiet.previousElementSibling;
    assert.equal(label?.className, "notice-center__quiet-label");
    assert.equal(label?.textContent, "조용히");
  }
});
