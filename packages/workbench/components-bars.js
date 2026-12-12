// The bar components of the web workbench (F1290-11): the status bar and its items. The status bar of the work screen and the status line
// of the project home are the bars of statusBar in docs/spec/components/status.json (F1987-7.05), so the items of a bar keep one structure
// in every screen that shows them.
import { cardToolRowElement } from "./components-card.js";
import { drawActivity } from "./activity.js";
import { designIcon } from "./icons.js";
import declaration from "./workbench.json" with { type: "json" };

// generated:begin statusBar by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the div of the status bar of a window in the document doc and returns it. */
export function statusBarElement(doc, { size = null } = {}) {
  return statusBarApply(doc.createElement("div"), { size });
}

/** Sets the class and the attributes of statusBar on root, an element that the caller holds, and returns root. */
export function statusBarApply(root, { size = null } = {}) {
  root.className = "statusbar";
  if (size !== null && size[0] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minWidth = "0";
  } else if (size !== null && size[0] !== null) root.style.width = `${size[0]}px`;
  if (size !== null && size[1] === "fill") {
    root.style.flex = "1 1 0";
    root.style.minHeight = "0";
  } else if (size !== null && size[1] !== null) root.style.height = `${size[1]}px`;
  return root;
}

/** Creates the status bar of the work screen as the element core.statusbar, its slots in the order of the spec, in root. values() gives its
 * values {project, cards, theme, mode, settingsKey} when it draws, and bind(element, command, params) binds the command of a button.
 * draw(visible) shows the bar and writes its texts, or hides it when visible is false.
 */
export function createWorkStatusBar(root, { values, bind }) {
  const doc = root.ownerDocument;
  statusBarApply(root);
  const slots = [
    statusButtonElement(doc, { name: "core.statusbar.home", label: "홈" }),
    statusTextElement(doc, { name: "core.statusbar.project" }),
    statusTextElement(doc, { name: "core.statusbar.cards" }),
    statusTextElement(doc, { name: "core.statusbar.theme" }),
    statusSpacerElement(doc),
    statusTextElement(doc),
  ];
  bind(slots[0], "core.home.show", {});
  root.append(...slots);
  return {
    draw(visible) {
      root.hidden = !visible;
      if (!visible) return;
      const { project, cards, theme, mode, settingsKey } = values();
      slots[1].textContent = `${project}`;
      slots[1].hidden = !project;
      slots[2].textContent = `카드 ${cards}`;
      slots[3].textContent = `${theme} · ${mode}`;
      slots[5].textContent = `${settingsKey} 설정`;
      slots[5].hidden = !settingsKey;
    },
  };
}

/** Creates the status line of the project home as the element core.home.status, its slots in the order of the spec, in root. values() gives
 * its values {projects, open, enabled, installed, pluginsRead, canReturn} when it draws, and bind(element, command, params) binds the
 * command of a button. draw(visible) shows the bar and writes its texts, or hides it when visible is false.
 */
export function createHomeStatusBar(root, { values, bind }) {
  const doc = root.ownerDocument;
  statusBarApply(root);
  const slots = [
    statusTextElement(doc, { name: "core.home.status.projects" }),
    statusTextElement(doc, { text: "·" }),
    statusTextElement(doc, { name: "core.home.status.open" }),
    statusTextElement(doc, { name: "core.home.status.plugins" }),
    statusButtonElement(doc, { name: "core.home.status.back", label: "← 작업 화면으로" }),
    statusSpacerElement(doc),
    statusButtonElement(doc, { name: "core.home.status.new", label: "+ 새 창" }),
  ];
  bind(slots[4], "core.home.back", {});
  bind(slots[6], "core.window.new", {});
  root.append(...slots);
  return {
    draw(visible) {
      root.hidden = !visible;
      if (!visible) return;
      const { projects, open, enabled, installed, pluginsRead, canReturn } = values();
      slots[0].textContent = `프로젝트 ${projects}`;
      slots[2].textContent = `열림 ${open}`;
      slots[3].textContent = `플러그인 ${enabled}/${installed}`;
      slots[3].hidden = !pluginsRead;
      slots[4].hidden = !canReturn;
    },
  };
}
// generated:end statusBar

