// Every gear of the window is the declared settings icon at the named stroke act of the title bar gear, so the title bar gear, the gear of
// the notice center and the gear of the settings tab chip are drawn at the icon size act-icon and the same stroke
// (docs/spec/notifications.md#notice-center, docs/spec/settings.md#opening-and-closing).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { beginSettings } from "../settings.js";
import { errorToasts } from "../shown-errors.js";
import { notificationStore } from "../tab-reports.js";
import { designIcon, iconStroke } from "../icons.js";
import { createSettingsChip } from "../settings-chip.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));
const css = readFileSync(new URL("../app.css", import.meta.url), "utf8") + readFileSync(new URL("../home.css", import.meta.url), "utf8");

function page(t) {
  const dom = new JSDOM(`<head><style>${css}</style></head><body><div id="chip"></div><section id="tab"></section></body>`);
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  return dom.window;
}

// The size of the title bar gear, act-icon.
const titleBar = { width: "var(--act-icon)", height: "var(--act-icon)" };

test("the gear of the notice center is the settings icon at the size of the title bar gear", (t) => {
  const win = page(t);
  beginSettings({ common: {}, projects: [] }, null);
  const store = notificationStore();
  errorToasts(document);
  if (!store.status().open) store.toggle();
  t.after(() => { if (store.status().open) store.toggle(); });
  const gear = document.querySelector('[data-expose="core.notices.settings"]');
  assert.ok(gear, "the notice center has no gear");
  // The gear is noticeHeadGear of the spec, on the metrics of the title bar gear: the declared settings icon at the named stroke act and
  // the size act-icon (docs/spec/components/notice.json, F1987-42.10), as the gear of the chip below.
  const svg = gear.querySelector("svg");
  const declared = win.document.createElement("template");
  declared.innerHTML = designIcon("settings", "act");
  assert.equal(svg?.outerHTML, declared.content.firstElementChild.outerHTML, `${gear.className} draws another icon than the settings icon at the stroke act`);
  const style = win.getComputedStyle(svg);
  assert.deepEqual({ width: style.width, height: style.height, stroke: svg.getAttribute("stroke-width") },
    { width: titleBar.width, height: titleBar.height, stroke: iconStroke("act") });
});

test("the gear of the settings tab chip is the settings icon at the size of the title bar gear", (t) => {
  const win = page(t);
  createSettingsChip(document.getElementById("chip"), document.getElementById("tab"), { mount: () => {}, front: () => false, open: () => true }).draw();
  const chip = document.querySelector('[data-expose="core.settings-tab.chip"]');
  assert.equal(chip.textContent.trim(), "설정", "the chip names the tab 설정 beside its gear");
  // The chip of the spec draws the declared settings icon at the named stroke act of the title bar gear, as the buttons of an icon of the
  // title bar draw theirs, and its rule gives it the size act-icon (chromeSettingsChipOpen of docs/spec/components/menu.json).
  const svg = chip.querySelector("svg");
  const declared = win.document.createElement("template");
  declared.innerHTML = designIcon("settings", "act");
  assert.equal(svg?.outerHTML, declared.content.firstElementChild.outerHTML, "the chip draws another icon than the settings icon at the stroke act");
  const style = win.getComputedStyle(svg);
  assert.deepEqual({ width: style.width, height: style.height, stroke: svg.getAttribute("stroke-width") },
    { width: "var(--act-icon)", height: "var(--act-icon)", stroke: iconStroke("act") });
});
