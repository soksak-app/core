import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { createWorkStatusBar } from "../components-bars.js";
import { statusLayers } from "../layer-status.js";

globalThis.document = new JSDOM("<!doctype html>").window.document;

test("the status bar draws one plugin icon and activity for each layer", () => {
  const { document } = new JSDOM('<div id="bar"></div>').window;
  globalThis.document = document;
  const root = document.getElementById("bar");
  const commands = [];
  const layers = [
    { tab: "browser-a", plugin: "browser", title: "Browser", icon: "<path d='M0 0' />", activity: "running", shown: false },
    { tab: "editor-b", plugin: "editor", title: "Editor", icon: "<path d='M1 1' />", activity: "failed", shown: true },
    { tab: "terminal-c", plugin: "terminal", title: "Terminal", icon: "<path d='M2 2' />", activity: "attention", shown: false },
  ];

  // The layers are the list value layers of the work status bar, whose slot of each draws a layer button of each (F1983-2).
  createWorkStatusBar(root, {
    values: () => ({ project: "", cards: 0, theme: "t", mode: "m", settingsKey: "", folds: [], ...statusLayers(layers) }),
    bind: (element, command, params) => {
      element.dataset.command = command;
      element.dataset.params = JSON.stringify(params);
    },
  }).draw(true);

  const icons = [...root.querySelectorAll('[data-expose="core.statusbar.layer"]')];
  assert.deepEqual(icons.map((icon) => [icon.dataset.key, icon.dataset.activity]), [
    ["browser-a", "running"],
    ["editor-b", "failed"],
    ["terminal-c", "attention"],
  ]);
  // The button is named by the name of its activity and its title, the names of docs/spec/activity.md#drawing, which the assertion below spells.
  assert.deepEqual(icons.map((icon) => icon.getAttribute("aria-label")), ["실행 중 Browser", "실패 Editor", "응답 대기 Terminal"]);
  // The icon of the activity stands immediately before the title, as in every holder of an activity (docs/spec/activity.md#drawing).
  assert.deepEqual(icons.map((icon) => icon.querySelector(".statusbar__layer__label").previousElementSibling?.dataset.expose), Array(3).fill("core.activity.layer"));
  assert.deepEqual(icons.map((icon) => icon.dataset.command), ["core.layer.show", "core.layer.hide", "core.layer.show"]);
  // The glyph holds the shapes of the declared icon of the plugin, as the document parses them.
  const parsed = (markup) => {
    const holder = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    holder.innerHTML = markup;
    return holder.innerHTML;
  };
  assert.deepEqual(icons.map((icon) => icon.querySelector("svg")?.innerHTML), layers.map((layer) => parsed(layer.icon)));
  assert.deepEqual(icons.map((icon) => icon.querySelector("svg path")?.getAttribute("d")), ["M0 0", "M1 1", "M2 2"]);
});
