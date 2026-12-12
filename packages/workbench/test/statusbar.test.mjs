// The status bar of the main window shows the project name, the card count, the theme and the mode, each read from its status, and
// the key hint of the settings (docs/spec/external-sidebars.md#status-bar). These tests draw it into a document of its own.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

import { createWorkStatusBar } from "../components-bars.js";
import { statusLayers } from "../layer-status.js";
import { shortcutText } from "../settings-components.js";
import { platformKey } from "./support/platform-keys.mjs";

// The key hint of the settings, the key of core.settings.open in the key text of the platform (docs/spec/exposure.md#keyboard-shortcuts).
const HINT = `${platformKey("⌘,", "Ctrl+,")} 설정`;

function build(values) {
  const { document } = new JSDOM('<div id="bar" hidden></div>').window;
  globalThis.document = document;
  const root = document.getElementById("bar");
  const bar = createWorkStatusBar(root, {
    values: () => ({ project: values.project?.title ?? "", cards: values.cards, theme: values.theme, mode: values.mode,
      settingsKey: shortcutText("core.settings.open") ?? "", layers: [], folds: [], rooms: [] }),
    bind: () => {},
  });
  const texts = () => [...root.querySelectorAll(".statusbar__item")].filter((item) => !item.hidden).map((item) => item.textContent);
  return { root, bar, texts };
}

test("the status bar shows the project, the card count, the theme and the mode of the window", () => {
  const { root, bar, texts } = build({ project: { title: "project1" }, cards: 2, theme: "midnight", mode: "dark" });
  bar.draw(true);
  assert.equal(root.hidden, false);
  assert.deepEqual(texts(), ["홈", "project1", "카드 2", "midnight · dark", HINT]);
  assert.equal(root.querySelector('[data-expose="core.statusbar.project"]').textContent, "project1");
  assert.equal(root.querySelector('[data-expose="core.statusbar.cards"]').textContent, "카드 2");
  assert.equal(root.querySelector('[data-expose="core.statusbar.theme"]').textContent, "midnight · dark");
  // The key hint is a text item of the bar (statusText of docs/spec/components/status.json), the last item after the spacer, and no
  // element (F1987-7.00).
  const hint = root.lastElementChild;
  assert.equal(hint.className, "statusbar__item", "the key hint is no text item of the bar");
  assert.equal(hint.textContent, HINT, "the key hint of the settings is missing");
  assert.equal(hint.dataset.expose, undefined, "the key hint is an element");
  assert.equal(hint.previousElementSibling.className, "statusbar__spacer", "the key hint does not follow the spacer");
});

test("the status bar follows each change of its statuses on the next draw", () => {
  const values = { project: { title: "project1" }, cards: 2, theme: "midnight", mode: "dark" };
  const { bar, texts } = build(values);
  bar.draw(true);
  values.cards = 3;
  values.theme = "slate";
  values.project = { title: "soksak" };
  bar.draw(true);
  assert.deepEqual(texts(), ["홈", "soksak", "카드 3", "slate · dark", HINT]);
});

test("the status bar holds no project name without a project and is hidden when it is not drawn", () => {
  const { root, bar, texts } = build({ project: null, cards: 0, theme: "midnight", mode: "dark" });
  bar.draw(true);
  assert.deepEqual(texts(), ["홈", "카드 0", "midnight · dark", HINT], "a window without a project shows a project name");
  bar.draw(false);
  assert.equal(root.hidden, true, "the bar stays visible on the project home");
});

test("the status bar starts with the entry Home, element core.statusbar.home", () => {
  const { root } = build({ project: { title: "project1" }, cards: 2, theme: "midnight", mode: "dark" });
  const entry = root.querySelector('[data-expose="core.statusbar.home"]');
  assert.equal(entry?.textContent, "홈", "the status bar has no entry 홈");
  assert.equal(root.firstElementChild, entry, "the entry 홈 is not the first item of the status bar");
});

// The right end of the status bar holds one button of each layer of the shown space before the key hint, each the plugin icon and the
// title of its layer; a press shows a hidden layer and hides a shown one (F1983).
function layerBar() {
  const { document } = new JSDOM('<div id="bar" hidden></div>').window;
  globalThis.document = document;
  const root = document.getElementById("bar");
  const bound = [];
  const bind = (element, command, params) => {
    bound.push([element.dataset.key ?? element.dataset.expose, command, params]);
    element.addEventListener("click", () => { element.dataset.lastCommand = command; });
  };
  // The layers are the list value layers of the bar, which each draw reads.
  // The page folds core.layers into the buttons of the layers and the waiting buttons of the rooms (statusLayers, F1983-2).
  let layers = [];
  const bar = createWorkStatusBar(root, { values: () => ({ project: "p", cards: 1, theme: "t", mode: "m", settingsKey: "",
    folds: [], ...statusLayers(layers) }), bind });
  bar.draw(true);
  return { root, bound, icons: { draw(next) { layers = next; bar.draw(true); } } };
}

