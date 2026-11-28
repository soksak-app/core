// The declared renderer draws the debug switch of the diagnostics page: a Toggle with a command and no key is the row with the key debug, and
// its switch runs the declared command (docs/spec/settings.md#pages).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { beginSettings } from "../settings.js";
import { declaredPageOf } from "../settings-declared.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

test("the declared renderer draws the debug switch as the row debug that runs core.settings.debug", (t) => {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  beginSettings({ common: {}, projects: [] }, null);
  const root = dom.window.document.createElement("div");
  root.append(...declaredPageOf("diag"));
  const rows = root.querySelectorAll("[data-row='debug']");
  assert.equal(rows.length, 1, "the diagnostics page draws one debug row");
  const button = rows[0].querySelector("button.set-toggle");
  assert.equal(button?.getAttribute("role"), "switch");
  assert.equal(button?.dataset.command, "core.settings.debug");
  assert.equal(button?.dataset.expose, "core.settings-tab.debug");
  assert.equal(rows[0].querySelector(".set-row__desc"), null, "the debug row draws no description of its own");
});
