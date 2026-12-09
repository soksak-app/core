// The bar components of the web workbench (F1290-11): the status bar and its items. The drawing module statusbar.js composes them and
// creates no element itself, so the items of a bar keep one structure in every screen that shows them.

// generated:begin statusBar by scripts/generate-components.mjs from docs/spec/components/status.json; edit the spec, not this block
/** Sets the class of root to the status bar of a window and returns root. */
export function statusBarElement(root) {
  root.className = "statusbar";
  return root;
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

/** Creates the separator item of a status bar in the document doc that shows the text text. */
export function statusSeparatorElement(doc, text) {
  const el = doc.createElement("span");
  el.className = "statusbar__sep";
  el.textContent = text;
  return el;
}

/** Creates the key hint at the right edge of the work screen status bar in the document doc, which shows the text text. */
export function statusKeyElement(doc, text) {
  const el = doc.createElement("span");
  el.className = "statusbar__key";
  el.textContent = text;
  return el;
}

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
  const toolbar = doc.createElement("span");
  toolbar.className = "chrome__acts";
  return toolbar;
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

/** Creates the frame that holds the pair of group split buttons of a tool row in the document doc. */
export function cardFramePairElement(doc) {
  const frame = doc.createElement("span");
  frame.className = "chrome__pair";
  return frame;
}

