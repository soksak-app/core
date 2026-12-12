// The head of a layer (docs/spec/plugins.md#layer-head): the view of a tab that core.layers lists gets, from @soksak/plugin-api, the head
// of the layer in its document: the tab chip with its grip, the icon of the plugin and the title, the badge of the declared activity, the
// move area, the buttons that return the layer to its home card when it has one, hide it and end it, and the edges that resize the
// layer. Each control runs its core command with the tab of the layer, and the head leaves the document when the layer becomes a tab
// again.
import assert from "node:assert/strict";
import test from "node:test";
import { installLayerFrame } from "../layer-frame.js";
import { openView, turn } from "../testing.js";
import { UI_STYLE, designIcon } from "../ui.js";
import { FRAMES_STYLE } from "../ui-frames-style.js";

const TAB = "tab-b";
const ICON = '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/></svg>';
const FRAME = { x: 400, y: 200, width: 460, height: 330 };
const layer = (extra = {}) => ({ tab: TAB, plugin: "probe", title: "e2e-tester · 브라우저", frame: FRAME, shown: true, home: "card-1",
  activity: "running", ...extra });
const GRID = { cards: [
  { id: "left", fixed: true, tabs: [] },
  { id: "card-1", fixed: false, tabs: [{ tab: "tab-a", title: "작업 카드", active: true }] },
] };
const start = (extra = {}) => ({ surface: TAB, params: null, origin: { directory: null }, project: null, section: null, dialog: null,
  icon: ICON, ...extra });

/** Opens the view of the tab with the statuses and returns the view, the commands it ran and its exposed elements. */
async function open({ layers = [layer()], commands = {}, startValues = start(), grid = GRID, install = true } = {}) {
  const ran = [];
  const record = (name) => (params) => { ran.push([name, params]); return null; };
  const view = await openView("probe", { start: startValues, host: {
    // core.layers and the commands of a layer are core entries in the view exposure.
    declarations: {},
    contributions: [],
    statuses: { "core.layers": layers, "core.grid": grid },
    commands: {
      "core.layer.hide": record("core.layer.hide"),
      "core.layer.off": record("core.layer.off"),
      "core.layer.place": record("core.layer.place"),
      "core.layer.drag": record("core.layer.drag"),
      "core.layout.move": record("core.layout.move"),
      "core.tab.overlay": record("core.tab.overlay"),
      ...commands,
    },
  } });
  const exposed = new Map();
  const errors = [];
  const expose = { element: (name, elements) => { exposed.set(name, elements); return Promise.resolve(); } };
  const stop = install ? installLayerFrame(view.bridge, { window: view.window, report: (error) => errors.push(error), expose }) : null;
  await view.settled();
  return { view, ran, exposed, errors, stop };
}

const headOf = (view) => view.window.document.querySelector("sok-layer-frame")?.shadowRoot ?? null;
const button = (head, label) => [...head.querySelectorAll("button")].find((el) => el.textContent.trim() === label) ?? null;
// A press runs its command in a later task of the window, so the wait takes that task.
const task = (view) => new Promise((resolve) => view.window.setTimeout(resolve, 0));
const press = async (view, el) => {
  el.dispatchEvent(new view.window.MouseEvent("click", { bubbles: true }));
  await turn();
  await task(view);
  await view.settled();
};
const pointer = (view, el, type, init) => el.dispatchEvent(new view.window.MouseEvent(type, { bubbles: true, ...init }));

test("core registers layer head elements instead of asking the tab surface to register core names", { timeout: 5000 }, async () => {
  const { view } = await open({ install: false });
  void view.bridge;
  await view.settled();
  const registrations = view.calls.filter(({ command }) => command === "core.exposure.register")
    .map(({ params }) => params);
  for (const name of ["core.layer.chip", "core.layer.move", "core.layer.resize", "core.layer.home", "core.tab.overlay", "core.layer.hide", "core.layer.off"]) {
    assert.ok(registrations.some(({ kind, name: registered }) => kind === "element" && registered === name), `${name} was not registered through core`);
  }
  assert.deepEqual(view.calls.filter(({ command, params }) => command === "runtime.native.call" && params.name === "registered"
    && params.payload.kind === "element" && params.payload.name.startsWith("core.")), [], "the tab surface registered core elements");
  assert.ok(headOf(view), "the view bridge did not install the layer head");
  await view.close();
});

