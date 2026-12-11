// The head of a layer (docs/spec/plugins.md#layer-head). A layer presents the tab surface itself in a floating frame, so the page of the
// plugin draws no frame of its own: @soksak/plugin-api draws the head in the document of the view, on every host, while core.layers lists
// the surface of the view, and removes it when the layer becomes a tab again, in the same document. The head holds the tab chip (grip,
// the icon of the plugin and the title), the badge of the declared activity, the move area, the button that returns the layer to its
// home card when it has one, a toggle for each overlay of the tab, the button that hides the layer and the button that ends it; eight
// edges resize the layer. Each control runs its core command with the tab of the layer and is an element of the window. The shown
// overlay of the tab of a layer holds the seat of the layer, so the view of that overlay draws the head too. The module imports only
// modules of this package, so the core root serves it to a view.
import { controlsActivityDotElement } from "./ui-shapes.js";
import { createBinder } from "./binder.js";
import { createUi, designIcon } from "./ui.js";
import { frameSheetElement, layerChipElement, layerChipIconElement, layerChipTitleElement, layerEdgeElement, layerEdgePlace, layerHeadElement, layerHeadPlace, layerLineElement,
  layerMoveElement, layerSlotElement } from "./ui-frames.js";
import { FRAMES_STYLE, LAYER_HEAD_HEIGHT } from "./ui-frames-style.js";

/** The height of the head in points, the chrome metric layer-head-h; the body of the page starts below it. */
export { LAYER_HEAD_HEIGHT };
/** The least size of a layer that a drag of an edge leaves, in points. */
export const LAYER_LEAST = Object.freeze({ width: 200, height: 120 });
// The distance in points that a press on the chip moves before it is a tab drag.
const DRAG_START = 4;

// The badge of each declared activity of a tab (docs/spec/activity.md); an idle layer has none.
const ACTIVITY_BADGES = Object.freeze({
  attention: { text: "확인 필요", tone: "warn" },
  running: { text: "작업 중", tone: "acc" },
  failed: { text: "실패", tone: "err" },
});

const LAYER_ELEMENTS = ["core.layer.chip", "core.layer.move", "core.layer.resize", "core.layer.home", "core.tab.overlay", "core.layer.hide", "core.layer.off"];

// The edges of the frame, each named by the sides of the frame that its drag moves.
const EDGES = ["n", "s", "e", "w", "ne", "nw", "se", "sw"];

const FRAME_STYLE = `
body {
  position: fixed !important; box-sizing: border-box !important; margin: 0 !important; width: auto !important; height: auto !important;
  top: var(--sok-layer-top) !important; left: 0 !important; right: 0 !important; bottom: 0 !important; overflow: hidden !important;
}
sok-layer-frame { position: fixed; display: block; z-index: 2147483647; top: 0; left: 0; right: 0; height: 0; }
`;

// The host of the head takes no inherited style of the page of the view; the parts of the head draw from the generated rules of frames.css
// (docs/spec/components/frames.json), which the kit carries as FRAMES_STYLE.
const HEAD_STYLE = `
:host { all: initial; display: block; }
`;


/** The text of a card: the label or title of its active tab, or its id. */
function cardText(card) {
  // default: a card without an active tab is named by its id.
  const active = card.tabs?.find((tab) => tab.active) ?? null;
  // default: an active tab without a label or title is named by the card id.
  return active?.label ?? active?.title ?? card.id;
}

/**
 * The frame of a drag of the edge `edge` from the frame `from` by dx and dy points: each moved side follows the pointer, and the
 * opposite side stays, down to the least size.
 */
export function resizedFrame(from, edge, dx, dy) {
  let { x, y, width, height } = from;
  if (edge.includes("e")) width = Math.max(LAYER_LEAST.width, from.width + dx);
  if (edge.includes("s")) height = Math.max(LAYER_LEAST.height, from.height + dy);
  if (edge.includes("w")) {
    width = Math.max(LAYER_LEAST.width, from.width - dx);
    x = from.x + from.width - width;
  }
  if (edge.includes("n")) {
    height = Math.max(LAYER_LEAST.height, from.height - dy);
    y = from.y + from.height - height;
  }
  return { x, y, width, height };
}

/**
 * A sender of one command whose params replace each other: one run at a time, and a run that ends sends the latest params that came
 * meanwhile, so a drag that moves faster than the commands answer sends its last state and no stale one.
 */
