// The components of the debug view (F1290-15): each one builds one object of the view. debug-ui.js composes them and sets the
// state of each one, so the view draws no element of its own.
import { mark } from "./commands.js";
import { icon } from "./icons.js";
import { cardButtonElement } from "./components-card.js";

/** A button of the view that runs the command of its control with the parameters; fill makes it as wide as its cell. */
export function debugButton(key, name, label, command, params, { fill = false } = {}) {
  const el = cardButtonElement(document, { name, label, fill });
  el.dataset.key = key;
  mark(el, command, params);
  return el;
}

/** The row of a file in the list. */
export function debugRow() {
  const el = debugFileRowElement(document.createElement("div"));
  el.dataset.expose = "core.debug.file";
  return el;
}


/** The layer of the view over the window, which holds the card; name is the name of the view. The dialog document of the native modal
 * dims the window, so the layer draws no dim on the page (docs/spec/native-modals.md). */
export function debugScrim(name) {
  return debugScrimElement(document.createElement("div"), { name: "core.debug.scrim", label: name });
}

/** The card of the view with its markup; name is its visible title and the name of its window. The native modal shows it as a dialog by
 * its id. */
export function debugCard(name) {
  const el = debugCardElement(document.createElement("div"), { name: "core.debug.card", label: name });
  el.id = "debug";
  el.dataset.nativeModal = "dialog";
  el.innerHTML =
    '<header class="set-card__head">' +
      `<button class="act" type="button" data-key="close" data-expose="core.debug.close" data-command="core.debug.close" title="닫는다">${icon("close")}</button>` +
    '</header>' +
    '<div data-part="pane">' +
      '<div class="dbg-card__actions"></div>' +
      '<div data-part="progress" hidden></div>' +
      '<div class="dbg-card__list"></div>' +
      '<div class="dbg-card__view" hidden>' +
        '<div class="dbg-card__bar"></div>' +
      '</div>' +
      '<div class="dbg-card__state" hidden>' +
        '<div class="dbg-card__bar"></div>' +
        '<div class="dbg-card__choice"></div>' +
        '<div class="dbg-card__rows" data-rows="core.debug.state.differences"></div>' +
        '<div class="dbg-card__rows" data-rows="core.debug.state.tree"></div>' +
      '</div>' +
      '<div class="dbg-card__timeline" hidden>' +
        '<div class="dbg-card__bar"></div>' +
        '<div class="dbg-card__filters"></div>' +
        '<div class="dbg-card__save"></div>' +
        '<div class="dbg-card__rows" data-rows="core.debug.timeline.rows"></div>' +
      '</div>' +
    '</div>';
  debugHeadElement(el.querySelector(".set-card__head")).prepend(debugTitleElement(document, { text: name }));
  const pane = el.querySelector('[data-part="pane"]');
  pane.removeAttribute("data-part");
  debugPaneElement(pane);
  debugActionsElement(el.querySelector(".dbg-card__actions"));
  // The progress of a save of the logs folder is the generated debugProgress; its bar and its text are drawn while a save runs.
  const progress = el.querySelector('[data-part="progress"]');
  progress.removeAttribute("data-part");
  const bar = debugProgressBarElement(document, null);
  bar.dataset.expose = "core.debug.progress";
  debugProgressElement(progress).append(bar, debugProgressTextElement(document, { text: "" }));
  debugSaveRowElement(el.querySelector(".dbg-card__save"));
  // Each group of lines is named and labelled as on mygo and gpuikit.
  for (const [name, label] of [["core.debug.state.differences", "차이"], ["core.debug.state.tree", "상태"], ["core.debug.timeline.rows", "타임라인"]]) {
    const rows = el.querySelector(`[data-rows="${name}"]`);
    rows.removeAttribute("data-rows");
    debugRowsElement(rows, { name, label });
  }
  el.querySelector(".dbg-card__pane").prepend(debugCaptionElement(document, { text: "애플리케이션의 모든 진단 파일이다. 결함을 알릴 때 모두 저장한 파일을 함께 보낸다." }));
  // The bar of a shown file and of a state file starts with the path of the file.
  for (const bar of el.querySelectorAll(".dbg-card__view .dbg-card__bar, .dbg-card__state .dbg-card__bar")) {
    bar.append(debugPathElement(document, { text: "" }));
  }
  const cut = debugNoteElement(document, { text: "앞부분 생략" });
  cut.hidden = true;
  el.querySelector(".dbg-card__view .dbg-card__bar").append(cut);
  // The text of a shown file follows the bar, before the image.
  el.querySelector(".dbg-card__view .dbg-card__bar").after(debugFileTextElement(document, { name: "core.debug.text", text: "" }));
  // The image of a shown file closes the view; the view names it by the path of the file when it shows it.
  const image = debugImageElement(document, { name: "core.debug.image", label: "" });
  image.hidden = true;
  el.querySelector(".dbg-card__view").append(image);
  const omitted = debugNoteElement(document, { name: "core.debug.timeline.omitted", text: "" });
  omitted.hidden = true;
  el.querySelector(".dbg-card__timeline .dbg-card__bar").append(omitted);
  el.querySelector(".dbg-card__save").append(debugNoteElement(document, { name: "core.debug.timeline.warning", text: "" }));
  debugFilterRowElement(el.querySelector(".dbg-card__filters"));
  for (const bar of el.querySelectorAll(".dbg-card__bar")) debugBarElement(bar);
  debugChoiceRowElement(el.querySelector(".dbg-card__choice"));
  return el;
}