test("the status bar draws a layer button of each layer of the space before the key hint", () => {
  const { root, bound, icons } = layerBar();
  const buttons = () => [...root.querySelectorAll('[data-expose="core.statusbar.layer"]')];
  icons.draw([{ tab: "t-a", plugin: "alpha", title: "Alpha", icon: "<path d='M0 0'/>", activity: "running", shown: false }]);
  assert.deepEqual(buttons().map((button) => button.dataset.key), ["t-a"]);
  assert.equal(buttons()[0].nextElementSibling.className, "statusbar__spacer", "the layer buttons stand before the spacer of the key hint");
  assert.deepEqual(bound.at(-1), ["t-a", "core.layer.show", { tab: "t-a" }]);
  icons.draw([{ tab: "t-a", plugin: "alpha", title: "Alpha", icon: "<path d='M0 0'/>", activity: "running", shown: true },
    // A hidden layer keeps a button of its own while it runs; an idle one folds into the waiting button
    // (docs/spec/plugins.md#layers, Status bar).
    { tab: "t-b", plugin: "beta", title: "Beta", icon: "", activity: "running", shown: false }]);
  assert.deepEqual(buttons().map((button) => [button.dataset.key, button.getAttribute("aria-pressed")]), [["t-a", "true"], ["t-b", "false"]]);
  assert.deepEqual(bound.slice(-2), [["t-a", "core.layer.hide", { tab: "t-a" }], ["t-b", "core.layer.show", { tab: "t-b" }]]);
});

// A draw that changes no layer leaves the layer buttons as they are, so a draw of the plane adds no work (docs/spec/activity.md#drawing).
test("the status bar includes layer activity in the accessible button name", () => {
  const { root, icons } = layerBar();
  icons.draw([{ tab: "t-a", plugin: "alpha", title: "Alpha", icon: "", activity: "running", shown: false }]);
  const button = root.querySelector('[data-expose="core.statusbar.layer"]');
  assert.equal(button.getAttribute("aria-label"), "실행 중 Alpha");
});

test("the status bar groups idle layers by room and leaves active layers as icons", () => {
  const { root, icons } = layerBar();
  icons.draw([
    { tab: "idle-a", plugin: "alpha", title: "Alpha", icon: "", activity: "idle", shown: false, home: "room-a" },
    { tab: "idle-b", plugin: "beta", title: "Beta", icon: "", activity: null, shown: false, home: "room-a" },
    { tab: "running-c", plugin: "gamma", title: "Gamma", icon: "", activity: "running", shown: true, home: "room-b" },
  ]);
  assert.equal(root.querySelectorAll('[data-expose="core.statusbar.layer"]').length, 1);
  assert.equal(root.querySelector('[data-expose="core.statusbar.waiting"]')?.textContent, "대기 2");
  assert.equal(root.querySelector('[data-expose="core.statusbar.layer"]')?.dataset.key, "running-c");
});

// The waiting button of a room runs core.layers.waiting with its room, the home card or null, and stands after the layer buttons and before
// the spacer (docs/spec/plugins.md#layers).
test("the 대기 button of a room runs core.layers.waiting with its room", () => {
  const { root, bound, icons } = layerBar();
  icons.draw([
    { tab: "a", plugin: "alpha", title: "A", icon: "", activity: null, shown: false, home: null },
    { tab: "b", plugin: "beta", title: "B", icon: "", activity: "running", shown: false, home: "main" },
    { tab: "c", plugin: "gamma", title: "C", icon: "", activity: "idle", shown: false, home: "main" },
  ]);
  const waiting = [...root.querySelectorAll('[data-expose="core.statusbar.waiting"]')];
  assert.deepEqual(waiting.map((button) => [button.dataset.key ?? null, button.textContent]), [[null, "대기 1"], ["main", "대기 1"]]);
  assert.deepEqual(bound.filter(([, command]) => command === "core.layers.waiting").map(([, , params]) => params), [{ room: null }, { room: "main" }]);
  assert.equal(waiting.at(-1).nextElementSibling.className, "statusbar__spacer", "the 대기 buttons stand before the spacer");
  assert.equal(waiting[0].previousElementSibling.dataset.expose, "core.statusbar.layer", "the 대기 buttons follow the layer buttons");
});
