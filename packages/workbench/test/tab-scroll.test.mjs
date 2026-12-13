// The scroll of the space tabs and the project tabs (docs/spec/projects.md#scroll-of-the-tabs, F2197). The page runs the shared cases of
// docs/spec/cases/layout/tab-scroll.json through the draw that index.html calls, in each row and column of tabs. jsdom lays nothing out,
// so the test gives the boxes of the case: the room of the part that holds the tabs, the length of the tabs and the box of the active tab.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

import { createBarTabs } from "../bar-tabs.js";

const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/layout/tab-scroll.json", import.meta.url), "utf8"));

// Each strip: the place of the project tabs that shows it, its selector, the element name of its tabs and its axis.
const STRIPS = [
  { name: "the space row", position: "top", at: "#spaceBar", tab: "core.space-tab", column: false },
  { name: "the title bar", position: "top", at: "#projectBar", tab: "core.project-tab", column: false },
  { name: "the bottom row", position: "bottom", at: "#projectRow", tab: "core.project-tab", column: false },
  { name: "the project column", position: "left", at: ".project-column", tab: "core.project-tab", column: true },
];

/** The strips over two projects of two spaces each, with the first project and space active. activate(id) activates one and draws. */
function strips(position) {
  const { window } = new JSDOM('<div id="projectBar"></div><div><div id="projectRow"></div></div><main id="workarea"></main><div id="spaceBar"></div>');
  const { document } = window;
  globalThis.document = document;
  const all = ["p1", "p2"].map((id) => ({ id, title: id, color: "#111", activeSpaceId: "s1", spaces: [{ id: "s1", title: "s1" }, { id: "s2", title: "s2" }] }));
  let active = all[0];
  const part = (id) => document.getElementById(id);
  const tabs = createBarTabs({ projects: { active: () => active, all: () => all, inHome: () => false }, projectBar: part("projectBar"), projectRow: part("projectRow"),
    spaceBar: part("spaceBar"), workarea: part("workarea"), bind: () => {}, run: async () => {}, keyboardOwed: () => {}, redraw: () => {}, changed: () => {},
    activities: () => ({ projects: {}, tabs: {} }) });
  tabs.draw(position);
  return { window, document, activate: (kind) => {
    if (kind === "core.space-tab") active.activeSpaceId = "s2";
    else active = all[1];
    tabs.draw(position);
  } };
}

const tabsOf = (strip, name) => [...strip.querySelectorAll(`[data-expose="${name}"]`)];

/** Gives the part that holds the tabs of strip the room, the length and the place of a case, and its last tab the box of the case. */
function layOut(window, strip, { tab: name, column }, each) {
  const part = tabsOf(strip, name)[0].parentElement;
  const [place, client, scroll] = column ? ["scrollTop", "clientHeight", "scrollHeight"] : ["scrollLeft", "clientWidth", "scrollWidth"];
  part[place] = each.offset;
  Object.defineProperty(part, client, { value: each.room });
  Object.defineProperty(part, scroll, { value: Math.max(each.room, each.content) });
  const box = (start, length) => new window.DOMRect(...(column ? [0, start, 0, length] : [start, 0, length, 0]));
  window.Element.prototype.getBoundingClientRect = function rect() {
    if (this === part) return box(0, each.room);
    if (this === tabsOf(strip, name).at(-1)) return box(each.tab.start - part[place], each.tab.size);
    throw new Error(`the case gives no box for ${this.outerHTML}`);
  };
  return () => part[place];
}

for (const strip of STRIPS) {
  test(`${strip.name} holds the add button after the part that scrolls the tabs, outside it`, () => {
    const root = strips(strip.position).document.querySelector(strip.at);
    const part = tabsOf(root, strip.tab)[0].parentElement;
    const add = root.querySelector(`[data-expose="${strip.tab}.add"]`);
    assert.equal(part.contains(add), false, "the add button scrolls away with the tabs");
    assert.equal(part.nextElementSibling, add);
  });
  for (const each of cases) {
    test(`${strip.name} brings the tab that becomes active into view: ${each.name}`, () => {
      const { window, document, activate } = strips(strip.position);
      const at = layOut(window, document.querySelector(strip.at), strip, each);
      activate(strip.tab);
      assert.equal(at(), each.at);
    });
  }
}
