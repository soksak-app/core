// The components of the project home (docs/spec/projects.md#project-home). Each object of the home is drawn here once, and home.js
// composes these components. A component carries its element name and runs its declared command through the shared binder (commands.js).
import { mark } from "./commands.js";
import { cardButtonElement } from "./components-card.js";
import { controlsSearchKeyElement, controlsSearchKeyTextElement } from "./components-form.js";
import { drawBrandLogo } from "./components-shell.js";
import { designIcon, homeIcon } from "./icons.js";
import { badge, shortcutText } from "./settings-components.js";

/** Creates an element with a class and a text. */
function element(tag, className = "", text = null) {
  const el = document.createElement(tag);
  if (className) el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/** Runs command with params when the binder receives them; a command without params takes none. */
function bindCommand(el, command, params) {
  if (command === null) return;
  if (params === null) mark(el, command);
  else mark(el, command, params);
}

// generated:begin homeSearchBox by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the box of the project home search: the search icon, the field and the key hint in one frame of the launcher, a group labelled by label in the document doc and returns it. */
export function homeSearchBoxElement(doc, { name, label = "" } = {}) {
  return homeSearchBoxApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of homeSearchBox on root, an element that the caller holds, and returns root. */
export function homeSearchBoxApply(root, { name, label = "" } = {}) {
  root.className = "home__search";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end homeSearchBox

// generated:begin homeSearchIcon by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the search icon at the start of the project home search in the document doc: icon is the markup of the declared icon search at the stroke home. */
export function homeSearchIconElement(doc, { icon }) {
  const el = doc.createElement("span");
  el.className = "home__search-icon";
  el.setAttribute("aria-hidden", "true");
  el.innerHTML = icon;
  return el;
}
// generated:end homeSearchIcon

// generated:begin homeSearchField by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the text of the project home search, bare in its box between the icon and the key hint in the document doc, showing now, exposed as the element name. */
export function homeSearchFieldElement(doc, { name, now = "", placeholder = null, label = null } = {}) {
  const el = doc.createElement("input");
  el.className = "home__search-input";
  el.type = "text";
  el.dataset.expose = name;
  el.spellcheck = false;
  el.autocomplete = "off";
  if (label !== null) el.setAttribute("aria-label", label);
  if (placeholder !== null) el.placeholder = placeholder;
  el.value = now;
  return el;
}
// generated:end homeSearchField

/** The project home screen: the panel of the launcher with its parts in the order of the design. */
export function homeScreen({ brand, search, actions, list, hint }) {
  const main = element("main", "home");
  const panel = element("div", "home__panel");
  panel.append(brand, search, actions, list, hint);
  main.append(panel);
  return main;
}

/** The brand line: the soksak logo of the title bar, its icon tile and its wordmark, and the question of the launcher. */
export function homeBrand() {
  const brand = element("div", "home__brand");
  const logo = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  logo.setAttribute("class", "home__logo");
  logo.setAttribute("aria-hidden", "true");
  drawBrandLogo(logo);
  brand.append(logo, element("span", "home__question", "어디서 시작할까?"));
  return brand;
}

/**
 * The search field of the launcher: a live text field that filters the rows by its command. The parts are the components homeSearchBox,
 * homeSearchIcon and homeSearchField of docs/spec/components/home.json and the key hint controlsSearchKey with its text of
 * docs/spec/components/controls.json; homeSearch only composes them (F1987-7.88).
 */
export function homeSearch() {
  const box = homeSearchBoxElement(document, { label: "프로젝트 찾기" });
  box.dataset.expose = "core.home.search-box";
  const input = homeSearchFieldElement(document, { name: "core.home.search", placeholder: "프로젝트 찾기 또는 폴더 경로 붙여넣기", label: "프로젝트 찾기" });
  input.dataset.command = "core.home.search";
  input.dataset.value = "query";
  input.dataset.live = "";
  box.append(homeSearchIconElement(document, { icon: homeIcon("search") }), input);
  // The hint is the key of core.home.search.focus in the key text of the platform, and no hint while that key is empty
  // (docs/spec/projects.md#project-home).
  const key = shortcutText("core.home.search.focus");
  if (key !== null) {
    const hint = controlsSearchKeyElement(document);
    hint.append(controlsSearchKeyTextElement(document, { text: key }));
    box.append(hint);
  }
  return box;
}

// generated:begin homeFoot by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the key hints of the home footer, each a key cap and its label, which start a new line when they do not fit in the document doc and returns it. */
export function homeFootElement(doc) {
  return homeFootApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeFoot on root, an element that the caller holds, and returns root. */
export function homeFootApply(root) {
  root.className = "home__hint";
  return root;
}
// generated:end homeFoot

// generated:begin homeFootKey by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the span of a key hint of the home footer, its key cap and then its label in the document doc and returns it. */
export function homeFootKeyElement(doc) {
  return homeFootKeyApply(doc.createElement("span"));
}

/** Sets the class and the attributes of homeFootKey on root, an element that the caller holds, and returns root. */
export function homeFootKeyApply(root) {
  root.className = "home__hint-pair";
  return root;
}
// generated:end homeFootKey

// generated:begin homeFootCap by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the key cap of a key hint of the home footer, in the mono font in a box of the edge line in the document doc, showing text. */
export function homeFootCapElement(doc, { text } = {}) {
  const el = doc.createElement("kbd");
  el.className = "home__hint-key";
  el.textContent = text;
  return el;
}
// generated:end homeFootCap

// generated:begin homeFootLabel by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the label of a key hint of the home footer, on one line in the document doc, showing text. */
export function homeFootLabelElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "home__hint-label";
  el.textContent = text;
  return el;
}
// generated:end homeFootLabel

/** A region of the launcher that holds drawn children: the actions, the form and the list. */
export function homeRegion(className, { role = null, hidden = false } = {}) {
  const region = element("div", className);
  if (role !== null) region.setAttribute("role", role);
  if (hidden) region.hidden = true;
  return region;
}

/** A button of the launcher: the workbench button with an optional tone class, its expose name and its declared command. */
export function homeButton(label, { tone = null, icon = null, expose, command = null, params = null }) {
  const button = cardButtonElement(document, { name: expose, label });
  if (tone !== null) button.classList.add(...tone.split(" "));
  if (icon !== null) button.insertAdjacentHTML("afterbegin", homeIcon(icon));
  bindCommand(button, command, params);
  return button;
}

// generated:begin homeList by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the project list of the home, a list box whose options are the project rows, with the group titles and the lines that stand in for the rows, the list box of the element name and the label in the document doc and returns it. */
export function homeListElement(doc, { name, label } = {}) {
  return homeListApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of homeList on root, an element that the caller holds, and returns root. */
export function homeListApply(root, { name, label } = {}) {
  root.className = "home__list";
  root.dataset.expose = name;
  root.setAttribute("role", "listbox");
  root.setAttribute("aria-label", label);
  return root;
}
// generated:end homeList

// generated:begin homeGroupTitle by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the title of a group of rows in the project list, Pinned or Recent in the document doc, showing text. */
export function homeGroupTitleElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-group__title";
  el.textContent = text;
  return el;
}
// generated:end homeGroupTitle

// generated:begin homeEntry by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the row that stands in for the rows of a typed path or git address that matches no project: a hint, the path or the address and the button that opens or clones it in the document doc and returns it. */
export function homeEntryElement(doc) {
  return homeEntryApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeEntry on root, an element that the caller holds, and returns root. */
export function homeEntryApply(root) {
  root.className = "home-entry";
  return root;
}
// generated:end homeEntry

// generated:begin homeEntryHint by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the hint of the row of a typed path, on one line in the document doc, showing text. */
export function homeEntryHintElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-entry__hint";
  el.textContent = text;
  return el;
}
// generated:end homeEntryHint

// generated:begin homeEntryValue by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the typed path or git address of the row that stands in for the rows, in the mono font, which wraps anywhere so the whole value stays readable in the document doc, showing text. */
export function homeEntryValueElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-entry__value";
  el.textContent = text;
  return el;
}
// generated:end homeEntryValue

// generated:begin homeNoResults by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the line that stands in for the rows of a query that matches no project, which wraps in the document doc, showing text, exposed when name is a string. */
export function homeNoResultsElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-no-results";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end homeNoResults

// generated:begin homeCloneProgress by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the last output line of git while a clone of the home runs, in the mono font on one line that its row cuts with an ellipsis in the document doc, showing text, exposed when name is a string. */
export function homeCloneProgressElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-clone-progress";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end homeCloneProgress

/** One row of the list: a project in its group, with the selection and the open state as data attributes. */
export function homeRow({ projectId, group, selected, open, pinned, confirming }) {
  const row = element("div", "home-row");
  row.id = `ln-${projectId}`;
  row.dataset.projectId = projectId;
  row.dataset.selected = String(selected);
  row.setAttribute("aria-selected", String(selected));
  row.dataset.open = String(open);
  row.dataset.pinned = String(pinned);
  row.setAttribute("role", "option");
  row.dataset.group = group;
  if (confirming) row.dataset.confirm = "";
  return row;
}

/** The text of the removal confirmation of a row: the title and the note that the folder stays. */
export function homeRowConfirmText(title) {
  const text = element("p", "home-row__confirm");
  text.append(element("strong", "", title), document.createTextNode(" — 목록에서 뺄까? 폴더는 그대로 둔다."));
  return text;
}

/** The answer buttons of the removal confirmation of a row: cancel (no) and remove (yes). */
export function homeRowConfirmButtons(projectId) {
  const buttons = element("div", "home-row__buttons");
  const cancel = homeButton("취소", { expose: "core.home.confirm", command: "core.home.confirm", params: { project: projectId, answer: "no" } });
  const yes = homeButton("빼기", { tone: "danger", expose: "core.home.confirm", command: "core.home.confirm", params: { project: projectId, answer: "yes" } });
  buttons.append(cancel, yes);
  return buttons;
}

/** The main part of a row: the name, the path and the missing-folder note. */
export function homeRowMain(children) {
  const main = element("div", "home-row__main");
  main.append(...children);
  return main;
}

/** The name button of a row: opens the project by its command. The open badge shows when the project is open. */
export function homeRowName({ title, projectId, open }) {
  const name = homeButton(title, { expose: "core.home.open", command: "core.home.open", params: { project: projectId } });
  name.className = "home-row__name";
  if (open) name.append(homeRowBadge());
  return name;
}

/** The badge that shows the project is open: the shared Badge component in the acc tone (design: UI.badge("Open", "acc")). */
export function homeRowBadge() {
  // The badge names no element: the open state is the status core.projects, and the badge is no badge of the settings tab.
  return badge({ text: "열림", tone: "acc", expose: null });
}

// generated:begin homeRowPath by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the path of a project row in the mono font on one line that its row cuts with an ellipsis, whose whole text is its tooltip in the document doc, showing text, exposed as the element name. */
export function homeRowPathElement(doc, { name, text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-row__path";
  el.dataset.expose = name;
  el.title = text;
  el.textContent = text;
  return el;
}
// generated:end homeRowPath

// generated:begin homeRowMissing by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the note under the path of a project row whose folder cannot be read or whose stored layout fails, which wraps in the document doc, showing text, exposed when name is a string. */
export function homeRowMissingElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-row__missing";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end homeRowMissing

// generated:begin homeRowMeta by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the meta of a project row, a column of its lines that stand at its end and neither grow nor shrink in the document doc and returns it. */
export function homeRowMetaElement(doc) {
  return homeRowMetaApply(doc.createElement("div"));
}

/** Sets the class and the attributes of homeRowMeta on root, an element that the caller holds, and returns root. */
export function homeRowMetaApply(root) {
  root.className = "home-row__meta";
  return root;
}
// generated:end homeRowMeta

// generated:begin homeRowMetaLine by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates a line of the meta of a project row, the space count or the day of the last opening, on one line in the document doc, showing text. */
export function homeRowMetaLineElement(doc, { text } = {}) {
  const el = doc.createElement("div");
  el.className = "home-row__meta-line";
  el.textContent = text;
  return el;
}
// generated:end homeRowMetaLine
// generated:begin homeRowActions by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the pin and remove buttons of a project row, kept in their place and shown while the row is selected, pinned or under the pointer in the document doc and returns it. */
export function homeRowActionsElement(doc, { selected = false, pinned = false } = {}) {
  return homeRowActionsApply(doc.createElement("div"), { selected, pinned });
}

/** Sets the class and the attributes of homeRowActions on root, an element that the caller holds, and returns root. */
export function homeRowActionsApply(root, { selected = false, pinned = false } = {}) {
  root.className = "home-row__actions";
  root.dataset.selected = String(selected);
  root.dataset.pinned = String(pinned);
  return root;
}
// generated:end homeRowActions
// generated:begin homeRowPin by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the pin button of a project row, pressed while the project is pinned in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function homeRowPinElement(doc, { name, label, icon, item = "", pressed = false } = {}) {
  const el = doc.createElement("button");
  el.className = "home-row__pin";
  el.type = "button";
  el.setAttribute("aria-pressed", String(pressed));
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "home");
  return el;
}
// generated:end homeRowPin
// generated:begin homeRowRemove by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the remove button of a project row, which asks before the project leaves the list in the document doc, drawing the declared icon icon with label as its name and tooltip, exposed as the element name. */
export function homeRowRemoveElement(doc, { name, label, icon, item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "home-row__remove";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.title = label;
  el.setAttribute("aria-label", label);
  el.innerHTML = designIcon(icon, "home");
  return el;
}
// generated:end homeRowRemove
// generated:begin setupStatus by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the agent setup group (Integration status): the list of setup part rows and its summary/actions line in the document doc and returns it. */
export function setupStatusElement(doc) {
  return setupStatusApply(doc.createElement("div"));
}

/** Sets the class and the attributes of setupStatus on root, an element that the caller holds, and returns root. */
export function setupStatusApply(root) {
  root.className = "set-setups";
  return root;
}
// generated:end setupStatus
// generated:begin setupSummary by scripts/generate-components.mjs from docs/spec/components/home.json; edit the spec, not this block
/** Creates the div of the summary line of the agent setup: count badge (All installed / n of m differ), Check again, Install all in the document doc and returns it. */
export function setupSummaryElement(doc) {
  return setupSummaryApply(doc.createElement("div"));
}

/** Sets the class and the attributes of setupSummary on root, an element that the caller holds, and returns root. */
export function setupSummaryApply(root) {
  root.className = "set-actions";
  return root;
}
// generated:end setupSummary

