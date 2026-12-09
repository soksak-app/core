// The bar components of the web workbench (F1290-11): the status bar and its items. The status bar of the work screen and the status line
// of the project home are the bars of statusBar in docs/spec/components/status.json (F1987-7.05), so the items of a bar keep one structure
// in every screen that shows them.
import { cardToolRowElement } from "./components-card.js";

// generated:begin statusBar by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Creates the div of the status bar of a window in the document doc and returns it. */
export function statusBarElement(doc) {
  return statusBarApply(doc.createElement("div"));
}

/** Sets the class and the attributes of statusBar on root, an element that the caller holds, and returns root. */
export function statusBarApply(root) {
  root.className = "statusbar";
  return root;
}

/** Creates the status bar of the work screen as the element core.statusbar, its slots in the order of the spec, in root. values() gives its
 * values {project, cards, theme, mode, settingsKey} when it draws, and bind(element, command, params) binds the command of a button.
 * draw(visible) shows the bar and writes its texts, or hides it when visible is false.
 */
export function createWorkStatusBar(root, { values, bind }) {
  const doc = root.ownerDocument;
  statusBarElement(root);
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
  statusBarElement(root);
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

/** Creates the toolbar of the card tools in the document doc, the row of the acts of a card header. */
export function cardToolbarElement(doc) {
  // The row is cardToolRow of the spec: the tools inside its framed padding at the end of the head.
  return cardToolRowElement(doc);
}

/** Creates one card tool button in the document doc, with its action, its title, its exposed element name expose and its icon markup markup. */
export function cardToolElement(doc, action, title, expose, markup) {
  const button = doc.createElement("button");
  button.type = "button";
  button.className = "chrome__act";
  button.dataset.do = action;
  button.dataset.expose = expose;
  button.dataset.title = title;
  button.title = title;
  button.setAttribute("aria-label", title);
  button.innerHTML = markup;
  return button;
}

/** Sets the icon markup markup of a card tool button. */
export function setCardToolIcon(button, markup) {
  button.innerHTML = markup;
}


