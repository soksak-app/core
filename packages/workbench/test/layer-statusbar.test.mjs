import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { drawLayerStatusIcons } from "../layer-statusbar.js";

globalThis.document = new JSDOM("<!doctype html>").window.document;

test("the status bar draws one plugin icon and activity for each layer", () => {
  const { document } = new JSDOM('<div id="bar"><span class="statusbar__spacer"></span></div>').window;
  globalThis.document = document;
  const root = document.getElementById("bar");
  const commands = [];
  const layers = [
    { tab: "browser-a", plugin: "browser", title: "Browser", icon: "<path d='M0 0' />", activity: "running", shown: false },
    { tab: "editor-b", plugin: "editor", title: "Editor", icon: "<path d='M1 1' />", activity: "failed", shown: true },
    { tab: "terminal-c", plugin: "terminal", title: "Terminal", icon: "<path d='M2 2' />", activity: "attention", shown: false },
  ];

  drawLayerStatusIcons(root, layers, (element, command, params) => {
    element.dataset.command = command;
    element.dataset.params = JSON.stringify(params);
  });

  const icons = [...root.querySelectorAll("[data-layer-status-item]")];
  assert.deepEqual(icons.map((icon) => [icon.dataset.key, icon.dataset.activity]), [
    ["browser-a", "running"],
    ["editor-b", "failed"],
    ["terminal-c", "attention"],
  ]);
  // The button is named by the name of its activity and its title, the names of docs/spec/activity.md#drawing: running is 실행 중.
  assert.deepEqual(icons.map((icon) => icon.getAttribute("aria-label")), ["실행 중 Browser", "실패 Editor", "응답 대기 Terminal"]);
  // The icon of the activity stands immediately before the title, as in every holder of an activity (docs/spec/activity.md#drawing).
  assert.deepEqual(icons.map((icon) => icon.querySelector(".statusbar__layer__label").previousElementSibling?.dataset.expose), Array(3).fill("core.activity.layer"));
  assert.deepEqual(icons.map((icon) => icon.dataset.command), ["core.layer.show", "core.layer.hide", "core.layer.show"]);
  assert.deepEqual(icons.map((icon) => icon.querySelector("[data-plugin-icon]")?.innerHTML), layers.map((layer) => layer.icon));
});