test("the view of a layer draws the head of the layer from core.layers and core.grid", { timeout: 5000 }, async () => {
  const { view, exposed, errors } = await open();
  const head = headOf(view);
  assert.ok(head, "the layer view has no head");
  const chip = head.querySelector(".sok-layer__chip");
  // The grip is the first child of the chip, the declared icon settings-grip (layerChip of docs/spec/components/frames.json).
  const grip = view.window.document.createElement("span");
  grip.innerHTML = designIcon("settings-grip");
  assert.ok(chip.firstElementChild.isEqualNode(grip.firstElementChild), "the chip has no grip");
  assert.ok(chip.querySelector(".sok-layer__icon svg"), "the chip does not draw the icon of the plugin");
  assert.equal(chip.querySelector(".sok-layer__title").textContent, "e2e-tester · 브라우저");
  assert.equal(head.querySelector(".badge, .set-badge").textContent.trim(), "작업 중");
  assert.ok(head.querySelector(".sok-layer__move"), "the head has no move area");
  const home = button(head, "카드로 돌려놓기");
  assert.ok(home, "a layer with a home card has no 카드로 돌려놓기");
  assert.equal(home.title, "작업 카드");
  assert.ok(button(head, "닫기") && button(head, "끄기"));
  assert.equal(head.querySelectorAll(".sok-layer__edge").length, 8);
  for (const name of ["core.layer.chip", "core.layer.move", "core.layer.resize", "core.layer.home", "core.layer.hide", "core.layer.off"]) {
    assert.ok(exposed.has(name), `${name} is not exposed`);
  }
  assert.equal(exposed.get("core.layer.resize")().length, 8);
  // The root is marked as the document of the layer frame, whose generated rule starts the body at layer-head-h, below the head.
  assert.ok(view.window.document.documentElement.classList.contains("sok-layer"), "the root is not marked as the document of the layer frame");
  assert.match(FRAMES_STYLE, /:root\.sok-layer body \{[^}]*top: var\(--layer-head-h\) !important;/);
  assert.deepEqual(errors, []);
  await view.close();
});

test("the chip draws the declared activity dot before the title, or none without an activity", { timeout: 5000 }, async () => {
  const { view } = await open({ layers: [layer({ activity: "attention" })] });
  const chip = headOf(view).querySelector(".sok-layer__chip");
  const dot = () => chip.querySelector(".set-activity-dot");
  assert.ok(dot(), "the chip has no activity dot");
  assert.equal(dot().nextElementSibling, chip.querySelector(".sok-layer__title"), "the activity dot does not precede the title");
  assert.equal(dot().dataset.activity, "attention");

  for (const [activity, token] of [["attention", "focus"], ["running", "rail"], ["failed", "fail"], ["idle", "muted"]]) {
    await view.change.status("core.layers", [layer({ activity })]);
    await view.settled();
    assert.equal(dot()?.dataset.activity, activity, `${activity} activity dot is missing or stale`);
    assert.match(UI_STYLE, new RegExp(`\\.set-activity-dot\\[data-activity="${activity}"\\]\\s*\\{[^}]*background:\\s*var\\(--${token}\\)`),
      `${activity} dot does not use the ${token} theme token`);
  }

  await view.change.status("core.layers", [layer({ activity: null })]);
  await view.settled();
  assert.equal(dot(), null, "a tab without an activity shows a dot");
  await view.close();
});

test("카드로 돌려놓기, 닫기 and 끄기 run their core commands with the tab of the layer", { timeout: 5000 }, async () => {
  const { view, ran } = await open();
  const head = headOf(view);
  await press(view, button(head, "카드로 돌려놓기"));
  await press(view, button(head, "닫기"));
  await press(view, button(head, "끄기"));
  assert.deepEqual(ran, [
    ["core.layout.move", { tab: TAB, card: "card-1" }],
    ["core.layer.hide", { tab: TAB }],
    ["core.layer.off", { tab: TAB }],
  ]);
  await view.close();
});

test("a layer without a home card has no 카드로 돌려놓기, and the badge follows the declared activity", { timeout: 5000 }, async () => {
  const { view } = await open({ layers: [layer({ home: null, activity: "attention" })] });
  const head = headOf(view);
  assert.equal(button(head, "카드로 돌려놓기"), null);
  assert.equal(head.querySelector(".set-badge").textContent.trim(), "확인 필요");
  await view.change.status("core.layers", [layer({ home: null, activity: "idle" })]);
  await view.settled();
  assert.equal(headOf(view).querySelector(".set-badge"), null, "an idle layer shows a badge");
  await view.close();
});