// generated:begin statusText by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates one text item of a status bar in one line of the size statusbar-text in the document doc, showing text, exposed when name is a string. */
export function statusTextElement(doc, { name = null, text = "" } = {}) {
  const el = doc.createElement("span");
  el.className = "statusbar__item";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end statusText

// generated:begin statusButton by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates a button item of a status bar: its label in one line of the size statusbar-text in the document doc, showing label, exposed as the element name. */
export function statusButtonElement(doc, { name, label } = {}) {
  const el = doc.createElement("button");
  el.className = "statusbar__item";
  el.type = "button";
  el.dataset.expose = name;
  el.textContent = label;
  return el;
}
// generated:end statusButton

// generated:begin statusSpacer by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the flexible space that moves the items after it to the end of a status bar in the document doc. */
export function statusSpacerElement(doc) {
  const el = doc.createElement("span");
  el.className = "statusbar__spacer";
  return el;
}
// generated:end statusSpacer

// generated:begin statusDot by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the round run-state dot of a member or a work item in the document doc, in the tone of state. */
export function statusDotElement(doc, { state = null } = {}) {
  const el = doc.createElement("span");
  el.className = "status-dot";
  if (state !== null) el.dataset.state = state;
  return el;
}
// generated:end statusDot

// generated:begin statusLayerIcon by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the button for one layer in the status bar, with its plugin icon, title and declared activity in the document doc, showing label, exposed as the element name. */
export function statusLayerIconElement(doc, { name, label, icon, bounds = "0 0 16 16", item = "", activity = "idle", pressed = false } = {}) {
  const el = doc.createElement("button");
  el.className = "statusbar__layer";
  el.type = "button";
  el.setAttribute("aria-pressed", String(pressed));
  el.dataset.activity = activity;
  el.dataset.activity = activity;
  if (!["attention","running","failed","idle"].includes(activity)) throw new Error("statusLayerIcon activity must be attention, running, failed, or idle");
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  const iconEl = doc.createElementNS("http://www.w3.org/2000/svg", "svg");
  iconEl.setAttribute("viewBox", bounds);
  iconEl.setAttribute("aria-hidden", "true");
  iconEl.innerHTML = icon;
  const labelEl = doc.createElement("span");
  labelEl.className = "statusbar__layer__label";
  labelEl.textContent = label;
  el.append(iconEl, labelEl);
  return el;
}
// generated:end statusLayerIcon


/** Creates the toolbar of the card tools in the document doc, the row of the acts of a card header. */
export function cardToolbarElement(doc) {
  // The row is cardToolRow of the spec: the tools inside its framed padding at the end of the head.
  return cardToolRowElement(doc);
}

/** The layer buttons of the status bar root: draw(layers) draws a button of each layer, by drawLayerStatusIcons, only when a layer, its
 * title, icon, activity or shown state changed since the last draw, so a draw of the plane that changes no layer adds no work
 * (docs/spec/activity.md#drawing, F1983). */
export function createLayerStatusIcons(root, bind) {
  // The key of the layers that the bar drew last, null before its first draw.
  let drawn = null;
  return {
    draw(layers) {
      const key = JSON.stringify(layers.map(({ tab, plugin, title, icon, activity, shown }) => [tab, plugin, title, icon, activity, shown]));
      if (key === drawn) return;
      drawn = key;
      drawLayerStatusIcons(root, layers, bind);
    },
  };
}

/** Draws the button of each layer of layers in root, the status bar, before its spacer: the plugin icon, the icon of the activity and the
 * title of the layer, named by the name of its activity and its title (docs/spec/activity.md#drawing), whose press runs core.layer.show
 * while the layer is hidden and core.layer.hide while it is shown (F1983). The buttons of the previous draw leave first. */
export function drawLayerStatusIcons(root, layers, bind) {
  for (const previous of root.querySelectorAll(":scope > [data-layer-status-item]")) previous.remove();
  const spacer = root.querySelector(":scope > .statusbar__spacer");
  // default: a bar of no spacer, as the status line of the home, draws no layer button.
  if (!spacer) return;
  for (const layer of layers) {
    const button = statusLayerIconElement(root.ownerDocument, {
      name: "core.statusbar.layer",
      label: layer.title ?? layer.plugin, // default: until a title arrives, the chip uses its plugin id.
      icon: "",
      item: layer.tab,
      activity: layer.activity ?? "idle", // default: a layer without reported activity is idle.
      pressed: layer.shown,
    });
    button.dataset.layerStatusItem = layer.tab;
    const glyph = button.querySelector("svg");
    glyph.setAttribute("data-plugin-icon", layer.tab);
    // default: a layer whose plugin declares no icon draws an empty glyph.
    glyph.innerHTML = layer.icon ?? "";
    const title = button.querySelector(".statusbar__layer__label");
    drawActivity(button, title, layer.activity ?? null, "core.activity.layer"); // default: no reported activity has no activity icon.
    button.setAttribute("aria-label", layer.activity ? `${declaration.activities[layer.activity]} ${title.textContent}` : title.textContent);
    bind(button, layer.shown ? "core.layer.hide" : "core.layer.show", { tab: layer.tab });
    root.insertBefore(button, spacer);
  }
}
