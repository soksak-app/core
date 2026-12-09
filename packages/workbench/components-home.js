// The components of the project home (docs/spec/projects.md#project-home). Each object of the home is drawn here once, and home.js
// composes these components. A component carries its element name and runs its declared command through the shared binder (commands.js).
import { mark } from "./commands.js";
import { controlsSearchKeyElement, controlsSearchKeyTextElement } from "./components-form.js";
import { drawBrandLogo } from "./components-shell.js";
import { homeIcon } from "./icons.js";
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
/** Sets the class of root to the box of the project home search: the search icon, the field and the key hint in one frame of the launcher, a group labelled by label and returns root. */
export function homeSearchBoxElement(root, { label = "" } = {}) {
  root.className = "home__search";
  root.setAttribute("role", "group");
  root.setAttribute("aria-label", label);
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
  const box = homeSearchBoxElement(document.createElement("div"), { label: "프로젝트 찾기" });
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
    const hint = controlsSearchKeyElement(document.createElement("span"));
    hint.append(controlsSearchKeyTextElement(document, { text: key }));
    box.append(hint);
  }
  return box;
}

/**
 * The line of the keys that the launcher answers. The keys of core.home.confirm and core.settings.open are in the key text of the platform,
 * and a pair whose key is empty is left out (docs/spec/projects.md#project-home).
 */
export function homeHint() {
  const hint = element("p", "home__hint");
  const pairs = [["↑↓", "이동"], ["Enter", "열기"], [shortcutText("core.home.confirm"), "목록에서 빼기"], [shortcutText("core.settings.open"), "설정 · 플러그인"]];
  for (const [key, text] of pairs) {
    if (key === null) continue;
    const item = element("span");
    item.append(element("kbd", "", key), document.createTextNode(text));
    hint.append(item);
  }
  return hint;
}

/** A region of the launcher that holds drawn children: the actions, the form and the list. */
export function homeRegion(className, { role = null, hidden = false } = {}) {
  const region = element("div", className);
  if (role !== null) region.setAttribute("role", role);
  if (hidden) region.hidden = true;
  return region;
}

/** A button of the launcher: a ui-button with an optional tone class, its expose name and its declared command. */
export function homeButton(label, { tone = null, icon = null, expose, command = null, params = null }) {
  const button = element("button", tone === null ? "ui-button" : `ui-button ${tone}`, label);
  button.type = "button";
  if (icon !== null) button.insertAdjacentHTML("afterbegin", homeIcon(icon));
  button.dataset.expose = expose;
  bindCommand(button, command, params);
  return button;
}

/** A group title of the list: the pinned group or the recent group. */
export function homeGroupTitle(text) {
  return element("p", "home-group__title", text);
}

/** The path row of a search that is a folder path: the path and the open button that opens it as a project. */
export function homePath(query, open) {
  const path = element("div", "home-path");
  path.append(element("span", "home-path__text", "이 경로를 프로젝트로 연다: "), element("code", "home-path__value", query), open);
  return path;
}

/** The note of a search that matches no project. */
export function homeNoResults(query) {
  const note = element("p", "home-no-results", `“${query}”와 맞는 프로젝트가 없다.`);
  note.dataset.expose = "core.home.no-results";
  return note;
}

/** The progress line of a clone: the last output line of git in mono while the clone runs (docs/spec/projects.md#project-folder). */
export function homeCloneProgress(line) {
  const progress = element("p", "home-clone-progress", line);
  progress.dataset.expose = "core.home.clone-progress";
  return progress;
}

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

/** The actions of a row: the pin and the removal, which show on hover or selection. */
export function homeRowActions(buttons) {
  const actions = element("div", "home-row__actions");
  actions.append(...buttons);
  return actions;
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

/** The path line of a row, with the full path as its title. */
export function homeRowPath(root) {
  const path = element("p", "home-row__path", root);
  path.title = root;
  return path;
}

/** The note of a row whose folder cannot be opened. */
export function homeRowMissing(text = "폴더를 열 수 없음") {
  return element("p", "home-row__missing", text);
}

/** The meta line of a row: the space count and the day of the last opening. */
export function homeRowMeta(spaces, day) {
  const meta = element("p", "home-row__meta", `스페이스 ${spaces}`);
  meta.append(document.createElement("br"), document.createTextNode(day));
  return meta;
}

/** A row action button with an icon: the pin and the removal of a row. */
export function homeRowAction({ className, iconName, pressed = null, title, label, expose, command = null, params = null }) {
  const button = element("button", className);
  button.type = "button";
  button.dataset.expose = expose;
  if (pressed !== null) button.setAttribute("aria-pressed", String(pressed));
  button.innerHTML = homeIcon(iconName);
  button.title = title;
  button.setAttribute("aria-label", label);
  bindCommand(button, command, params);
  return button;
}

/** The empty state of a git address typed into the search field: the address in mono and the button that clones it. */
export function homeGitRow(address, button) {
  const row = element("div", "home-git");
  row.append(element("code", "home-git__address", address), button);
  return row;
}