test("a drag of the move area places the layer at the moved frame, one place at a time with the latest frame", { timeout: 5000 }, async () => {
  const held = [];
  const { view, ran } = await open({ commands: {
    "core.layer.place": (params) => { ran.push(["core.layer.place", params]); return new Promise((resolve) => { held.push(resolve); }); },
  } });
  const move = headOf(view).querySelector(".sok-layer__move");
  pointer(view, move, "pointerdown", { screenX: 500, screenY: 300, clientX: 100, clientY: 10, button: 0 });
  pointer(view, move, "pointermove", { screenX: 510, screenY: 305 });
  pointer(view, move, "pointermove", { screenX: 520, screenY: 310 });
  pointer(view, move, "pointermove", { screenX: 530, screenY: 320 });
  await turn();
  // The first place is in flight, so the later moves wait and only the latest frame follows it.
  assert.deepEqual(ran, [["core.layer.place", { tab: TAB, frame: { x: 410, y: 205, width: 460, height: 330 } }]]);
  held.shift()(null);
  await turn();
  await turn();
  assert.deepEqual(ran.at(-1), ["core.layer.place", { tab: TAB, frame: { x: 430, y: 220, width: 460, height: 330 } }]);
  assert.equal(ran.length, 2);
  pointer(view, move, "pointerup", { screenX: 530, screenY: 320 });
  held.shift()(null);
  await turn();
  await turn();
  assert.equal(ran.length, 2, "a release at the last frame places the layer again");
  await view.close();
});

test("a drag of the west edge resizes the layer and keeps its east side, down to the least size", { timeout: 5000 }, async () => {
  const { view, ran } = await open();
  const west = headOf(view).querySelector('.sok-layer__edge[data-edge="w"]');
  pointer(view, west, "pointerdown", { screenX: 400, screenY: 400, button: 0 });
  pointer(view, west, "pointermove", { screenX: 1000, screenY: 400 });
  pointer(view, west, "pointerup", { screenX: 1000, screenY: 400 });
  await turn();
  await turn();
  assert.deepEqual(ran.at(-1), ["core.layer.place", { tab: TAB, frame: { x: 660, y: 200, width: 200, height: 330 } }]);
  await view.close();
});

