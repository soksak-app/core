// The captions of a set card are the help text of the design (.c-desc of docs/design/settings-projects-plugins.html line 267): the size set-text-help and the
// color fg3, the muted token. The empty and confirm captions take weight 400; the usage line stays inside .set-n (line 289), so it keeps the weight 600
// of the name line. The rules are read from settings.css (docs/spec/settings.md#sidebar-sets).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { beginSettings, setPluginSettings, setSidebarDefaults } from "../settings.js";
import { declaredPageOf } from "../settings-declared.js";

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
  root.append(...declaredPageOf("sets"));
  const caption = [...root.querySelectorAll(".set-set .set-caption")].find((el) => el.textContent === "섹션 없음");
  assert.ok(caption, "the empty set shows no caption 섹션 없음");
  assert.ok(caption.classList.contains("set-caption--help"), `the caption has the classes ${caption.className}, not the help caption`);
  assert.ok(caption.classList.contains("set-caption--regular"), `the caption has the classes ${caption.className}, not the weight 400 of the design`);
});

test("the help caption draws at set-text-help in muted and keeps the weight of its line", () => {
  const own = rule(".set-caption--help");
  assert.ok(own, "settings.css has no rule .set-caption--help");
  assert.match(own, /font-size:\s*var\(--set-text-help\)/, "the caption size is not set-text-help");
  // The help form keeps the muted color of the caption, which controlsCaption of the spec draws on .set-caption (F1987-9.24).
  assert.match(rule(".set-caption"), /color:\s*var\(--muted\)/, "the caption color is not muted");
  assert.doesNotMatch(own, /color:/, "the help caption sets a color of its own");
  assert.doesNotMatch(own, /font-weight/, "the help caption sets a weight; the usage line must keep the weight 600 of .set-n");
});

test("the empty and confirm captions draw at weight 400", () => {
  const regular = rule(".set-caption--regular");
  assert.ok(regular, "settings.css has no rule .set-caption--regular");
  // The step weight-regular of the scale is the weight 400 (F1987-9.24).
  assert.match(regular, /font-weight:\s*var\(--weight-regular\)/, "the regular caption does not set the weight weight-regular");
  assert.equal(JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).scale.weight.regular, 400);
});