// generated:begin debugCaption by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates the caption that describes the list of the diagnostic files in the document doc, showing text. */
export function debugCaptionElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "dbg-card__caption";
  el.textContent = text;
  return el;
}
// generated:end debugCaption

// generated:begin debugNote by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates a short muted note of the view: the facts of a file, the cut mark, the omitted rows or the warning of a selection in the document doc, showing text, exposed when name is a string. */
export function debugNoteElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("span");
  el.className = "dbg-note";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end debugNote

// generated:begin debugPath by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates the one-line name of a file in a file row or in the bar of a shown file or state file, cut with an ellipsis where its row ends in the document doc, showing text. */
export function debugPathElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "dbg-path";
  el.textContent = text;
  return el;
}
// generated:end debugPath

// generated:begin debugBar by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the head of a shown file, a state file or the timeline, which stays at the top of the scrolling pane and returns root. */
export function debugBarElement(root) {
  root.className = "dbg-card__bar";
  return root;
}
// generated:end debugBar

// generated:begin debugChoiceRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the row of the choice of the compared state file, as wide as the view, u-6 above the differences and returns root. */
export function debugChoiceRowElement(root) {
  root.className = "dbg-card__choice";
  return root;
}
// generated:end debugChoiceRow

// generated:begin debugImage by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates an image file that the view shows, at most as wide as the view, with the edge line and the corner r-2 in the document doc. */
export function debugImageElement(doc, { name, label } = {}) {
  const el = doc.createElement("img");
  el.className = "dbg-card__image";
  el.dataset.expose = name;
  el.alt = label ?? ""; // default: an image without a label is decorative, so its alt text is empty.
  return el;
}
// generated:end debugImage
// generated:begin debugFileText by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates the text of a shown file, its lines as the file holds them, each wrapped anywhere, selectable, showing its end while tail is set in the document doc, showing text, exposed as the element name. */
export function debugFileTextElement(doc, { name, text, tail = false } = {}) {
  const el = doc.createElement("pre");
  el.className = "dbg-card__text";
  // silent: a DOM without scrollIntoView only skips the scroll to the tail.
  if (tail) queueMicrotask(() => el.scrollIntoView?.({ block: "end" }));
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end debugFileText
// generated:begin debugLine by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates one line of the timeline, of the tree of a state file or of a difference, wrapped anywhere and selectable: muted while it is only context, bold while its row is selected in the document doc, showing text, exposed as the element name. */
export function debugLineElement(doc, { name, text, context = false, selected = false } = {}) {
  const el = doc.createElement("div");
  el.className = "dbg-card__line";
  el.classList.toggle("dbg-card__line--context", context);
  el.classList.toggle("dbg-card__line--selected", selected);
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end debugLine
// generated:begin debugProgressBar by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates the bar of the progress of a save of the logs folder: the written share filled in the rail color on the line2 track in the document doc, filled by the share fraction of 0 to 1, or empty while fraction is null. */
export function debugProgressBarElement(doc, fraction) {
  const el = doc.createElement("div");
  el.className = "dbg-card__progress-bar";
  el.setAttribute("role", "progressbar");
  el.setAttribute("aria-valuemin", "0");
  el.setAttribute("aria-valuemax", "1");
  const share = fraction === null ? 0 : Math.min(Math.max(fraction, 0), 1);
  if (fraction !== null) el.setAttribute("aria-valuenow", String(share));
  const fill = doc.createElement("span");
  fill.className = "dbg-card__progress-bar-fill";
  fill.style.width = `${share * 100}%`;
  el.append(fill);
  return el;
}
// generated:end debugProgressBar
// generated:begin debugProgress by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the row of the progress of a save of the logs folder, its bar and its text, u-4 above the list and returns root. */
export function debugProgressElement(root) {
  root.className = "dbg-card__progress";
  return root;
}
// generated:end debugProgress
// generated:begin debugProgressText by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates the written and the total megabytes of a save of the logs folder, muted and small after its bar in the document doc, showing text. */
export function debugProgressTextElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "dbg-card__progress-text";
  el.textContent = text;
  return el;
}
// generated:end debugProgressText
// generated:begin debugPane by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the pane of the debug card under its head: the parts of the shown view in one column that takes the room of the card and scrolls them and returns root. */
export function debugPaneElement(root) {
  root.className = "dbg-card__pane";
  return root;
}
// generated:end debugPane

// generated:begin debugTimelineRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates the div of a row of the timeline: the select mark button, the context button and the row text, aligned at their top so a long row text wraps beside the buttons in the document doc, sets its class and returns it. */
export function debugTimelineRowElement(doc) {
  const root = doc.createElement("div");
  root.className = "dbg-card__pick";
  return root;
}
// generated:end debugTimelineRow

// generated:begin debugFilterRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the wrapping row of the controls of the timeline filter, whose items share its lines and returns root. */
export function debugFilterRowElement(root) {
  root.className = "dbg-card__filters";
  return root;
}
// generated:end debugFilterRow

// generated:begin debugTitle by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates the title in the head of the debug card, cut with an ellipsis before the close button in the document doc, showing text. */
export function debugTitleElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "dbg-title";
  el.textContent = text;
  return el;
}
// generated:end debugTitle
// generated:begin debugActions by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the row of the actions of the list of the diagnostic files, which starts a new line when its buttons do not fit and returns root. */
export function debugActionsElement(root) {
  root.className = "dbg-card__actions";
  return root;
}
// generated:end debugActions
// generated:begin debugSaveRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the row of the save button of the selected timeline rows and its warning and returns root. */
export function debugSaveRowElement(root) {
  root.className = "dbg-card__save";
  return root;
}
// generated:end debugSaveRow
// generated:begin debugRows by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to a group of lines of the view in the mono text: the differences of a state file, its tree or the rows of the timeline, a group labelled by label and returns root. */
export function debugRowsElement(root, { name, label = "" } = {}) {
  root.className = "dbg-card__rows";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end debugRows
// generated:begin debugFileActions by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates the span of the three action columns of a file row, each dbg-act-w wide, that stay in their place on a row without a state file in the document doc, sets its class and returns it. */
export function debugFileActionsElement(doc) {
  const root = doc.createElement("span");
  root.className = "dbg-row__acts";
  return root;
}
// generated:end debugFileActions
// generated:begin debugFileSpace by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Creates the empty column of the state action of a file row without a state file in the document doc. */
export function debugFileSpaceElement(doc) {
  const el = doc.createElement("span");
  el.className = "dbg-row__space";
  return el;
}
// generated:end debugFileSpace
// generated:begin debugFileRow by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to a file of the list of the view: its name, its size and time and its three actions, one cell each, a group labelled by label and returns root. */
export function debugFileRowElement(root, { name, label = "" } = {}) {
  root.className = "dbg-row";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "row");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end debugFileRow
// generated:begin debugScrim by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the layer of the debug view over the window, which dims what lies under it, keeps the modal focus and holds the card set-card-top below its top in its middle, a group labelled by label and returns root. */
export function debugScrimElement(root, { name, label = "" } = {}) {
  root.className = "dbg-scrim";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end debugScrim
// generated:begin debugCard by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the dialog card of the debug view, its head over its scrolling pane, at most set-card-max-h of the window high, a group labelled by label and returns root. */
export function debugCardElement(root, { name, label = "" } = {}) {
  root.className = "dbg-card";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "dialog");
  if (label !== "") root.setAttribute("aria-label", label);
  root.setAttribute("aria-modal", "true");
  return root;
}
// generated:end debugCard
// generated:begin debugHead by scripts/generate-components.mjs from docs/spec/components/debug.json; edit the spec, not this block
/** Sets the class of root to the head row of the debug card: its title and its close control over the edge line and returns root. */
export function debugHeadElement(root) {
  root.className = "set-card__head";
  return root;
}
// generated:end debugHead
