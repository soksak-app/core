// The status bar of the window shows while the settings tab is in front (docs/spec/settings.md#opening-and-closing). The work screen is
// hidden in that state, so the status bar must not be a part of it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMarkup } from "./support/page-markup.mjs";

test("the status bar is outside the work screen, so the settings tab in front keeps it visible", () => {
  const html = pageMarkup();
  const doc = new JSDOM(html).window.document;
  const work = doc.getElementById("work");
  const bar = doc.getElementById("statusBar");
  assert.ok(work && bar, "index.html has no work screen or no status bar");
  assert.equal(work.contains(bar), false, "the status bar is inside #work, which is hidden while the settings tab is in front");
  assert.equal(bar.parentElement?.tagName, "BODY", "the status bar is not a direct child of the body after the work area");
});
