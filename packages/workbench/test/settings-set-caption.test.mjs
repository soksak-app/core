// The captions of a set card are the help text of the design (.c-desc of settings-36 11.html line 267): the size set-text-help, the
// color fg3 and weight 400, and the name of the card at weight 600 in the text color (settings-36 11.html line 289). The rule of each
// caption is read from settings.css, so the card and its captions use the same rule on web and mygo (docs/spec/settings.md#sidebar-sets).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { beginSettings, setPluginSettings, setSidebarDefaults } from "../settings.js";
import { setsPage } from "../settings-sets.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const rule = (selector) => css.match(new RegExp(`(?:^|\\})\\s*${selector.replace(/\./g, "\\.")}\\s*\\{([^}]*)\\}`, "m"))?.[1];

test("the empty caption of a set card is the help caption of the design", (t) => {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  setPluginSettings([]);
  const sets = [{ id: "empty", title: "빈 세트", layout: "list", sections: [] }];
  setSidebarDefaults({ sets, links: [] });
  beginSettings({ common: { sets, links: [] }, projects: [] }, null);
  const root = dom.window.document.createElement("div");
  root.append(...setsPage());
  const caption = [...root.querySelectorAll(".set-set .set-caption")].find((el) => el.textContent === "섹션 없음");
  assert.ok(caption, "the empty set shows no caption 섹션 없음");
  assert.ok(caption.classList.contains("set-caption--help"), `the caption has the classes ${caption.className}, not the help caption`);
});

test("the help caption draws at set-text-help in fg3 with weight 400", () => {
  const own = rule(".set-caption--help");
  assert.ok(own, "settings.css has no rule .set-caption--help");
  assert.match(own, /font-size:\s*var\(--set-text-help\)/, "the caption size is not set-text-help");
  assert.match(own, /color:\s*var\(--fg3\)/, "the caption color is not fg3");
  assert.match(own, /font-weight:\s*400/, "the caption does not set weight 400, so the name line would give it weight 600");
});