test("a drag of the tab chip sends the window points of the drag and drops or cancels it", { timeout: 5000 }, async () => {
  const { view, ran } = await open();
  const chip = headOf(view).querySelector(".sok-layer__chip");
  pointer(view, chip, "pointerdown", { screenX: 420, screenY: 215, clientX: 20, clientY: 15, button: 0 });
  pointer(view, chip, "pointermove", { screenX: 300, screenY: 100, clientX: -100, clientY: -100 });
  await turn();
  pointer(view, chip, "pointerup", { screenX: 300, screenY: 100, clientX: -100, clientY: -100 });
  await turn();
  await turn();
  assert.deepEqual(ran, [
    ["core.layer.drag", { tab: TAB, x: 300, y: 100, phase: "move" }],
    ["core.layer.drag", { tab: TAB, x: 300, y: 100, phase: "drop" }],
  ]);
  ran.length = 0;
  pointer(view, chip, "pointerdown", { screenX: 420, screenY: 215, clientX: 20, clientY: 15, button: 0 });
  pointer(view, chip, "pointermove", { screenX: 380, screenY: 215, clientX: -20, clientY: 15 });
  await turn();
  view.window.dispatchEvent(new view.window.KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  await turn();
  await turn();
  assert.deepEqual(ran, [
    ["core.layer.drag", { tab: TAB, x: 380, y: 215, phase: "move" }],
    ["core.layer.drag", { tab: TAB, x: 380, y: 215, phase: "cancel" }],
  ]);
  await view.close();
});

test("the head leaves the document when the layer becomes a tab, and a tab that is no layer has none", { timeout: 5000 }, async () => {
  const { view, exposed } = await open();
  assert.ok(headOf(view));
  await view.change.status("core.layers", []);
  await view.settled();
  assert.equal(headOf(view), null);
  assert.equal(view.window.document.documentElement.classList.contains("sok-layer"), false, "the tab keeps the mark of the layer frame");
  assert.equal(exposed.get("core.layer.hide")().length, 0);
  await view.close();
  const other = await open({ layers: [layer({ tab: "tab-z" })] });
  assert.equal(headOf(other.view), null);
  await other.view.close();
});

test("a head without the icon start value draws the chip without an icon", { timeout: 5000 }, async () => {
  const { view } = await open({ startValues: start({ icon: null }) });
  const chip = headOf(view).querySelector(".sok-layer__chip");
  assert.equal(chip.querySelector(".sok-layer__icon"), null);
  assert.equal(chip.querySelector(".sok-layer__title").textContent, "e2e-tester · 브라우저");
  await view.close();
});

// The overlays of the tab of a layer (docs/spec/plugins.md#tab-overlays): the head draws one toggle for each overlay of the tab, and the
// view that holds the seat of the layer, the shown overlay of its tab too, draws the head.
const LOG = "gui.log";
/** core.grid with the tab of the layer in the card card-1, its home, whose overlay log is shown as shown. */
const overlayGrid = (shown) => ({ cards: [
  { id: "left", fixed: true, tabs: [] },
  { id: "card-1", fixed: false, tabs: [{ tab: "tab-a", title: "작업 카드", active: true, layer: false, overlays: [] },
    { tab: TAB, title: "e2e-tester", active: false, layer: true, overlays: [{ overlay: LOG, label: "LOG", shown }] }] },
], layers: [] });
// A toggle of the head has the text, the accessible name (the text of its label, controlsOverlayToggle of
// docs/spec/components/controls.json), the pressed state and the tooltip of the toggle of a card head.
const toggles = (head) => [...head.querySelectorAll('[data-expose="core.tab.overlay"]')]
  .map((el) => [el.textContent.trim(), el.querySelector(".set-overlay-toggle__label")?.textContent ?? null, el.getAttribute("aria-pressed"), el.title]);

test("the head of a layer draws one toggle for each overlay of its tab, which runs core.tab.overlay", { timeout: 5000 }, async () => {
  const { view, ran, exposed } = await open({ grid: overlayGrid(false) });
  const head = headOf(view);
  assert.deepEqual(toggles(head), [["LOG", "LOG", "false", "LOG 보기"]]);
  // The toggle is the OverlayToggle of the kit, which the stylesheet of the kit draws; the head adds no look of its own.
  assert.equal(head.querySelector('[data-expose="core.tab.overlay"]').className, "set-overlay-toggle");
  assert.ok(![...head.getRootNode().querySelectorAll("style")].some((style) => style.textContent !== UI_STYLE && style.textContent.includes("toggle")),
    "the head styles the toggle itself");
  assert.ok(exposed.has("core.tab.overlay"), "the toggles are not exposed");
  assert.equal(exposed.get("core.tab.overlay")().length, 1);
  await press(view, head.querySelector('[data-expose="core.tab.overlay"]'));
  assert.deepEqual(ran, [["core.tab.overlay", { tab: TAB, overlay: LOG, shown: true }]]);
  await view.close();
});

test("the shown overlay of the tab of a layer draws the head of the layer in its own view", { timeout: 5000 }, async () => {
  const overlayStart = start({ surface: `overlay/${TAB}/${LOG}`, params: { tab: TAB }, icon: null });
  const { view, ran } = await open({ startValues: overlayStart, grid: overlayGrid(true) });
  const head = headOf(view);
  assert.ok(head, "the overlay that holds the seat of the layer draws no head");
  assert.equal(head.querySelector(".sok-layer__chip .sok-layer__title").textContent, "e2e-tester · 브라우저");
  assert.deepEqual(toggles(head), [["LOG", "LOG", "true", "LOG 닫고 탭 보기"]]);
  await press(view, button(head, "닫기"));
  await press(view, head.querySelector('[data-expose="core.tab.overlay"]'));
  assert.deepEqual(ran, [["core.layer.hide", { tab: TAB }], ["core.tab.overlay", { tab: TAB, overlay: LOG, shown: false }]]);
  // A hidden overlay holds no seat of the layer, so its view draws no head.
  await view.change.status("core.grid", overlayGrid(false));
  await view.settled();
  assert.equal(headOf(view), null);
  await view.close();
});

// The head is layer-head-h high and as wide as the window with its padding inside, so the head and its parts are border boxes, as the
// head of a modal is at least set-card-head-h high with its padding inside (layerHead and modalHead of docs/spec/components/frames.json).
test("the heads of a layer and of a modal are border boxes, so their padding stays inside their size", async () => {
  for (const head of [".sok-layer__head", ".sok-modal__head"]) {
    const rules = [...FRAMES_STYLE.matchAll(/\n([^\n{}]+(?:,\n[^\n{}]+)*) \{\n([^}]*)\n\}/g)].filter((match) => match[1].split(",\n").includes(head));
    assert.ok(rules.some((match) => /box-sizing: border-box;/.test(match[2])), `${head} is no border box`);
  }
});

// Each style element that the frames add to the document of the view and to their shadow roots is the generated style sheet frameSheet
// of docs/spec/components/frames.json, as topLayerSheet of the page is, so the kit creates no element of its own (F1987-71.44).
test("every style element of the head of a layer is the style sheet frameSheet", { timeout: 5000 }, async () => {
  const { view } = await open();
  // The stylesheet of the kit, UI_STYLE, is the style element of createUi in a root without adopted style sheets, which ui.js adds.
  const sheets = [...view.window.document.querySelectorAll("style"), ...headOf(view).querySelectorAll("style")].filter((sheet) => sheet.textContent !== UI_STYLE);
  // The view bridge installs the head at its start and open() installs it once more, so the document holds a sheet of each.
  assert.ok(sheets.length >= 2, `the head added ${sheets.length} style elements of its own`);
  for (const sheet of sheets) assert.equal(sheet.className, "sok-frame-sheet", `a style element of class ${sheet.className}: ${sheet.textContent.slice(0, 80)}`);
  await view.close();
});
