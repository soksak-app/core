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
 * values {project, cards, theme, mode, settingsKey, layers, folds, rooms} when it draws, and bind(element, command, params) binds the
 * command of a button. draw(visible) shows the bar and writes its texts, or hides it when visible is false.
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
  let layersDrawn = [];
  let layersKey = null;
  let foldsDrawn = [];
  let foldsKey = null;
  let roomsDrawn = [];
  let roomsKey = null;
  return {
    draw(visible) {
      root.hidden = !visible;
      if (!visible) return;
      const { project, cards, theme, mode, settingsKey, layers, folds, rooms } = values();
      slots[1].textContent = `${project}`;
      slots[1].hidden = !project;
      slots[2].textContent = `카드 ${cards}`;
      slots[3].textContent = `${theme} · ${mode}`;
      const layersNext = JSON.stringify(layers.map((entry) => [entry.tab, entry.plugin, entry.title, entry.icon, entry.activity, entry.shown, entry.form]));
      if (layersNext !== layersKey) {
        layersKey = layersNext;
        for (const part of layersDrawn) part.remove();
        layersDrawn = layers.map((entry) => {
          // default: a field that an item lacks is the empty text; an empty template gives way to the next one of its binding.
          const part = statusLayerIconElement(doc, { name: "core.statusbar.layer", label: entry.title || entry.plugin, icon: entry.icon ?? "", bounds: "0 0 16 16", item: entry.tab ?? "", activity: entry.activity || "idle", pressed: entry.shown, form: entry.form || "title" });
          // default: a part whose modifier hides its text has no text child, so its icon of the activity stands last.
          const labelText = part.children[1] ?? null;
          // default: an item without an activity draws no activity icon.
          drawActivity(part, labelText, entry.activity || null, "core.activity.layer");
          // default: a part without its text child is named by its title, which the modifier sets to its label.
          part.setAttribute("aria-label", entry.activity ? `${declaration.activities[entry.activity]} ${(labelText?.textContent ?? part.title)}` : (labelText?.textContent ?? part.title));
          bind(part, entry.shown ? "core.layer.hide" : "core.layer.show", { tab: entry.tab });
          root.insertBefore(part, slots[4]);
          return part;
        });
      }
      const foldsNext = JSON.stringify(folds.map((entry) => [entry.kind, entry.label, entry.attention]));
      if (foldsNext !== foldsKey) {
        foldsKey = foldsNext;
        for (const part of foldsDrawn) part.remove();
        foldsDrawn = folds.map((entry) => {
          // default: a field that an item lacks is the empty text.
          const part = statusFoldElement(doc, { name: "core.statusbar.fold", label: entry.label ?? "", item: entry.kind ?? "", attention: entry.attention });
          bind(part, "core.layers.folded", { kind: entry.kind });
          root.insertBefore(part, slots[4]);
          return part;
        });
      }
      const roomsNext = JSON.stringify(rooms.map((entry) => [entry.room, entry.count]));
      if (roomsNext !== roomsKey) {
        roomsKey = roomsNext;
        for (const part of roomsDrawn) part.remove();
        roomsDrawn = rooms.map((entry) => {
          // default: a field that an item lacks is the empty text.
          const part = statusWaitingElement(doc, { name: "core.statusbar.waiting", label: `대기 ${entry.count}`, item: entry.room ?? "" });
          // default: an optional field that an item lacks or leaves empty is sent as null.
          bind(part, "core.layers.waiting", { room: entry.room || null });
          root.insertBefore(part, slots[4]);
          return part;
        });
      }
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
export function statusLayerIconElement(doc, { name, label, icon, bounds = "0 0 16 16", item = "", activity = "idle", pressed = false, form = "title" } = {}) {
  if (!["title","short","icon"].includes(form)) throw new Error(`statusLayerIcon form ${form} is not one of title, short, icon`);
  const el = doc.createElement("button");
  el.className = "statusbar__layer";
  el.type = "button";
  el.setAttribute("aria-pressed", String(pressed));
  el.dataset.activity = activity;
  el.dataset.form = form;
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
  el.append(iconEl);
  if (!(form === "icon")) el.append(labelEl);
  if (form === "icon") {
    el.setAttribute("aria-label", label);
    el.title = label;
  }
  return el;
}
// generated:end statusLayerIcon

// generated:begin statusWaiting by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the button of the idle layers of one room in the status bar, the waiting label and their count, whose press opens the list of them in the document doc, showing label, exposed as the element name. */
export function statusWaitingElement(doc, { name, label, item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "statusbar__waiting";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.textContent = label;
  return el;
}
// generated:end statusWaiting

// generated:begin statusFold by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the button of the folded layer buttons in the status bar, the running fold or the attention and running lump keyed by its kind, whose press opens the list of them, with an outline in warn while it holds a layer that needs the person in the document doc, showing label, exposed as the element name. */
export function statusFoldElement(doc, { name, label, item = "", attention = false } = {}) {
  const el = doc.createElement("button");
  el.className = "statusbar__fold";
  el.type = "button";
  el.classList.toggle("statusbar__fold--attention", attention);
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  const labelEl = doc.createElement("span");
  labelEl.className = "statusbar__fold__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end statusFold

// generated:begin statusLayer by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the div of a layer in the status bar: the icon of its tab, its activity and its count stand together in the document doc and returns it. */
export function statusLayerElement(doc) {
  return statusLayerApply(doc.createElement("div"));
}

/** Sets the class and the attributes of statusLayer on root, an element that the caller holds, and returns root. */
export function statusLayerApply(root) {
  root.className = "statusbar__layer-group";
  return root;
}
// generated:end statusLayer


/** Creates the toolbar of the card tools in the document doc, the row of the acts of a card header. */
export function cardToolbarElement(doc) {
  // The row is cardToolRow of the spec: the tools inside its framed padding at the end of the head.
  return cardToolRowElement(doc);
}