function latestSender(run, report) {
  let busy = false;
  let next = null;
  const pump = () => {
    if (busy || next === null) return;
    const params = next;
    next = null;
    busy = true;
    Promise.resolve().then(() => run(params)).catch(report).finally(() => {
      busy = false;
      pump();
    });
  };
  return (params) => {
    next = params;
    pump();
  };
}

/**
 * Draws the head of the layer of the view in its document while core.layers lists its surface, and keeps it current with core.layers and
 * core.grid. bridge is the view bridge (createViewBridge); report receives the error of a refused command; expose is the core exposure of
 * the view document. Returns a function that removes the head and ends its watches.
 */
export function installLayerFrame(bridge, { window: win = globalThis.window, report, expose, repliesTaken = () => Promise.resolve() }) {
  if (typeof report !== "function") throw new TypeError("installLayerFrame requires the report function");
  if (typeof expose?.element !== "function") throw new TypeError("installLayerFrame requires the core exposure of the view document");
  const start = win.sokSurface;
  if (start === undefined || start === null || start.dialog !== null || start.section !== null) {
    throw new Error(`view ${start?.surface} is no tab`);
  }
  const doc = win.document;
  // The view of a tab overlay has the surface overlay/<tab id>/<overlay> and the params {tab}; it draws the head of the layer of its tab
  // while it is the shown overlay of that tab (docs/spec/plugins.md#tab-overlays).
  const covered = typeof start.params?.tab === "string" ? `overlay/${start.params.tab}/` : null;
  const overlay = covered !== null && start.surface.startsWith(covered) && !start.surface.slice(covered.length).includes("/")
    ? start.surface.slice(covered.length) : null;
  const tab = overlay === null ? start.surface : start.params.tab;
  // default: a core that gives no icon start value, an earlier one, draws the chip without the icon of the plugin.
  const icon = typeof start.icon === "string" ? start.icon : null;

  let entry = null;
  let cards = [];
  // The entry of the tab of the layer in core.grid, among the tabs of the cards or of the layers without a home, or null.
  let gridTab = null;
  let frame = null;
  let shadow = null;
  let style = null;

  // A press runs its command in a later task and after the page took every reply of an element request, as a press of the frame of a modal.
  const binder = createBinder((name, params) =>
    // timer after a press: the command runs in a later task, after the page took every reply of the element request that pressed the
    // button, and no event marks that later task.
    new Promise((resolve) => win.setTimeout(resolve, 0)).then(repliesTaken).then(() => bridge.runtime.command(name, params)), {
    check(name) {
      if (!["core.layout.move", "core.layer.hide", "core.layer.off", "core.tab.overlay"].includes(name)) {
        throw new Error(`command ${name} is not a command of the head of a layer`);
      }
    },
  });
  const place = latestSender((params) => bridge.runtime.command("core.layer.place", params), report);
  const drag = latestSender((params) => bridge.runtime.command("core.layer.drag", params), report);

  /** Follows a drag from the press `down` on `el`: moved(dx, dy, event) for each move, ended(event, cancelled) once. */
  const follow = (el, down, moved, ended) => {
    // default: a document without pointer capture, as in a test document, still delivers the moves to the element under the pointer.
    el.setPointerCapture?.(down.pointerId);
    const onMove = (event) => moved(event.screenX - down.screenX, event.screenY - down.screenY, event);
    const finish = (event, cancelled) => {
      el.removeEventListener("pointermove", onMove);
      el.removeEventListener("pointerup", onUp);
      el.removeEventListener("pointercancel", onCancel);
      win.removeEventListener("keydown", onKey, true);
      ended(event, cancelled);
    };
    const onUp = (event) => finish(event, false);
    const onCancel = (event) => finish(event, true);
    const onKey = (event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      finish(event, true);
    };
    el.addEventListener("pointermove", onMove);
    el.addEventListener("pointerup", onUp);
    el.addEventListener("pointercancel", onCancel);
    win.addEventListener("keydown", onKey, true);
  };

  const onMovePress = (event) => {
    if (event.button !== 0 || entry === null) return;
    event.preventDefault();
    const from = entry.frame;
    let last = from;
    follow(event.currentTarget, event, (dx, dy) => {
      last = { x: from.x + dx, y: from.y + dy, width: from.width, height: from.height };
      place({ tab, frame: last });
    }, (_event, cancelled) => {
      // A cancelled move returns the layer to the frame where the drag started.
      if (cancelled && last !== from) place({ tab, frame: from });
    });
  };
  const onEdgePress = (event) => {
    if (event.button !== 0 || entry === null) return;
    event.preventDefault();
    const from = entry.frame;
    const edge = event.currentTarget.dataset.edge;
    follow(event.currentTarget, event, (dx, dy) => place({ tab, frame: resizedFrame(from, edge, dx, dy) }), (_event, cancelled) => {
      if (cancelled) place({ tab, frame: from });
    });
  };
  // The points of a tab drag are window points: the view lies at its frame, so a point of the view is the frame origin plus the client
  // point, also outside the view, where the pointer that the view captured goes.
  const onChipPress = (event) => {
    if (event.button !== 0 || entry === null) return;
    event.preventDefault();
    const origin = { x: entry.frame.x, y: entry.frame.y };
    let point = null;
    follow(event.currentTarget, event, (dx, dy, moved) => {
      if (point === null && Math.hypot(dx, dy) < DRAG_START) return;
      point = { x: origin.x + moved.clientX, y: origin.y + moved.clientY };
      drag({ tab, ...point, phase: "move" });
    }, (ended, cancelled) => {
      // A press that never moved far enough is no tab drag, so core hears nothing of it.
      if (point === null) return;
      // default: an Escape key or a cancelled pointer has no point of its own, so the drag ends at its last point.
      if (!cancelled) point = { x: origin.x + ended.clientX, y: origin.y + ended.clientY };
      drag({ tab, ...point, phase: cancelled ? "cancel" : "drop" });
    });
  };

  // The parts of the head that change with core.layers and core.grid; the chip, the move area and the edges stay for the life of the
  // head, so a drag keeps its element while each place of the drag changes the frame that core.layers reports.
  let parts = null;
  const remove = () => {
    frame?.remove();
    style?.remove();
    doc.documentElement.style.removeProperty("--sok-layer-top");
    frame = null;
    shadow = null;
    style = null;
    parts = null;
  };
  const mount = () => {
    style = frameSheetElement(doc);
    style.textContent = FRAME_STYLE;
    // default: a document without a head takes the style at the start of its root element.
    (doc.head ?? doc.documentElement).prepend(style);
    doc.documentElement.style.setProperty("--sok-layer-top", `${LAYER_HEAD_HEIGHT}px`);
    frame = doc.createElement("sok-layer-frame");
    doc.documentElement.append(frame);
    shadow = frame.attachShadow({ mode: "open" });
    const own = frameSheetElement(doc);
    own.textContent = `${HEAD_STYLE}\n${FRAMES_STYLE}`;
    shadow.append(own);
    const ui = createUi({ root: shadow, binder, report });
    const head = layerHeadPlace(layerHeadElement(doc));
    // The icon is the declared icon of the plugin of the view, markup of the plugin in its own document.
    const title = layerChipTitleElement(doc, { text: "" });
    const chip = layerChipElement(doc, { grip: designIcon("settings-grip"), children: [...(icon === null ? [] : [layerChipIconElement(doc, { markup: icon })]), title] });
    chip.dataset.expose = "core.layer.chip";
    chip.title = "카드에 끌어 놓으면 그 카드의 탭이 돼요";
    chip.addEventListener("pointerdown", onChipPress);
    const badge = layerSlotElement(doc);
    const move = layerMoveElement(doc);
    move.dataset.expose = "core.layer.move";
    move.title = "끌어서 레이어 이동";
    move.addEventListener("pointerdown", onMovePress);
    const home = layerSlotElement(doc);
    const toggles = layerSlotElement(doc);
    head.append(chip, badge, move, home, toggles,
      ui.Button({ label: "닫기", variant: "ghost", size: "sm", command: "core.layer.hide", params: { tab }, expose: "core.layer.hide" }),
      ui.Button({ label: "끄기", variant: "ghost", size: "sm", command: "core.layer.off", params: { tab }, expose: "core.layer.off" }));
    shadow.append(head, layerLineElement(doc));
    for (const name of EDGES) {
      const edge = layerEdgePlace(layerEdgeElement(doc, { edge: name }), { edge: name });
      edge.dataset.expose = "core.layer.resize";
      edge.addEventListener("pointerdown", onEdgePress);
      shadow.append(edge);
    }
    parts = { ui, title, badge, home, toggles, shown: { badge: undefined, home: undefined, toggles: undefined } };
  };
  const render = () => {
    // default: a tab that core.grid does not list yet, because the two statuses change apart, has no overlays.
    const overlays = Array.isArray(gridTab?.overlays) ? gridTab.overlays : [];
    // The view of an overlay draws the head only while it holds the seat of the layer, as the shown overlay of its tab.
    if (entry === null || (overlay !== null && !overlays.some((item) => item.overlay === overlay && item.shown === true))) {
      remove();
      return;
    }
    if (frame === null) mount();
    const { ui, title, badge, home, toggles, shown } = parts;
    // default: a tab that reported no title is named by its plugin.
    const text = entry.title ?? entry.plugin;
    if (title.textContent !== text) title.textContent = text;
    // The declared component draws a 7 point dot in the activity color; a tab without an activity has none.
    const activity = ["attention", "running", "failed", "idle"].includes(entry.activity) ? entry.activity : null;
    if (shown.activity !== activity) {
      shown.activity = activity;
      title.parentElement.querySelector(".set-activity-dot")?.remove();
      if (activity !== null) title.before(controlsActivityDotElement(doc, { activity }));
    }
    // default: an activity without a badge, idle or none, shows no badge.
    const badgeOf = ACTIVITY_BADGES[entry.activity] ?? null;
    if (shown.badge !== badgeOf) {
      shown.badge = badgeOf;
      badge.replaceChildren(...(badgeOf === null ? [] : [ui.Badge(badgeOf)]));
    }
    const card = entry.home === null ? undefined : cards.find((item) => item.id === entry.home);
    // default: a home card that core.grid does not list yet, because the two statuses change apart, is named by its id.
    const homeName = card === undefined ? entry.home : cardText(card);
    const homeKey = entry.home === null ? null : `${entry.home}\n${homeName}`;
    if (shown.home !== homeKey) {
      shown.home = homeKey;
      home.replaceChildren(...(entry.home === null ? [] : [ui.Button({ label: "카드로 돌려놓기", variant: "ghost", size: "sm",
        title: homeName, command: "core.layout.move", params: { tab, card: entry.home },
        expose: "core.layer.home" })]));
    }
    // One toggle for each overlay of the tab, as the head of a card draws them (docs/spec/plugins.md#tab-overlays).
    const togglesKey = JSON.stringify(overlays.map((item) => [item.overlay, item.label, item.shown]));
    if (shown.toggles !== togglesKey) {
      shown.toggles = togglesKey;
      toggles.replaceChildren(...overlays.map((item) => {
        // default: an overlay that core.grid lists without its state is hidden.
        return ui.OverlayToggle({ label: item.label, shown: item.shown === true, command: "core.tab.overlay",
          params: { tab, overlay: item.overlay }, expose: "core.tab.overlay" });
      }));
    }
  };

  // Each control of the head of a layer is an element of the window; register its names as entries of this view document.
  for (const name of LAYER_ELEMENTS) {
    // default: a view that shows no head has no element of the head.
    expose.element(name, () => (shadow === null ? [] : [...shadow.querySelectorAll(`[data-expose="${name}"]`)])).catch(report);
  }
  const stops = [];
  stops.push(bridge.runtime.status.watch("core.layers", (value) => {
    // default: a window without layers reports none, and the view is then a tab.
    const list = Array.isArray(value) ? value : [];
    // default: a surface that core.layers does not list is a tab.
    entry = list.find((item) => item.tab === tab) ?? null;
    render();
  }));
  stops.push(bridge.runtime.status.watch("core.grid", (value) => {
    // default: a window without a grid has no card to name.
    cards = Array.isArray(value?.cards) ? value.cards : [];
    // default: a grid without the member layers lists no layer without a home, and a card without tabs holds none.
    const listed = [...cards.flatMap((card) => (Array.isArray(card.tabs) ? card.tabs : [])),
      ...(Array.isArray(value?.layers) ? value.layers : [])];
    // default: a tab that core.grid does not list has no entry.
    gridTab = listed.find((item) => item.tab === tab) ?? null;
    render();
  }));
  return () => {
    for (const stop of stops) Promise.resolve(stop).then((fn) => (typeof fn === "function" ? fn() : undefined));
    remove();
  };
}
