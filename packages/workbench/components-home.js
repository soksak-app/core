// The components of the project home (docs/spec/projects.md#project-home). Each object of the home is drawn here once, and home.js
// composes these components. A component carries its element name and runs its declared command through the shared binder (commands.js).
import { mark } from "./commands.js";
import { designIcon } from "./icons.js";

/** Creates an element with a class and a text. */
function element(tag, className = "", text = null) {
  const el = document.createElement(tag);
  if (className) el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/** The tint of a project mark: a hue from the project id, as the design's launcher draws it. */
function markHue(id) {
  let hue = 0;
  for (const ch of id) hue = (hue * 31 + ch.charCodeAt(0)) % 360;
  return hue;
}

/** Runs command with params when the binder receives them; a command without params takes none. */
function bindCommand(el, command, params) {
  if (command === null) return;
  if (params === null) mark(el, command);
  else mark(el, command, params);
}

/** The project home screen: the panel of the launcher with its parts in the order of the design. */
export function homeScreen({ brand, search, actions, form, list, hint }) {
  const main = element("main", "home");
  const panel = element("div", "home__panel");
  panel.append(brand, search, actions, form, list, hint);
  main.append(panel);
  return main;
}

/** The brand line: the logo mark, the name and the question of the launcher. */
export function homeBrand() {
  const brand = element("div", "home__brand");
  const logo = element("span", "home__logo");
  logo.setAttribute("aria-hidden", "true");
  logo.innerHTML = designIcon("logo");
  brand.append(logo, element("span", "home__name", "SOKSAK"), element("span", "home__question", "어디서 시작할까?"));
  return brand;
}

/** The search field of the launcher: a live text field that filters the rows by its command. */
export function homeSearch() {
  const label = element("label", "home__search");
  label.append(element("span", "sr-only", "프로젝트 찾기"));
  const glass = element("span", "home__search-icon");
  glass.setAttribute("aria-hidden", "true");
  glass.innerHTML = designIcon("search");
  label.append(glass);
  const input = element("input", "text-field");
  input.type = "text";
  input.setAttribute("aria-label", "프로젝트 찾기");
  input.spellcheck = false;
  input.dataset.expose = "core.home.search";
  input.dataset.command = "core.home.search";
  input.dataset.value = "query";
  input.dataset.live = "";
  input.placeholder = "프로젝트 찾기 또는 폴더 경로 붙여넣기";
  input.autocomplete = "off";
  label.append(input, element("span", "home__search-key", "⌘O"));
  return label;
}

/** The line of the keys that the launcher answers. */
export function homeHint() {
  const hint = element("p", "home__hint");
  for (const [key, text] of [["↑↓", "이동"], ["Enter", "열기"], ["⌘⌫", "목록에서 빼기"], ["⌘,", "설정 · 플러그인"]]) {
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
  if (icon !== null) button.insertAdjacentHTML("afterbegin", designIcon(icon));
  button.dataset.expose = expose;
  bindCommand(button, command, params);
  return button;
}

/** A group title of the list: 고정 (pinned) or 최근 (recent). */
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

/** The letter mark of a row: the first character of the title, hidden from assistive technology. */
export function homeRowMark(letter, projectId) {
  const letterMark = element("span", "home-row__mark", letter);
  letterMark.setAttribute("aria-hidden", "true");
  letterMark.style.setProperty("--mark-hue", String(markHue(projectId)));
  return letterMark;
}

/** The main part of a row: the name, the path and the missing-folder note. */
export function homeRowMain(children) {
  const main = element("div", "home-row__main");
  main.append(...children);
  return main;
}

/** The name button of a row: opens the project by its command. The 열림 badge shows when the project is open. */
export function homeRowName({ title, projectId, open }) {
  const name = homeButton(title, { expose: "core.home.open", command: "core.home.open", params: { project: projectId } });
  name.className = "home-row__name";
  if (open) name.append(homeRowBadge());
  return name;
}

/** The badge that shows the project is open. */
export function homeRowBadge() {
  return element("span", "home-row__badge", "열림");
}

/** The path line of a row, with the full path as its title. */
export function homeRowPath(root) {
  const path = element("p", "home-row__path", root);
  path.title = root;
  return path;
}

/** The note of a row whose folder cannot be opened. */
export function homeRowMissing() {
  return element("p", "home-row__missing", "폴더를 열 수 없음");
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
  button.innerHTML = designIcon(iconName);
  button.title = title;
  button.setAttribute("aria-label", label);
  bindCommand(button, command, params);
  return button;
}

/** The title of a form. */
export function homeFormTitle(text) {
  return element("h2", "", text);
}

/** The fields of a form: a form element that holds the labelled fields and the actions. */
export function homeFormFields() {
  return element("form", "home-form__fields");
}

/** A labelled text field of a form, which sets its field name by its command. Returns the label and the input. */
export function homeFormField({ name, title, placeholder, expose }) {
  const label = element("label", "", title);
  const input = element("input", "text-field");
  input.name = name;
  input.dataset.expose = expose;
  input.placeholder = placeholder;
  input.required = true;
  input.autocomplete = "off";
  mark(input, "core.home.form.set", { field: name });
  input.dataset.live = "";
  label.append(input);
  return { label, input };
}

/** The target line of the import form: the folder that the clone creates. */
export function homeFormTarget() {
  return element("div", "home-form__target");
}

/** The output area of the import form: the lines of the clone. */
export function homeFormOutput() {
  return element("pre", "home-form__output");
}

/** The actions of a form: the cancel and the submit buttons, as a row. */
export function homeFormActions(buttons) {
  const actions = element("div", "home-form__actions");
  actions.append(...buttons);
  return actions;
}
