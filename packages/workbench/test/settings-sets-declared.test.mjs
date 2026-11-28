// The sets page is drawn from its declaration: the SetList item draws the set rows, the editor of the edited set under its row, and the button
// New set last, with no group title (docs/spec/settings.md#sidebar-sets).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { beginSettings, setPluginSettings, setSidebarDefaults } from "../settings.js";
import { declaredPageOf } from "../settings-declared.js";
import { state } from "../settings-state.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

test("the sets page draws its SetList item: the editor follows the edited row and 새 세트 is last", (t) => {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  setPluginSettings([]);
  const set = { id: "one", title: "One", layout: "list", sections: [] };
  setSidebarDefaults({ sets: [set], links: [] });
  beginSettings({ common: { sets: [set], links: [] }, projects: [] }, null);
  state.editing = "one";
  const root = dom.window.document.createElement("div");
  root.append(...declaredPageOf("sets"));
  assert.equal(root.querySelectorAll(".set-group__name").length, 0, "the sets page draws a group title");
  const list = root.querySelector('[data-component="SetList"]');
  assert.ok(list, "the SetList item draws no element of its component");
  const children = [...list.children];
  const rowAt = children.findIndex((el) => el.matches('.set-set[data-set="one"]'));
  assert.ok(rowAt >= 0 && children[rowAt + 1]?.matches('.set-edit[data-set="one"]'), "the editor does not follow the edited row");
  assert.ok(children.at(-1).textContent.includes("새 세트"), "the button 새 세트 is not the last row");
});
