// The component set of the settings tab (docs/spec/settings.md#controls). Each component is built once from the markup and the CSS of the
// settings design (settings-36, its form component section) on the tokens of workbench.json; it carries its element name and runs its declared
// command through the shared binder (commands.js). The pages and the renderer of declared pages draw only these components. The form
// components draw their shapes through components-form.js, the one source of the shapes that the view component kit draws too.
import { isSettingAddress } from "@soksak/plugin-api";
import { CHROME } from "./chrome-metrics.js";
import { bind, mark } from "./commands.js";
import { formBadge, formCaption, formChip, formChoice, formField, formLink, formHelp, formHelpText, formKeyLine, formSection, formSegmented,
  formSelect, formText, formToast, controlsToggleElement, formValue, controlsButtonElement, controlsNumberElement, controlsStepButtonElement, controlsStepRuleElement, controlsStepUnitElement,
  controlsStepUnitTextElement, controlsStepValueElement, controlsSliderUnitElement, controlsSliderValueBoxElement, controlsSliderValueElement,
  controlsSliderElement, controlsSliderRangeElement, controlsAppliedMarkElement,
  controlsSearchBoxElement, controlsSearchFieldElement, controlsSearchIconElement, controlsSearchKeyElement, controlsSearchKeyTextElement, foldSummaryText }
  from "./components-form.js";
import { projectMarkElement, setupStatusElement } from "./components-home.js";
import { designIcon, icon } from "./icons.js";
import { hideTabError, showTabError } from "./settings-errors.js";
import { showError } from "./shown-errors.js";
import shortcutTable from "./shortcuts.json" with { type: "json" };

/** Creates an element with a class and a text. */
function element(tag, className, text = null) {
  const el = document.createElement(tag);
  el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/**
 * letterMark composes the Mark, the mark of a project and the icon of a plugin (docs/spec/projects.md#mark): the generated projectMark of
 * the capital first letter of the name on the hue of the id.
 */
export function letterMark({ name, id }) {
  // default: a name without characters shows an empty mark.
  return projectMarkElement(document, { text: ([...name][0] ?? "").toUpperCase(), id });
}

/**
 * Section: the group of the settings design (.c-grp). An optional title (.c-grp-t) and description (.c-grp-d), the rows in one box
 * (.c-card), a component that draws its own card, such as an Order, placed inside that box as sideGridC of the design does, and the parts that the design draws under
 * it, such as a line of shortcuts or a fix button (docs/spec/settings.md#controls). A declared section carries its id as data-group.
 * fold makes the whole head row the toggle of the box: {folded, command, params, expose, end, summary}; its press runs command with params
 * and folded as the other state, and a folded section hides its box only and shows the summary in its head (docs/spec/settings.md#controls).
 */
export function section({ id = null, label = null, description = null, rows = null, card = null, content = null, before = [], after = [], row = null, fold = null }) {
  // A Section draws its rows or its card in the box of the rows, or its content, a part that is its own box such as the look preview,
  // without that box (docs/spec/settings.md#look).
  if ([rows, card, content].filter((part) => part !== null).length !== 1) throw new Error("a Section takes one of rows, a card or a content");
  // A section whose components draw only parts outside the box, as the set rows, draws no empty box.
  const box = content !== null ? null : card !== null ? [card] : rows.length > 0 ? rows : null;
  // default: a fold without end or summary shows none in its head.
  const { end = [], summary = null } = fold === null ? {} : fold;
  const shapeFold = fold === null ? null : { folded: fold.folded, chevron: designIcon("chevron-right", "icon"), end, summary, id: `set-fold-${++foldCount}`, name: fold.expose };
  // The parts before the box stand between the description and the box, as the tool row of Installed (docs/spec/settings.md#installed).
  // The title of a section is the heading core.settings-tab.section-title (docs/spec/settings.md#controls).
  const { el, head } = formSection(document, { label, titleName: "core.settings-tab.section-title", description, before, box, after: content !== null ? [content, ...after] : after, fold: shapeFold });
  if (id !== null) el.dataset.group = id;
  // A section whose parts all follow one key, such as an Order with the line after its box, is drawn again as a whole for that key.
  if (row !== null) el.dataset.row = row;
  if (head !== null) {
    head.dataset.expose = fold.expose;
    // default: a fold without params runs its command with the fold state only.
    mark(head, fold.command, { ...(fold.params === undefined ? {} : fold.params), folded: !fold.folded });
  }
  return el;
}

/** The count of the folded sections of the page, which names the box that the head of each one controls. */
let foldCount = 0;

/**
 * Toast: the status line of the foot with its text and the button core.settings-tab.undo that runs core.settings-tab.undo (docs/spec/settings.md#saving-and-undo).
 */
export function toast({ text }) {
  const undo = button({ label: "되돌리기", variant: "ghost", size: "sm", command: "core.settings-tab.undo", params: {}, expose: "core.settings-tab.undo" });
  const el = formToast(document, { text, actions: [undo] });
  el.dataset.expose = "core.settings-tab.toast";
  return el;
}

/**
 * Caption: one line of muted help text, controlsCaption of the spec in its help and regular forms; place is the class of the place that
 * shows it, which no rule draws (docs/spec/settings.md#search).
 */
export function caption(text, { help = false, regular = false, place = null } = {}) {
  const el = formCaption(document, { text, help, regular });
  if (place !== null) el.classList.add(place);
  return el;
}

/** Choice: one choice of a list in a box of rows, its text and description and the small Button label, primary for the current choice. */
export function choiceRow({ text, current, label = "선택", description = null, command, params = {}, expose }) {
  const { el, button } = formChoice(document, { text, current, label, description });
  button.dataset.expose = expose;
  mark(button, command, params);
  return el;
}

/** Value: a read-only value of a row in one line in the text color, or in the mono font with mono; a long value ends in an ellipsis. */
export function value({ text, mono = false }) {
  return formValue(document, { text, mono });
}

/**
 * The head of a search result, the page head settingsPageHead of the spec: the title that names the query as searched, the count line as its description, and
 * the scope segment or the badge that the caller passes (docs/spec/settings.md#search).
 */
export function searchHead({ query, countLine, scope }) {
  return pageHead({ title: `“${query}” 찾기`, description: countLine, scope });
}

/** The list of the SetupStatus: the rows of the setup parts and the actions below them (docs/spec/settings.md#agents). */
export function setupList(children) {
  const list = setupStatusElement(document);
  list.append(...children);
  return list;
}

/**
 * The card of a search result that names the catalog plugins which are not installed, with the button that opens the browse page on the
 * query (docs/spec/settings.md#search).
 */
export function browseCard({ count, names, query }) {
  // The card is settingsBrowseCard of the spec, which holds its dashed box settingsBrowseBox.
  const box = settingsBrowseBoxElement(document);
  const text = settingsBrowseTextElement(document);
  text.append(caption(`찾아보기에 ${count}개 더 있다`), caption(names));
  box.append(text);
  box.append(button({ label: "찾아보기에서 보기", variant: "secondary", size: "sm", command: "core.settings-tab.browse", params: { query }, expose: "core.settings-tab.browse-find" }));
  const card = settingsBrowseCardElement(document);
  card.append(box);
  return card;
}

/** A row of chips and badges in one line, which the page places as one control (docs/spec/settings.md#controls). */
export function chipRow(nodes) {
  // The line is settingsChips of the spec (F1987-45.47).
  const wrap = settingsChipsElement(document);
  wrap.append(...nodes);
  return wrap;
}

/** Button: a variant (primary, secondary, ghost or danger), a size (md 28 or sm 24), an optional declared icon before the label, and an
 * icon-only form that keeps its label as its name and title. Its press runs command with params.
 */
export function button({ label, variant = "secondary", size = "md", icon = null, iconOnly = false, disabled = false, command, params = {},
  expose = "core.settings-tab.button", key = null, title = null }) {
  // A variant and a size are the choices of controlsButton, which its generated factory refuses outside them (F1987-38.46).
  // The button of the component set: the generated element of controlsButton, whose icon is the markup of the declared icon (F1987-7.114).
  const el = controlsButtonElement(document, { name: expose, label, variant, size, icon: icon === null ? null : designIcon(icon), iconOnly, disabled });
  // The tip of an icon-only button is its label, which the part gives it (docs/spec/host-parity.md); another button shows its title.
  if (title !== null && !iconOnly) el.title = title;
  el.dataset.expose = expose;
  if (key !== null) el.dataset.key = key;
  mark(el, command, params);
  return el;
}

/**
 * Link: the text of a web address whose press opens it in the window with core.url.open {url, target?}, where target is the target of
 * docs/spec/cli.md#opening-an-address; the anchor does not navigate the document.
 */
export function link({ text, url, target = null, expose = "core.settings-tab.link" }) {
  const el = formLink(document, { text, url });
  el.addEventListener("click", (event) => event.preventDefault());
  el.dataset.expose = expose;
  mark(el, "core.url.open", target === null ? { url } : { url, target });
  return el;
}

/** The back link above the title of a plugin page, settingsBackLink of the spec; its press runs command with params. */
export function backLink({ label, command, params = {}, expose = "core.settings-tab.back" }) {
  const el = settingsBackLinkElement(document, { name: expose, label });
  mark(el, command, params);
  return el;
}

/** Toggle: the switch of the design. Its press runs command with the other state as value (`core.settings.change {key, value, scope}`). */
export function toggle({ key, now, label, disabled = false, command = "core.settings.change", params = null, scope = "common", valueName = "value",
  expose = "core.settings-tab.set" }) {
  if (typeof now !== "boolean") throw new Error(`the switch ${key} shows ${String(now)}, which is not a boolean`);
  const el = controlsToggleElement(document, { name: expose, label, now, disabled });
  el.dataset.expose = expose;
  el.dataset.set = key;
  // default: a command without params takes the item key and scope.
  mark(el, command, { ...(params ?? { key, scope }), [valueName]: !now });
  return el;
}

/** Segmented: segments in one box of the field height. A segment runs command with params(value) and has the element expose. */
export function segmented({ key, options, now, icons = {}, disabled = false, command = "core.settings.change", scope = "common",
  params = (value) => ({ key, value, scope }), expose = "core.settings-tab.choice", label = null }) {
  // A choice of the radios is {value, text, icon?}, the icon as the markup of its design icon; a segment of a number value keys its
  // icon by the text of the value, as an object keys it. A now that is no value and an empty list are shown as an error of the
  // workbench, and the group is drawn disabled (docs/spec/host-parity.md).
  const choices = options.map(([value, text]) => ({ value, text, ...(Object.hasOwn(icons, value) ? { icon: designIcon(icons[value]) } : {}) }));
  const { box, segments } = formSegmented(document, { label, options: choices, now, disabled, report: (text) => showError(document, "workbench", text) });
  box.dataset.expose = "core.settings-tab.segmented";
  box.dataset.key = key;
  for (const { value, el } of segments) {
    el.dataset.expose = expose;
    el.dataset.key = key;
    mark(el, command, params(value));
  }
  return box;
}

/** Badge: a tone (ok, warn, err, acc or neutral) and an optional declared icon before the text; `expose` null names no element. */
export function badge({ text, tone = "neutral", icon = null, title = null, expose = "core.settings-tab.badge", key = null }) {
  const el = formBadge(document, { text, tone, icon: icon === null ? null : designIcon(icon), title });
  if (expose !== null) el.dataset.expose = expose;
  if (key !== null) el.dataset.key = key;
  return el;
}

/**
 * Chip: a text, an optional remove button × (`remove`, the command and the params that remove the chip) and the missing form of a
 * section whose plugin is not loaded, which is dashed and struck through with its reason as the title (docs/spec/plugins.md#missing-plugins).
 */
/** The applied mark of a project override in the common scope: the chip `<project>: <value>`, which opens the project scope when it is
 * pressed (docs/spec/settings.md#scope-of-a-control). */
export function appliedChip({ text, key }) {
  // The mark is controlsAppliedMark of the spec (docs/spec/components/controls.json), the warn badge that opens the project scope.
  const el = controlsAppliedMarkElement(document, { name: "core.settings-tab.applied", item: key, label: text });
  mark(el, "core.settings-tab.scope", { scope: "project" });
  return el;
}

export function chip({ text, remove = null, missing = null, key = null, expose = "core.settings-tab.value-chip" }) {
  const { el, x } = formChip(document, { text, missing, remove: remove === null ? null : { label: `${text} 빼기`, icon: designIcon("settings-close") } });
  el.dataset.expose = expose;
  if (key !== null) el.dataset.key = key;
  if (x !== null) {
    x.dataset.expose = "core.settings-tab.row-act";
    if (key !== null) x.dataset.key = key;
    mark(x, remove.command, remove.params);
  }
  return el;
}

/**
 * Select: the value and the chevron in one box, and the list of its options under the box, or over it when no room is below
 * (docs/spec/settings.md#controls). ↑ and ↓ move the highlight, Enter chooses, Escape closes and Tab leaves; only a choice runs a command.
 * An option is [value, label] or [value, label, hint]; its press runs command with the value as valueName.
 */
/** A line of controls that the page places as one control, such as the search and the select Sort of Browse (docs/spec/settings.md#browse). */
// generated:begin settingsBrowseCategory by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the category chips of Browse, each a pill with its label and count in the document doc: a radio per choice {value, text, icon?, count, disabled?} of options, now checked. */
export function settingsBrowseCategoryElement(doc, { name, choice, label, options, now, report }) {
  const box = doc.createElement("span");
  box.className = "set-cats";
  box.setAttribute("role", "radiogroup");
  box.dataset.expose = name;
  if (typeof label === "string") box.setAttribute("aria-label", label);
  // A now that is no value of the choices and an empty list are reported once, and the group is then disabled with no radio checked.
  const known = options.some((choice) => choice.value === now);
  const error = options.length === 0 ? "settingsBrowseCategory: the options are empty"
    : now !== undefined && !known ? `settingsBrowseCategory: now ${now} is no value of the options` : null;
  if (error !== null) report(error);
  const off = error !== null;
  // A choice of its own field disabled is drawn disabled and takes no stop of the keys (F1987-17.01).
  const stop = known && error === null ? now : options.find((choice) => choice.disabled !== true)?.value;
  const segments = options.map(({ value, text, icon, count, disabled }) => {
    const el = doc.createElement("button");
    el.type = "button";
    el.className = "set-cats__b";
    el.setAttribute("role", "radio");
    el.setAttribute("aria-checked", String(error === null && value === now));
    el.tabIndex = value === stop ? 0 : -1;
    el.disabled = off || disabled === true;
    el.dataset.expose = choice;
    if (icon !== undefined) el.insertAdjacentHTML("afterbegin", icon);
    el.append(text);
    const number = doc.createElement("span");
    number.className = "set-cats__n";
    number.textContent = String(count);
    el.append(number);
    box.append(el);
    return { value, el };
  });
  // The arrows move the focus to the previous or the next radio, round at the ends, and Home and End to the first and the last; the
  // moved focus chooses its radio by its press.
  box.addEventListener("keydown", (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const live = segments.filter(({ el }) => !el.disabled);
    const at = live.findIndex(({ el }) => el === event.target);
    const to = { ArrowLeft: at - 1, ArrowUp: at - 1, ArrowRight: at + 1, ArrowDown: at + 1, Home: 0, End: live.length - 1 }[event.key];
    if (at < 0 || to === undefined) return;
    event.preventDefault();
    const next = live[(to + live.length) % live.length].el;
    for (const { el } of segments) el.tabIndex = el === next ? 0 : -1;
    next.focus();
    if (next.getAttribute("aria-checked") !== "true") next.click();
  });
  return { box, segments };
}
// generated:end settingsBrowseCategory

export function select({ key, options, now, label = null, disabled = false, command = "core.settings.change", params = null, scope = "common",
  valueName = "value", expose = "core.settings-tab.choice" }) {
  // A choice of the select is {value, text, hint?}. A now that is no value and an empty list are shown as an error of the workbench, and
  // the box is drawn disabled with no text (docs/spec/host-parity.md).
  const choices = options.map(([value, text, hint]) => ({ value, text, ...(hint === undefined ? {} : { hint }) }));
  // A chosen option sends the event settings-choose with its value to the box, which runs the command with that value.
  const choose = (value, box) => box.dispatchEvent(new (box.ownerDocument.defaultView.CustomEvent)("settings-choose", { detail: value }));
  const option = (item) => {
    item.dataset.expose = expose;
    item.dataset.set = key;
  };
  const { wrap, box, shown } = formSelect(document, { options: choices, now, label, disabled, report: (text) => showError(document, "workbench", text),
    chevron: designIcon("settings-down"), check: designIcon("settings-check"), gap: parseFloat(CHROME["set-pop-gap"]), edge: parseFloat(CHROME["set-pop-edge"]),
    choose, option });
  box.dataset.expose = expose;
  box.dataset.set = key;
  box.dataset.options = JSON.stringify(options.map(([value]) => String(value)));
  // The box is connected to the command of its options, as the mygo shell binds its trigger (docs/spec/exposure.md#user-interface): a
  // chosen option sends the event settings-choose with its value to the box, which runs the command with that value. The press of the
  // box opens the list and runs nothing. The status reports the command with the params that every option shares, as the mygo shell
  // does (docs/spec/settings.md#status).
  // default: a box without its own params runs the command with the key and the scope of its setting.
  const shared = params ?? { key, scope };
  bind(box, command, (e) => ({ ...shared, [valueName]: e.detail }), { event: "settings-choose" });
  box.dataset.selectCommand = command;
  box.dataset.selectParams = JSON.stringify(shared);
  shown.dataset.expose = "core.settings-tab.select-value";
  shown.dataset.key = key;
  return wrap;
}

/** The error line of a field, under the field. Its text goes through the error display path of the tab (settings-errors.js). */
function helpLine(key) {
  const line = formHelp(document);
  line.dataset.expose = "core.settings-tab.text-error";
  line.dataset.key = key;
  return line;
}

/** The error line of a field whose message the page computes: the warn icon before the message, or an empty line (docs/spec/settings.md#controls). */
export function fieldError(key, message) {
  const line = helpLine(key);
  formHelpText(line, designIcon("badge-warn"), message);
  return line;
}

const ADDRESS_ERROR = "http:// 또는 https:// 로 시작";

/**
 * The one-line field of the Text component: the input that Text draws and that a row composes when the page computes the error of the field,
 * as the identifier field of a new account does (docs/spec/settings.md#controls). It carries no command; the caller marks it.
 */
export function textInput({ key, now = "", secret = false, placeholder = null, maxLength = null, mono = false, label = null, disabled = false, expose }) {
  const input = formField(document, { now, secret, placeholder, maxLength, mono, label, disabled });
  input.dataset.set = key;
  input.dataset.expose = expose;
  return input;
}

/**
 * Text: one line that stores its value on Enter and on blur. An `address` is empty or an http or https address; an invalid value shows its
 * error line under the field, keeps the typed text and runs no command (docs/spec/settings.md#dependency-and-validation-rules).
 */
export function text({ key, now = "", kind = "text", placeholder = null, maxLength = null, mono = kind === "address", label = null, disabled = false,
  command = "core.settings.change", params = null, scope = "common", valueName = "value", expose = "core.settings-tab.text", error = null, validate = null }) {
  if (kind !== "text" && kind !== "address" && kind !== "secret") throw new Error(`text kind ${kind} of ${key} is not text, address or secret`);
  // A secret shows no value: its stored state is the status core.settings.secret, and the typed text is only the value of its set command.
  const input = textInput({ key, now: kind === "secret" ? "" : now, secret: kind === "secret", placeholder, maxLength, mono, label, disabled,
    expose: kind === "secret" ? "core.settings-tab.secret" : expose });
  // A secret stores through its set command only (secretField), so its field is marked with no command of its own.
  // default: a command without params takes the item key and scope.
  if (kind !== "secret") mark(input, command, params ?? { key, scope }, valueName);
  const line = helpLine(key);
  const where = `settings ${key}`;
  const show = (message) => {
    input.classList.toggle("set-input--invalid", message !== null);
    input.setAttribute("aria-invalid", String(message !== null));
    formHelpText(line, designIcon("badge-warn"), message);
    if (message === null) return hideTabError(where);
    showTabError(where, message);
  };
  // validate(value) gives the message of a value that is shown while it is typed; error is a fixed message of the whole field.
  const messageOf = (value) => {
    if (validate !== null) return validate(value);
    // default: a value without an error is checked as an address when the item is an address.
    return error ?? (kind === "address" && !isSettingAddress(value) ? ADDRESS_ERROR : null);
  };
  const check = () => {
    const message = messageOf(input.value);
    show(message);
    return message === null;
  };
  // An invalid value stops its change before the delegated root of the tab, so the stored value stays.
  input.addEventListener("change", (e) => { if (!check()) e.stopPropagation(); });
  input.addEventListener("input", () => { if (kind === "address" || validate !== null) check(); });
  const wrap = formText(document, input, line);
  if (error !== null) show(error);
  else if (kind === "address" && !isSettingAddress(now)) show(ADDRESS_ERROR);
  else if (validate !== null) show(validate(now));
  return wrap;
}

/** Whether an entry is an integer inside the range: the store refuses any other entry, so the box only follows a valid one. */
const inRange = (raw, min, max) => raw !== "" && Number.isInteger(Number(raw)) && Number(raw) >= min && Number(raw) <= max;

/**
 * The secret row of a Text item with kind secret (docs/spec/settings.md#secret-settings): the masked field, the buttons Set and Clear and the
 * status core.settings.secret. The field has no command of its own: Enter and Set run core.settings.secret.set with the typed text as value,
 * and Clear runs core.settings.secret.clear. The page redraws the row when the state changes, which empties the field.
 */
export function secretField({ key, plugin, state, label = null, disabled = false }) {
  if (state !== null && state !== "set" && state !== "unset") throw new Error(`secret ${plugin}.${key} has the state ${state}, which is not set, unset or none`);
  const wrap = element("div", "set-secret");
  const field = text({ key, kind: "secret", label, disabled, expose: "core.settings-tab.secret" });
  const input = field.querySelector("input");
  const submit = () => ({ plugin, key, value: input.value });
  bind(input, "core.settings.secret.set", submit, { event: "keydown", when: (e) => e.key === "Enter" });
  const set = button({ label: "설정", variant: "primary", size: "sm", disabled, command: "core.settings.secret.set", params: {}, expose: "core.settings-tab.secret-set" });
  bind(set, "core.settings.secret.set", submit);
  const clear = button({ label: "지우기", size: "sm", disabled, command: "core.settings.secret.clear", params: { plugin, key }, expose: "core.settings-tab.secret-clear" });
  wrap.append(field);
  // A key with no state shows no status (docs/spec/settings.md#secret-settings).
  if (state !== null) {
    const status = badge({ text: state === "set" ? "설정됨" : "설정 안 됨", tone: state === "set" ? "ok" : "neutral", expose: "core.settings-tab.secret-state" });
    status.dataset.status = "core.settings.secret";
    wrap.append(status);
  }
  wrap.append(set, clear);
  return wrap;
}

/** Number: the stepper − value unit + of an integer range (docs/spec/settings.md#controls). A step and an entry run command with the value. */
export function number({ key, now, min, max, step = 1, unit = "", label = "", disabled = false, command = "core.settings.change", scope = "common" }) {
  if (!Number.isInteger(now) || now < min || now > max) throw new Error(`the number ${key} shows ${String(now)}, which is not an integer from ${min} to ${max}`);
  // The parts are the components controlsNumber, controlsStepButton, controlsStepRule, controlsStepValue, controlsStepUnit and
  // controlsStepUnitText of docs/spec/components/controls.json; this function only composes them and marks their commands.
  const wrap = controlsNumberElement(document, { disabled, label });
  wrap.dataset.expose = "core.settings-tab.stepper";
  wrap.dataset.key = key;
  const stepButton = (sign, title) => {
    const el = controlsStepButtonElement(document, { name: "core.settings-tab.step", label: sign < 0 ? "−" : "+", disabled: disabled || (sign < 0 ? now <= min : now >= max) });
    el.dataset.key = key;
    el.setAttribute("aria-label", `${label} ${title}`.trim());
    el.title = title;
    mark(el, command, { key, value: now + sign * step, scope });
    return el;
  };
  const input = controlsStepValueElement(document, { name: "core.settings-tab.number-value", value: String(now), label, disabled });
  Object.assign(input, { min: String(min), max: String(max), step: String(step) });
  input.dataset.set = key;
  mark(input, command, { key, scope });
  const rule = controlsStepRuleElement(document);
  rule.append(input);
  wrap.append(stepButton(-1, "줄이기"), rule);
  if (unit !== "") {
    const unitBox = controlsStepUnitElement(document);
    unitBox.append(controlsStepUnitTextElement(document, { text: unit }));
    wrap.append(unitBox);
  }
  wrap.append(stepButton(1, "늘리기"));
  return wrap;
}

/**
 * Slider: the range and the value box with its unit (docs/spec/settings.md#controls). The box follows the drag without a command, and the
 * command runs once at the release; an entry in the box runs it with the value as typed, and the store refuses a value out of the range.
 */
export function slider({ key, now, min, max, step, unit, label = "", disabled = false, command = "core.settings.change", scope = "common" }) {
  if (!(min < max)) throw new Error(`the slider ${key} has min ${min}, which is not below max ${max}`);
  // The wrap, the range and the value box are the components controlsSlider, controlsSliderRange, controlsSliderValueBox and their parts
  // of docs/spec/components/controls.json; this function only composes them and marks their commands.
  const wrap = controlsSliderElement(document, { label });
  const box = controlsSliderValueElement(document, { name: "core.settings-tab.number-value", value: String(now), label: `${label} 값`.trim(), disabled });
  Object.assign(box, { min: String(min), max: String(max), step: String(step) });
  box.dataset.set = key;
  mark(box, command, { key, scope });
  // The box follows the drag through the change of the generated range, which runs with the value at each move.
  const range = controlsSliderRangeElement(document, { name: "core.settings-tab.set", value: String(now), min: String(min), max: String(max),
    step: String(step), label, disabled, change: (value) => { box.value = String(value); } });
  range.dataset.set = key;
  mark(range, command, { key, scope });
  box.addEventListener("change", () => {
    if (inRange(box.value, min, max)) {
      range.value = box.value;
      range.dispatchEvent(new Event("input"));
    }
  });
  const boxWrap = controlsSliderValueBoxElement(document, { disabled, label });
  boxWrap.dataset.expose = "core.settings-tab.number-box";
  boxWrap.dataset.key = key;
  boxWrap.append(box, controlsSliderUnitElement(document, { text: unit }));
  wrap.append(range, boxWrap);
  return wrap;
}

// The key text of each platform (docs/spec/exposure.md#keyboard-shortcuts): the modifiers in their display order with their text, the
// text after each modifier, and the text of the named keys of shortcuts.json. The key text is a fixed table of the keys that shortcuts.json
// uses; a key outside it is an error. On Linux and Windows cmd and ctrl are both the Control key.
const MAC_KEY_TEXT = {
  modifiers: [["ctrl", "⌃"], ["opt", "⌥"], ["shift", "⇧"], ["cmd", "⌘"]],
  after: "",
  keys: { Backspace: "⌫", Enter: "↩", Escape: "⎋", Tab: "⇥", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→" },
};
const NAMED_KEY_TEXT = {
  modifiers: [["cmd", "Ctrl"], ["ctrl", "Ctrl"], ["opt", "Alt"], ["shift", "Shift"]],
  after: "+",
  keys: { Backspace: "Backspace", Enter: "Enter", Escape: "Escape", Tab: "Tab", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→" },
};

/**
 * Whether the page shows the macOS key text. navigator.platform names the platform of the web view or the browser that delivers the keys of
 * the page, and a value that begins with Mac is macOS; the page receives no other fact of its platform (docs/spec/exposure.md#keyboard-shortcuts).
 */
export const MAC_KEYS = navigator.platform.startsWith("Mac");

/**
 * The key text of the shortcuts.json entry whose command is name, such as ⌘F on macOS and Ctrl+F elsewhere, or null while its key is empty
 * (docs/spec/settings.md#controls). table is the shortcut declaration, shortcuts.json by default, and mac selects the macOS key text.
 */
export function shortcutText(name, table = shortcutTable, mac = MAC_KEYS) {
  const entries = table.shortcuts.filter((entry) => entry.command === name);
  if (entries.length === 0) throw new Error(`the shortcut ${name} has no entry in shortcuts.json`);
  const keys = [...new Set(entries.map((entry) => entry.key))];
  if (keys.length > 1) throw new Error(`the shortcut ${name} has ${keys.length} keys in shortcuts.json: ${keys.join(", ")}`);
  return keyText(name, keys[0], mac);
}

/**
 * The key text of the shortcuts.json entry whose command is name and whose params hold param with value, such as ⌘B for core.sidebar.toggle
 * with side left on macOS, or null while its key is empty. table is the shortcut declaration, shortcuts.json by default, and mac selects
 * the macOS key text.
 */
export function shortcutTextOf(name, param, value, table = shortcutTable, mac = MAC_KEYS) {
  const entries = table.shortcuts.filter((entry) => entry.command === name && entry.params?.[param] === value);
  if (entries.length !== 1) throw new Error(`the shortcut ${name} with ${param} ${value} has ${entries.length} entries in shortcuts.json, not one`);
  return keyText(name, entries[0].key, mac);
}

/**
 * The key text of shortcut, a key in the form of shortcuts.json that name names in errors, or null when shortcut is empty. mac selects the
 * macOS key text, and the Linux and Windows key text otherwise.
 */
export function keyText(name, shortcut, mac = MAC_KEYS) {
  if (shortcut === "") return null;
  const table = mac ? MAC_KEY_TEXT : NAMED_KEY_TEXT;
  const parts = shortcut.split("+");
  const key = parts.pop();
  for (const part of parts) {
    if (!table.modifiers.some(([modifier]) => modifier === part)) throw new Error(`the shortcut ${name} has the modifier ${part}, which has no key text`);
  }
  if (!mac && parts.includes("cmd") && parts.includes("ctrl")) {
    throw new Error(`the shortcut ${name} has cmd and ctrl, which are both the Control key on Linux and Windows`);
  }
  const modifiers = table.modifiers.filter(([modifier]) => parts.includes(modifier)).map(([, text]) => `${text}${table.after}`).join("");
  if (key.length === 1) return `${modifiers}${key.toUpperCase()}`;
  if (!Object.hasOwn(table.keys, key)) throw new Error(`the shortcut ${name} has the key ${key}, which has no key text`);
  return `${modifiers}${table.keys[key]}`;
}

/**
 * KeyLine: a wrapping line of pairs [key text, label], each key in a key box followed by its label, then the controls, as the design's
 * .lay-cap (docs/spec/settings.md#order-rows).
 */
export function keyLine(pairs, controls = []) {
  return formKeyLine(document, pairs, controls);
}

/**
 * Search: the search icon, one line and the shortcut hint, the box controlsSearchBox core.settings-tab.search-box that holds the icon
 * controlsSearchIcon, the bare field controlsSearchField and the key hint controlsSearchKey (F1987-7.87). Each typed text runs command
 * with the text as valueName. The box is keyed by the element name of the field, or by the key of the search field of a plugin page,
 * its item command.
 */
export function search({ placeholder, now = "", kbd = null, command, params = {}, valueName = "query", expose = "core.settings-tab.find", key = null }) {
  const wrap = controlsSearchBoxElement(document, { label: placeholder });
  wrap.dataset.expose = "core.settings-tab.search-box";
  // default: a search box without its own key is keyed by its element name, unique on the settings tab.
  wrap.dataset.key = key ?? expose;
  // The design draws the field as an input of type text, with no clear control: the end of the field holds the hint.
  const input = controlsSearchFieldElement(document, { name: expose, now, placeholder, label: placeholder });
  // default: a search field without a key is the one field of its element name.
  if (key !== null) input.dataset.key = key;
  input.dataset.live = "";
  mark(input, command, params, valueName);
  // Escape empties a field with a text, as it empties a search field of the browser, and runs the search with the empty query.
  input.addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || input.value === "") return;
    e.preventDefault();
    input.value = "";
    // The event of the window of the field, so the binder of that document takes it.
    input.dispatchEvent(new input.ownerDocument.defaultView.Event("input", { bubbles: true }));
  });
  wrap.append(controlsSearchIconElement(document, { icon: designIcon("search", "design") }), input);
  if (kbd !== null) {
    const hint = controlsSearchKeyElement(document);
    hint.append(controlsSearchKeyTextElement(document, { text: kbd }));
    wrap.append(hint);
  }
  return wrap;
}

/** The buttons ↑ and ↓ of one row of an order: ↑ is disabled on the first row and ↓ on the last; each runs command with the whole new order. */
function moveButtons({ key, now, index, label, disabled, command, scope }) {
  const swapped = (from, to) => { const next = [...now]; [next[from], next[to]] = [next[to], next[from]]; return next; };
  const move = (to, iconName, title) => button({ label: `${label} ${title}`, variant: "ghost", size: "sm", icon: iconName, iconOnly: true,
    disabled: disabled || to < 0 || to >= now.length, command, params: { key, value: to < 0 || to >= now.length ? now : swapped(index, to), scope },
    expose: "core.settings-tab.order", key });
  return [move(index - 1, "settings-up", "위로"), move(index + 1, "settings-down", "아래로")];
}

/** The label of each item of an order, which refuses an item that labels does not name. */
function orderLabel(key, labels, item) {
  if (!Object.hasOwn(labels, item)) throw new Error(`the order ${key} has the item ${item}, which has no label`);
  return labels[item];
}

/**
 * Order: the design's .c-order, one ordered list of the items in one box (docs/spec/settings.md#order-rows). Each row shows its number, its
 * label and the buttons ↑ and ↓. labels maps an item to its name.
 */
export function order({ key, now, labels, disabled = false, command = "core.settings.change", scope = "common" }) {
  // The box is settingsOrderList of the spec and each row settingsOrderRow (F1987-31.03).
  const list = settingsOrderListElement(document, { label: "순서" });
  list.dataset.key = key;
  now.forEach((item, index) => {
    const label = orderLabel(key, labels, item);
    const row = settingsOrderRowElement(document, { name: "core.settings-tab.order-row", number: String(index + 1), label,
      moves: moveButtons({ key, now, index, label, disabled, command, scope }) });
    row.dataset.key = `${key}:${item}`;
    list.append(row);
  });
  return list;
}

// generated:begin settingsSideList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the ol of the side list of a sidebar group, a list of its rows that stand directly in the card of the section with no border, the rule line between two rows, a list named label, in the document doc and returns it. */
export function settingsSideListElement(doc, { label = "" } = {}) {
  return settingsSideListApply(doc.createElement("ol"), { label });
}

/** Sets the class and the attributes of settingsSideList on root, an element that the caller holds, and returns root. */
export function settingsSideListApply(root, { label = "" } = {}) {
  root.className = "set-side-list";
  if (label !== "") {
    root.setAttribute("role", "list");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end settingsSideList
// generated:begin settingsSideRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the li of one row of a side list (.sl-r): its number in set-side-n in the mono font, its side name in set-side-name-w at weight-strong, its marks in the width that is left, its controls and then its children, the buttons up and down, u-4 apart, at least set-side-row-min-h high, a group labelled by label in the document doc and returns it. */
export function settingsSideRowElement(doc, { number, marks = [], controls = [], children = [], name, label = "" } = {}) {
  return settingsSideRowApply(doc.createElement("li"), { number, marks, controls, children, name, label });
}

/** Sets the class and the attributes of settingsSideRow on root, an element that the caller holds, and returns root. */
export function settingsSideRowApply(root, { number, marks = [], controls = [], children = [], name, label = "" } = {}) {
  root.className = "set-side-row";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "listitem");
  if (label !== "") root.setAttribute("aria-label", label);
  const doc = root.ownerDocument;
  const nEl = doc.createElement("div");
  nEl.className = "set-side-row__n";
  const numberEl = doc.createElement("span");
  numberEl.className = "set-side-row__number";
  numberEl.textContent = number;
  nEl.append(numberEl);
  const nameEl = doc.createElement("div");
  nameEl.className = "set-side-row__name";
  const labelEl = doc.createElement("span");
  labelEl.className = "set-side-row__label";
  labelEl.textContent = label;
  nameEl.append(labelEl);
  const spareEl = doc.createElement("div");
  spareEl.className = "set-side-row__spare";
  spareEl.append(...marks);
  const controlsEl = doc.createElement("div");
  controlsEl.className = "set-side-row__controls";
  controlsEl.append(...controls);
  root.append(nEl, nameEl, spareEl, controlsEl, ...children);
  return root;
}
// generated:end settingsSideRow
// generated:begin settingsSideSelect by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the span of the column of the set select of a side row, set-order-select-w wide in the document doc and returns it. */
export function settingsSideSelectElement(doc) {
  return settingsSideSelectApply(doc.createElement("span"));
}

/** Sets the class and the attributes of settingsSideSelect on root, an element that the caller holds, and returns root. */
export function settingsSideSelectApply(root) {
  root.className = "set-side__select";
  return root;
}
// generated:end settingsSideSelect
// generated:begin settingsSideNote by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the note of a side row, such as the note that a side shows only while its plugin has the focus, in the caption size in muted in the document doc, showing text. */
export function settingsSideNoteElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-side__note";
  el.textContent = text;
  return el;
}
// generated:end settingsSideNote
// generated:begin settingsSideMoves by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the span of the buttons up and down of a side row, next to each other with no gap (.sl-mv) in the document doc and returns it. */
export function settingsSideMovesElement(doc) {
  return settingsSideMovesApply(doc.createElement("span"));
}

/** Sets the class and the attributes of settingsSideMoves on root, an element that the caller holds, and returns root. */
export function settingsSideMovesApply(root) {
  root.className = "set-side__buttons";
  return root;
}
// generated:end settingsSideMoves
/**
 * SideList: an Order with row controls, the design's side list (.sl) of a sidebar group, whose rows stand directly in the card of the section
 * (docs/spec/settings.md#order-rows). The list is named by label, the label of its section. Each row shows its number, its side name, the marks and the note, the row controls and the buttons ↑
 * and ↓. rowMarks, rowControls and rowNote take an item and answer its elements, its elements and its note text (or null). The caller
 * places the list and the line after its box, and draws them again for a change of key.
 */
export function sideList({ key, label, now, labels, disabled = false, command = "core.settings.change", scope = "common", rowMarks = () => [],
  rowControls = () => [], rowNote = () => null }) {
  const list = settingsSideListElement(document, { label });
  list.dataset.key = key;
  now.forEach((item, index) => {
    const label = orderLabel(key, labels, item);
    // The row and its parts are the generated parts of the spec (docs/spec/settings.md#order-rows).
    const note = rowNote(item);
    const marks = [...rowMarks(item), ...(note === null ? [] : [settingsSideNoteElement(document, { text: note })])];
    const controls = rowControls(item).map((control) => (control.classList.contains("set-select-w")
      ? settingsSideSelectElement(document).appendChild(control).parentElement : control));
    const moves = settingsSideMovesElement(document);
    moves.append(...moveButtons({ key, now, index, label, disabled, command, scope }));
    const row = settingsSideRowElement(document, { name: "core.settings-tab.side-row", number: String(index + 1), label, marks, controls,
      children: [moves] });
    row.dataset.key = `${key}:${item}`;
    list.append(row);
  });
  return list;
}

/** OrderRow: an Order card as one row of a list of rows, such as a search result, which carries key as data-row, so a change of key draws it again. */
export function orderRow(key, card) {
  const block = settingsOrderBlockElement(document);
  block.dataset.row = key;
  block.append(card);
  return block;
}

/**
 * Theme: one swatch per theme in the colors of the shown mode, with its name (docs/spec/settings.md#theme). A swatch runs
 * core.settings.theme with its name.
 */
export function theme({ themes, now, mode, disabled = false, scope = "common" }) {
  // The swatches stand in the grid settingsThemeGrid of the spec (docs/spec/settings.md#theme).
  const grid = settingsThemeGridElement(document);
  grid.setAttribute("role", "radiogroup");
  grid.setAttribute("aria-label", "테마");
  for (const t of themes) {
    const on = t.name === now;
    const c = t[mode];
    // The swatch, its preview and its parts are the generated parts of the spec in the colors of the theme (docs/spec/settings.md#theme):
    // the box bg1 with the line edge, the rail bar and two cards bg2 with the line2 edge, the first with the rail dot.
    const rail = settingsThemeRailElement(document, { fill: c.rail });
    const first = settingsThemeCardElement(document, { fill: c.bg2, edge: c.line2 });
    first.append(settingsThemeDotElement(document, { fill: c.rail }));
    const preview = settingsThemePreviewElement(document, { fill: c.bg1, edge: c.line });
    preview.append(rail, first, settingsThemeCardElement(document, { fill: c.bg2, edge: c.line2 }));
    const el = settingsThemeSwatchElement(document, { name: "core.settings-tab.theme", label: t.name, item: `theme:${t.name}`, checked: on, disabled,
      children: [preview] });
    el.dataset.on = String(on);
    mark(el, "core.settings.theme", { name: t.name, scope });
    grid.append(el);
  }
  return grid;
}

// generated:begin settingsStatusList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the box of the rows of a Status (.integ-list): its rows one under the other, the rule line between two, in the rule border and the set-status-r corner that clips them, a list named label, in the document doc and returns it. */
export function settingsStatusListElement(doc, { label = "" } = {}) {
  return settingsStatusListApply(doc.createElement("div"), { label });
}

/** Sets the class and the attributes of settingsStatusList on root, an element that the caller holds, and returns root. */
export function settingsStatusListApply(root, { label = "" } = {}) {
  root.className = "set-status";
  if (label !== "") {
    root.setAttribute("role", "list");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end settingsStatusList
// generated:begin settingsStatusRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of one row of a Status (.integ-row): the badge column set-status-badge-w wide, the label over the path in the mono font, which take the rest of the line, and the action, the parts of the caller, at its end, on the background color; the path is the tooltip of the row, a group labelled by title in the document doc and returns it. */
export function settingsStatusRowElement(doc, { badge = [], children = [], name, title = "", path = "" } = {}) {
  return settingsStatusRowApply(doc.createElement("div"), { badge, children, name, title, path });
}

/** Sets the class and the attributes of settingsStatusRow on root, an element that the caller holds, and returns root. */
export function settingsStatusRowApply(root, { badge = [], children = [], name, title = "", path = "" } = {}) {
  root.className = "set-status__row";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "listitem");
  if (title !== "") root.setAttribute("aria-label", title);
  if (path !== "") root.title = path;
  const doc = root.ownerDocument;
  const badgeEl = doc.createElement("div");
  badgeEl.className = "set-status__row__badge";
  badgeEl.append(...badge);
  const bodyEl = doc.createElement("div");
  bodyEl.className = "set-status__row__body";
  const titleEl = doc.createElement("span");
  titleEl.className = "set-status__row__title";
  titleEl.textContent = title;
  const pathEl = doc.createElement("span");
  pathEl.className = "set-status__row__path";
  pathEl.textContent = path;
  bodyEl.append(titleEl, pathEl);
  root.append(badgeEl, bodyEl, ...children);
  return root;
}
// generated:end settingsStatusRow
// generated:begin settingsOrderRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of one row of an Order (.c-order-row): its top rule line of topLine inside its height, none on the first row, its number in the mono font, its label that fills the row with its marks, its buttons up and down side by side, and the further controls of the caller, u-4 apart, a group labelled by label in the document doc and returns it. */
export function settingsOrderRowElement(doc, { number, marks = [], moves = [], children = [], name, label = "" } = {}) {
  return settingsOrderRowApply(doc.createElement("div"), { number, marks, moves, children, name, label });
}

/** Sets the class and the attributes of settingsOrderRow on root, an element that the caller holds, and returns root. */
export function settingsOrderRowApply(root, { number, marks = [], moves = [], children = [], name, label = "" } = {}) {
  root.className = "set-order-row";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "listitem");
  if (label !== "") root.setAttribute("aria-label", label);
  const doc = root.ownerDocument;
  const nEl = doc.createElement("div");
  nEl.className = "set-order-row__n";
  const numberEl = doc.createElement("span");
  numberEl.className = "set-order-row__number";
  numberEl.textContent = number;
  nEl.append(numberEl);
  const nameEl = doc.createElement("div");
  nameEl.className = "set-order-row__name";
  const labelEl = doc.createElement("span");
  labelEl.className = "set-order-row__label";
  labelEl.textContent = label;
  nameEl.append(labelEl, ...marks);
  const movesEl = doc.createElement("div");
  movesEl.className = "set-order-row__moves";
  movesEl.append(...moves);
  root.append(nEl, nameEl, movesEl, ...children);
  return root;
}
// generated:end settingsOrderRow
// generated:begin settingsOrderList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the box of the rows of an Order (.c-order): its rows one under the other in the edge border and the set-r corner on the background color, each row after the first with its own top rule line, a list named label, in the document doc and returns it. */
export function settingsOrderListElement(doc, { label = "" } = {}) {
  return settingsOrderListApply(doc.createElement("div"), { label });
}

/** Sets the class and the attributes of settingsOrderList on root, an element that the caller holds, and returns root. */
export function settingsOrderListApply(root, { label = "" } = {}) {
  root.className = "set-order";
  if (label !== "") {
    root.setAttribute("role", "list");
    root.setAttribute("aria-label", label);
  }
  return root;
}
// generated:end settingsOrderList
// generated:begin settingsOrderBlock by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the block of an Order (.set-order-block): the box of the rows over the line under it, such as the shortcut line, u-4 apart in the document doc and returns it. */
export function settingsOrderBlockElement(doc) {
  return settingsOrderBlockApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsOrderBlock on root, an element that the caller holds, and returns root. */
export function settingsOrderBlockApply(root) {
  root.className = "set-order-block";
  return root;
}
// generated:end settingsOrderBlock

/**
 * Status: one row per part with its badge, its title over its path and its action at the end (docs/spec/settings.md#status), in a list
 * named label. A row is {key, badge: {text, tone, icon?}, title, path, action?: {label, command, params, expose, variant?}}.
 */
export function status({ rows, label = "" }) {
  // The box is settingsStatusList of the spec, a list named by the label of its item, which draws the line between two rows; each row is
  // the element core.settings-tab.status-row (F1987-8.83).
  const list = settingsStatusListElement(document, { label });
  for (const part of rows) {
    // The row is settingsStatusRow of the spec: the badge column, the title over the path, which is its tooltip, and the action (F1987-31.01).
    const action = [];
    if (part.action) {
      const { label, command, params = {}, expose: actionExpose, variant = "secondary" } = part.action;
      action.push(button({ label, variant, size: "sm", command, params, expose: actionExpose, key: part.key }));
    }
    const row = settingsStatusRowElement(document, { name: "core.settings-tab.status-row", title: part.title, path: part.path,
      badge: [badge(part.badge)], children: action });
    row.dataset.key = part.key;
    list.append(row);
  }
  return list;
}

/**
 * SetEditor: the editor of a sidebar set (docs/spec/settings.md#set-editor). It holds the name field, whose empty value shows the line
 * core.settings-tab.text-error under the field; the layout segment core.settings-tab.layout with list and tabs; the chips of the sections, each with its remove button and, for a
 * plugin that is not loaded, the missing form; the section select, whose options show the plugin id as their hint; and the done button core.settings-tab.edit.
 * Each change runs core.settings.sets.update or core.settings.sets.row with the set id and the scope.
 */
export function setEditor({ set, remaining, scope = "common" }) {
  // The editor is the generated settingsSetEditor, whose lines settingsSetEditorLine hold a label column and a value column
  // (docs/spec/settings.md#set-editor).
  const root = settingsSetEditorElement(document);
  root.dataset.set = set.id;
  const line = (label, value) => {
    const labelEl = settingsSetEditorLabelElement(document);
    labelEl.append(typeof label === "string" ? settingsSetEditorNameElement(document, { text: label }) : label);
    const valueEl = settingsSetEditorValueElement(document);
    valueEl.append(value);
    const el = settingsSetEditorLineElement(document);
    el.append(labelEl, valueEl);
    return el;
  };
  root.append(line("이름", text({
    key: `${set.id}.title`, now: set.title, kind: "text", label: "세트 이름", command: "core.settings.sets.update", params: { id: set.id, scope },
    valueName: "title", scope, expose: "core.settings-tab.set-title", validate: (value) => (value.trim() === "" ? "이름이 필요하다." : null),
  })));
  root.append(line("배치", segmented({
    key: `layout:${set.id}`, options: [["list", "목록"], ["tabs", "탭"]], now: set.layout, command: "core.settings.sets.update",
    expose: "core.settings-tab.layout", params: (value) => ({ id: set.id, layout: value, scope }), label: "배치",
  })));
  const sections = settingsSetEditorSectionsElement(document);
  if (set.sections.length === 0) {
    sections.append(caption("아직 섹션이 없다."));
  } else {
    const chips = settingsPluginSectionsElement(document);
    set.sections.forEach((section, index) => chips.append(chip({
      text: section.label, key: section.id, missing: section.missing,
      remove: { command: "core.settings.sets.row", params: { id: set.id, action: "remove", index, scope } },
    })));
    sections.append(chips);
  }
  if (remaining.length > 0) {
    sections.append(select({
      key: `${set.id}.add`, options: [["", "섹션 추가…"], ...remaining.map((item) => [item.id, item.label, item.plugin])], now: "",
      label: "섹션 추가", command: "core.settings.sets.row", params: { id: set.id, action: "add", scope }, valueName: "section", scope,
      expose: "core.settings-tab.add",
    }));
  }
  root.append(line("섹션", sections));
  root.append(line(caption("바꾼 값은 바로 저장된다. 같은 섹션은 한 세트에 한 번만 들어간다."),
    button({ label: "완료", variant: "primary", size: "sm", command: "core.settings-tab.edit", params: { set: null }, expose: "core.settings-tab.edit" })));
  return root;
}

/** The button core.settings-tab.create with the plus icon of the design: it runs core.settings.sets.create with the scope and opens the editor of the set. */
export function setNewButton({ scope = "common" }) {
  return button({ label: "새 세트", icon: "settings-plus", command: "core.settings.sets.create", params: { scope }, expose: "core.settings-tab.create" });
}

/**
 * SetList: one row per sidebar set (docs/spec/settings.md#sidebar-sets). The row shows the name, or the unnamed text, the layout badge
 * of tabs or list, the used-by line when a link uses the set, and the section chips with the missing form; then the button
 * core.settings-tab.edit, which reads done while the set is edited, and core.settings-tab.delete, which runs core.settings-tab.confirm {kind: "set", id, answer: "ask"}.
 */
export function setRow({ set, usedBy, editing = false, confirming = false, scope = "common" }) {
  // The card and its parts are the generated settingsSetCard, settingsSetBody, settingsSetHead, settingsSetTitle and settingsSetActions
  // (docs/spec/settings.md#sidebar-sets).
  const title = set.title.trim() === "" ? "(이름 없음)" : set.title;
  const row = settingsSetCardElement(document, { name: "core.settings-tab.set-card", item: set.id, label: title, on: editing });
  row.dataset.set = set.id;
  row.dataset.key = set.id;
  const head = settingsSetHeadElement(document);
  head.append(settingsSetTitleElement(document, { text: title }));
  head.append(badge({ text: set.layout === "tabs" ? "탭" : "목록", tone: "neutral" }));
  if (usedBy.length > 0) head.append(caption(`· 쓰는 곳: ${usedBy.join(", ")}`, { help: true }));
  const chips = settingsPluginSectionsElement(document);
  if (set.sections.length === 0) chips.append(caption("섹션 없음", { help: true, regular: true }));
  for (const section of set.sections) {
    chips.append(chip({ text: section.label, key: section.id, missing: section.missing }));
  }
  const body = settingsSetBodyElement(document);
  body.append(head, chips);
  const actions = settingsSetActionsElement(document);
  if (confirming) {
    actions.append(setConfirm({ set, uses: usedBy }));
  } else {
    actions.append(button({
      label: editing ? "완료" : "편집", variant: editing ? "primary" : "secondary", size: "sm",
      command: "core.settings-tab.edit", params: { set: editing ? null : set.id }, expose: "core.settings-tab.edit",
    }));
    actions.append(button({ label: "삭제", variant: "ghost", size: "sm", command: "core.settings-tab.confirm", params: { kind: "set", id: set.id, answer: "ask" }, expose: "core.settings-tab.delete" }));
  }
  row.append(body, actions);
  return row;
}
export function setConfirm({ set, uses }) {
  const wrap = settingsSetConfirmElement(document);
  wrap.append(caption(uses.length > 0 ? "쓰는 곳은 “사용 안 함”이 된다." : "삭제할까?", { help: true, regular: true }));
  wrap.append(button({ label: "취소", variant: "ghost", size: "sm", command: "core.settings-tab.confirm", params: { kind: "set", id: set.id, answer: "no" }, expose: "core.settings-tab.confirm-no" }));
  wrap.append(button({ label: "삭제", variant: "danger", size: "sm", command: "core.settings-tab.confirm", params: { kind: "set", id: set.id, answer: "yes" }, expose: "core.settings-tab.confirm-yes" }));
  return wrap;
}

/**
 * SetList: the sidebar sets page of the settings tab, one set row per set in the declared order, the editor under the row that is edited,
 * and the button core.settings-tab.create below them. usedBy(id) gives the names of the sides and plugin windows that use the set, and remainingOf(set)
 * gives the registered sections that the set does not contain.
 */
export function setList({ sets, editingId = null, confirmingId = null, usedBy, remainingOf, scope = "common", emptyLine = null }) {
  const list = settingsSetListElement(document);
  if (sets.length === 0 && emptyLine !== null) list.append(caption(emptyLine));
  for (const set of sets) {
    list.append(setRow({ set, usedBy: usedBy(set.id), editing: set.id === editingId, confirming: set.id === confirmingId, scope }));
    if (set.id === editingId) list.append(setEditor({ set, remaining: remainingOf(set), scope }));
  }
  // The button stands in a block line, so it keeps its own width at the start of the line, as the design's div around it.
  const line = settingsSetNewElement(document);
  line.append(setNewButton({ scope }));
  list.append(line);
  return list;
}

// generated:begin settingsPageTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the title of the head of a settings page, the name of a plugin on its page in the document doc, showing text, exposed as the element name. */
export function settingsPageTitleElement(doc, { name, text } = {}) {
  const el = doc.createElement("h2");
  el.className = "set-head__title";
  el.dataset.expose = name;
  el.textContent = text;
  return el;
}
// generated:end settingsPageTitle

// generated:begin settingsPageDescription by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the description of the head of a settings page, one paragraph whose line breaks stay inside it in the document doc, showing text, exposed when name is a string. */
export function settingsPageDescriptionElement(doc, { name = null, text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-head__desc";
  if (name !== null) el.dataset.expose = name;
  el.textContent = text.split("\n").map((line) => line.replace(/\s+/g, " ").trim()).filter((line) => line !== "").join("\n");
  return el;
}
// generated:end settingsPageDescription

// generated:begin settingsSectionNote by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the note line under the box of a section, one paragraph that stands set-desc-after-gap below the box and wraps within the reading width in the document doc, showing text. */
export function settingsSectionNoteElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-group__note";
  el.textContent = text;
  return el;
}
// generated:end settingsSectionNote

// generated:begin settingsBrowseCount by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the cell of the count line of Browse at the end of its line in the document doc and returns it. */
export function settingsBrowseCountElement(doc) {
  return settingsBrowseCountApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseCount on root, an element that the caller holds, and returns root. */
export function settingsBrowseCountApply(root) {
  root.className = "set-browse-count";
  return root;
}
// generated:end settingsBrowseCount

// generated:begin settingsBrowseHide by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the switch Hide installed of Browse with its visible text after it, u-4 apart in the document doc and returns it. */
export function settingsBrowseHideElement(doc) {
  return settingsBrowseHideApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseHide on root, an element that the caller holds, and returns root. */
export function settingsBrowseHideApply(root) {
  root.className = "set-browse-hide";
  return root;
}
// generated:end settingsBrowseHide

// generated:begin settingsBrowseHideText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the visible text of the switch Hide installed of Browse, at set-text-sm in fg2 in the document doc, showing text. */
export function settingsBrowseHideTextElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-browse-hide__text";
  el.textContent = text;
  return el;
}
// generated:end settingsBrowseHideText

// generated:begin settingsBrowseSub by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the line of the maker, the switch and the count of Browse, set-browse-sub-gap apart on one line that wraps in the document doc and returns it. */
export function settingsBrowseSubElement(doc) {
  return settingsBrowseSubApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseSub on root, an element that the caller holds, and returns root. */
export function settingsBrowseSubApply(root) {
  root.className = "set-browse-sub";
  return root;
}
// generated:end settingsBrowseSub

// generated:begin settingsBrowseSort by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the cell of the select Sort of Browse, set-browse-sort-w wide in the document doc and returns it. */
export function settingsBrowseSortElement(doc) {
  return settingsBrowseSortApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseSort on root, an element that the caller holds, and returns root. */
export function settingsBrowseSortApply(root) {
  root.className = "set-browse-sort";
  return root;
}
// generated:end settingsBrowseSort

// generated:begin settingsBrowseSearch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the cell of the search of Browse, which grows from set-browse-search-min in the document doc and returns it. */
export function settingsBrowseSearchElement(doc) {
  return settingsBrowseSearchApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseSearch on root, an element that the caller holds, and returns root. */
export function settingsBrowseSearchApply(root) {
  root.className = "set-browse-search";
  return root;
}
// generated:end settingsBrowseSearch

// generated:begin settingsBrowseTop by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the line of the search and the sort of Browse, set-browse-top-gap apart on one line that wraps in the document doc and returns it. */
export function settingsBrowseTopElement(doc) {
  return settingsBrowseTopApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseTop on root, an element that the caller holds, and returns root. */
export function settingsBrowseTopApply(root) {
  root.className = "set-browse-top";
  return root;
}
// generated:end settingsBrowseTop

// generated:begin settingsBrowseHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the head of Browse, its line of the search and the sort, the category chips and its line of the maker, the switch and the count, u-4 apart in the document doc and returns it. */
export function settingsBrowseHeadElement(doc) {
  return settingsBrowseHeadApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseHead on root, an element that the caller holds, and returns root. */
export function settingsBrowseHeadApply(root) {
  root.className = "set-browse-head";
  return root;
}
// generated:end settingsBrowseHead

// generated:begin settingsHeadText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the title block of the page head, the back link of a plugin page, the title and the description, one under the other at its start, which wraps inside the head in the document doc and returns it. */
export function settingsHeadTextElement(doc) {
  return settingsHeadTextApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsHeadText on root, an element that the caller holds, and returns root. */
export function settingsHeadTextApply(root) {
  root.className = "set-head__text";
  return root;
}
// generated:end settingsHeadText

// generated:begin settingsHeadScope by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the side of the page head, the scope control or the badge Global only with the folder caption under it, stacked at its start with no space between them in the document doc and returns it. */
export function settingsHeadScopeElement(doc) {
  return settingsHeadScopeApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsHeadScope on root, an element that the caller holds, and returns root. */
export function settingsHeadScopeApply(root) {
  root.className = "set-head__scope";
  return root;
}
// generated:end settingsHeadScope
// generated:begin settingsHeadFolder by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the folder caption of the project scope under the scope control, the whole path in the UI mono font at set-text-xs in the muted color, breaking after a space, a hyphen and a path separator in the document doc, showing text, exposed as the element name. */
export function settingsHeadFolderElement(doc, { name, text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-head__folder";
  el.dataset.expose = name;
  el.replaceChildren(...text.split(/(?<=[ \-/\\])/).flatMap((part, index) => (index === 0 ? [part] : [doc.createElement("wbr"), part])));
  return el;
}
// generated:end settingsHeadFolder
// generated:begin settingsMenuCount by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the plain count at the end of a menu item when no badge tone applies, the description text of the design (.c-desc) in the document doc, showing text. */
export function settingsMenuCountElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-count";
  el.textContent = text;
  return el;
}
// generated:end settingsMenuCount

// generated:begin settingsSearchCrumb by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the group name above a row of a search result, the page and the group of its setting at set-text-help in fg3 on one line that ends with an ellipsis in the document doc, showing text. */
export function settingsSearchCrumbElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-search__crumb";
  el.textContent = text;
  return el;
}
// generated:end settingsSearchCrumb

// generated:begin settingsBrowseTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the title of the card that opens Browse, at set-text in the weight set-browse-title-weight in the document doc, showing text. */
export function settingsBrowseTitleElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-browse-card__title";
  el.textContent = text;
  return el;
}
// generated:end settingsBrowseTitle

// generated:begin settingsBrowseText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the text of the card that opens Browse, its title over its caption, which takes the width that the button leaves in the document doc and returns it. */
export function settingsBrowseTextElement(doc) {
  return settingsBrowseTextApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseText on root, an element that the caller holds, and returns root. */
export function settingsBrowseTextApply(root) {
  root.className = "set-browse-card__text";
  return root;
}
// generated:end settingsBrowseText

// generated:begin settingsPluginWarnText by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the text of the warning of the row Requires, at set-text-help in the warn color, which wraps in the document doc, showing text. */
export function settingsPluginWarnTextElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-plugin-warn__text";
  el.textContent = text;
  return el;
}
// generated:end settingsPluginWarnText

// generated:begin settingsPluginWarnMark by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the warn mark of the warning of the row Requires, a declared icon set-menu-icon wide in the warn token in the document doc, drawing the declared icon icon in warn. */
export function settingsPluginWarnMarkElement(doc, { icon } = {}) {
  const el = doc.createElement("span");
  el.className = "set-plugin-warn__mark";
  el.innerHTML = designIcon(icon, "design");
  return el;
}
// generated:end settingsPluginWarnMark

// generated:begin settingsPluginWarn by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the warning of the row Requires of an installed plugin, the warn mark and its text u-2 apart on one line in the document doc and returns it. */
export function settingsPluginWarnElement(doc) {
  return settingsPluginWarnApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginWarn on root, an element that the caller holds, and returns root. */
export function settingsPluginWarnApply(root) {
  root.className = "set-plugin-warn";
  return root;
}
// generated:end settingsPluginWarn

// generated:begin settingsPluginSections by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the span of the read-only chips of the sections that a plugin provides, u-2 apart on one line that wraps in the document doc and returns it. */
export function settingsPluginSectionsElement(doc) {
  return settingsPluginSectionsApply(doc.createElement("span"));
}

/** Sets the class and the attributes of settingsPluginSections on root, an element that the caller holds, and returns root. */
export function settingsPluginSectionsApply(root) {
  root.className = "set-plugin-sections";
  return root;
}
// generated:end settingsPluginSections
// generated:begin settingsChips by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the span of a row of chips and badges in one line, which the page places as one control: u-2 apart, centered across, wrapping at its width in the document doc and returns it. */
export function settingsChipsElement(doc) {
  return settingsChipsApply(doc.createElement("span"));
}

/** Sets the class and the attributes of settingsChips on root, an element that the caller holds, and returns root. */
export function settingsChipsApply(root) {
  root.className = "set-chips";
  return root;
}
// generated:end settingsChips

// generated:begin settingsBrowseBox by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the dashed box of the card that opens Browse, its text and its button set-browse-card-gap apart at both ends of one line, padded by set-browse-card-pad-y and set-browse-card-pad-x with the corner set-browse-card-r in the document doc and returns it. */
export function settingsBrowseBoxElement(doc) {
  return settingsBrowseBoxApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseBox on root, an element that the caller holds, and returns root. */
export function settingsBrowseBoxApply(root) {
  root.className = "set-browse-card__box";
  return root;
}
// generated:end settingsBrowseBox

// generated:begin settingsBrowseCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the card that opens Browse, set-browse-card-mt under what stands above it, holding its dashed box in the document doc and returns it. */
export function settingsBrowseCardElement(doc) {
  return settingsBrowseCardApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseCard on root, an element that the caller holds, and returns root. */
export function settingsBrowseCardApply(root) {
  root.className = "set-browse-card";
  return root;
}
// generated:end settingsBrowseCard

// generated:begin settingsToolFill by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the free room of the toolbar of Installed, which moves the items after it to the end of the line in the document doc. */
export function settingsToolFillElement(doc) {
  const el = doc.createElement("span");
  el.className = "set-tool__fill";
  return el;
}
// generated:end settingsToolFill

// generated:begin settingsToolSearch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the place of the search in the toolbar of Installed, set-tool-search-w wide in the document doc and returns it. */
export function settingsToolSearchElement(doc) {
  return settingsToolSearchApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsToolSearch on root, an element that the caller holds, and returns root. */
export function settingsToolSearchApply(root) {
  root.className = "set-tool__search";
  return root;
}
// generated:end settingsToolSearch

// generated:begin settingsPluginTool by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the toolbar of Installed, the search, the filter, the free room and Update all u-4 apart on one line that wraps, with u-6 under it in the document doc and returns it. */
export function settingsPluginToolElement(doc) {
  return settingsPluginToolApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginTool on root, an element that the caller holds, and returns root. */
export function settingsPluginToolApply(root) {
  root.className = "set-tool";
  return root;
}
// generated:end settingsPluginTool

// generated:begin settingsPluginPage by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the column of the parts of a plugin page, the tool row, the card of the rows and the card of Browse, or the box and its note, each of which keeps its own space in the document doc and returns it. */
export function settingsPluginPageElement(doc) {
  return settingsPluginPageApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginPage on root, an element that the caller holds, and returns root. */
export function settingsPluginPageApply(root) {
  root.className = "set-plugin-page";
  return root;
}
// generated:end settingsPluginPage

// generated:begin settingsFootSaved by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the text of the line of saving, at set-text-help in the muted color on one line in the document doc, showing text. */
export function settingsFootSavedElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-foot__saved";
  el.textContent = text;
  return el;
}
// generated:end settingsFootSaved

// generated:begin settingsFootOk by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the ok mark of the line of saving, a declared icon set-menu-icon wide in the ok token in the document doc, drawing the declared icon icon in ok. */
export function settingsFootOkElement(doc, { icon } = {}) {
  const el = doc.createElement("span");
  el.className = "set-foot__ok";
  el.innerHTML = designIcon(icon, "design");
  return el;
}
// generated:end settingsFootOk

// generated:begin settingsFootLine by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the span of the line of saving in the foot, the ok mark and the text u-4 apart on one line in the document doc and returns it. */
export function settingsFootLineElement(doc) {
  return settingsFootLineApply(doc.createElement("span"));
}

/** Sets the class and the attributes of settingsFootLine on root, an element that the caller holds, and returns root. */
export function settingsFootLineApply(root) {
  root.className = "set-foot__line";
  return root;
}
// generated:end settingsFootLine

// generated:begin settingsFoot by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the footer of the foot of the settings tab, set-foot-h high on bg1 under a rule line, padded by u-8 at each side, with the line of saving at its start and the undo toast at its end in the document doc and returns it. */
export function settingsFootElement(doc) {
  return settingsFootApply(doc.createElement("footer"));
}

/** Sets the class and the attributes of settingsFoot on root, an element that the caller holds, and returns root. */
export function settingsFootApply(root) {
  root.className = "set-foot";
  return root;
}
// generated:end settingsFoot

// generated:begin settingsThemeGrid by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the grid of the theme swatches, as many columns of at least theme-swatch-min-w as the pane holds, which share the rest of its width, theme-grid-gap apart, with theme-grid-margin under it in the document doc and returns it. */
export function settingsThemeGridElement(doc) {
  return settingsThemeGridApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsThemeGrid on root, an element that the caller holds, and returns root. */
export function settingsThemeGridApply(root) {
  root.className = "set-themes";
  return root;
}
// generated:end settingsThemeGrid

// generated:begin settingsThemeSwatch by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates one theme swatch, the radio of a theme: its preview over its name in the UI mono font at set-text-xs, fg2, and fg at weight 600 with the rail edge on acc-soft while its theme is the chosen one in the document doc, showing label, exposed as the element name. */
export function settingsThemeSwatchElement(doc, { name, label, item = "", checked = false, disabled = false, children = [] } = {}) {
  const el = doc.createElement("button");
  el.className = "set-theme";
  el.type = "button";
  el.setAttribute("role", "radio");
  el.setAttribute("aria-checked", String(checked));
  el.disabled = disabled;
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  const childrenEl = doc.createElement("span");
  childrenEl.className = "set-theme__children";
  childrenEl.append(...children);
  const labelEl = doc.createElement("span");
  labelEl.className = "set-theme__label";
  labelEl.textContent = label;
  el.append(childrenEl, labelEl);
  return el;
}
// generated:end settingsThemeSwatch

// generated:begin settingsThemePreview by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the preview box of a theme swatch in the bg1 of its theme with its line edge, which holds the rail bar and the two cards in the document doc and returns it. */
export function settingsThemePreviewElement(doc, { fill = "", edge = "" } = {}) {
  return settingsThemePreviewApply(doc.createElement("div"), { fill, edge });
}

/** Sets the class and the attributes of settingsThemePreview on root, an element that the caller holds, and returns root. */
export function settingsThemePreviewApply(root, { fill = "", edge = "" } = {}) {
  root.className = "set-theme__pv";
  if (fill !== "") {
    root.style.setProperty("--set-theme__pv-fill", fill);
  } else {
    root.style.removeProperty("--set-theme__pv-fill");
  }
  if (edge !== "") {
    root.style.setProperty("--set-theme__pv-edge", edge);
  } else {
    root.style.removeProperty("--set-theme__pv-edge");
  }
  return root;
}
// generated:end settingsThemePreview

// generated:begin settingsThemeRail by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the rail bar of a theme preview over its start across its height, in the rail of the theme in the document doc and returns it. */
export function settingsThemeRailElement(doc, { fill = "" } = {}) {
  return settingsThemeRailApply(doc.createElement("div"), { fill });
}

/** Sets the class and the attributes of settingsThemeRail on root, an element that the caller holds, and returns root. */
export function settingsThemeRailApply(root, { fill = "" } = {}) {
  root.className = "set-theme__rail";
  if (fill !== "") {
    root.style.setProperty("--set-theme__rail-fill", fill);
  } else {
    root.style.removeProperty("--set-theme__rail-fill");
  }
  return root;
}
// generated:end settingsThemeRail

// generated:begin settingsThemeCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of a card of a theme preview in the bg2 of its theme with its line2 edge, which holds the dot of the first card in the document doc and returns it. */
export function settingsThemeCardElement(doc, { fill = "", edge = "" } = {}) {
  return settingsThemeCardApply(doc.createElement("div"), { fill, edge });
}

/** Sets the class and the attributes of settingsThemeCard on root, an element that the caller holds, and returns root. */
export function settingsThemeCardApply(root, { fill = "", edge = "" } = {}) {
  root.className = "set-theme__card";
  if (fill !== "") {
    root.style.setProperty("--set-theme__card-fill", fill);
  } else {
    root.style.removeProperty("--set-theme__card-fill");
  }
  if (edge !== "") {
    root.style.setProperty("--set-theme__card-edge", edge);
  } else {
    root.style.removeProperty("--set-theme__card-edge");
  }
  return root;
}
// generated:end settingsThemeCard

// generated:begin settingsThemeDot by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the dot of the first card of a theme preview at its bottom end corner, in the rail of the theme in the document doc and returns it. */
export function settingsThemeDotElement(doc, { fill = "" } = {}) {
  return settingsThemeDotApply(doc.createElement("div"), { fill });
}

/** Sets the class and the attributes of settingsThemeDot on root, an element that the caller holds, and returns root. */
export function settingsThemeDotApply(root, { fill = "" } = {}) {
  root.className = "set-theme__dot";
  if (fill !== "") {
    root.style.setProperty("--set-theme__dot-fill", fill);
  } else {
    root.style.removeProperty("--set-theme__dot-fill");
  }
  return root;
}
// generated:end settingsThemeDot

// generated:begin settingsPluginRemoval by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the removal control of an installed plugin page, the button Remove… or, while the removal is asked, the buttons Cancel and Remove, u-4 apart on one line in the document doc and returns it. */
export function settingsPluginRemovalElement(doc) {
  return settingsPluginRemovalApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginRemoval on root, an element that the caller holds, and returns root. */
export function settingsPluginRemovalApply(root) {
  root.className = "set-removal";
  return root;
}
// generated:end settingsPluginRemoval

// generated:begin settingsPluginNeedName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the name of a required plugin in the row Requires, or the text None, at set-text-sm in the document doc, showing text. */
export function settingsPluginNeedNameElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-need__name";
  el.textContent = text;
  return el;
}
// generated:end settingsPluginNeedName

// generated:begin settingsPluginNeed by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of one required plugin of the row Requires, its name and after it its badge u-2 apart on one line in the document doc and returns it. */
export function settingsPluginNeedElement(doc) {
  return settingsPluginNeedApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginNeed on root, an element that the caller holds, and returns root. */
export function settingsPluginNeedApply(root) {
  root.className = "set-need";
  return root;
}
// generated:end settingsPluginNeed

// generated:begin settingsPluginNeeds by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the value of the row Requires of a plugin page before installation, each required plugin with its badge u-4 apart on one line that wraps, or the name None of a plugin without dependencies in the document doc and returns it. */
export function settingsPluginNeedsElement(doc) {
  return settingsPluginNeedsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginNeeds on root, an element that the caller holds, and returns root. */
export function settingsPluginNeedsApply(root) {
  root.className = "set-needs";
  return root;
}
// generated:end settingsPluginNeeds

// generated:begin settingsSetNew by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the line of the button New set under the set cards, which keeps the button at its own width at the start of the line in the document doc and returns it. */
export function settingsSetNewElement(doc) {
  return settingsSetNewApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetNew on root, an element that the caller holds, and returns root. */
export function settingsSetNewApply(root) {
  root.className = "sets__new";
  return root;
}
// generated:end settingsSetNew

// generated:begin settingsSetRowsCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of a run of miscellaneous rows on the Sets page, clipped in the card color and rail border in the document doc and returns it. */
export function settingsSetRowsCardElement(doc) {
  return settingsSetRowsCardApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetRowsCard on root, an element that the caller holds, and returns root. */
export function settingsSetRowsCardApply(root) {
  root.className = "set-set-rows";
  return root;
}
// generated:end settingsSetRowsCard
// generated:begin settingsSetList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the list of the sidebar sets of a page, the set cards, the editor of the edited set and the line of the button New set, u-4 apart in one column that fills the width of the page in the document doc and returns it. */
export function settingsSetListElement(doc) {
  return settingsSetListApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetList on root, an element that the caller holds, and returns root. */
export function settingsSetListApply(root) {
  root.className = "sets";
  return root;
}
// generated:end settingsSetList

// generated:begin settingsSetCard by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the card of one sidebar set (.set-row): its body and its actions set-card-gap apart, padded by set-card-pad-y and set-card-pad-x, in the rule edge of the set-card-r corner on the background color, the rail edge while the set is edited, a group named by the set, a group labelled by label in the document doc and returns it. */
export function settingsSetCardElement(doc, { name, label = "", on = false } = {}) {
  return settingsSetCardApply(doc.createElement("div"), { name, label, on });
}

/** Sets the class and the attributes of settingsSetCard on root, an element that the caller holds, and returns root. */
export function settingsSetCardApply(root, { name, label = "", on = false } = {}) {
  root.className = "set-set";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  root.classList.toggle("set-set--on", on);
  return root;
}
// generated:end settingsSetCard

// generated:begin settingsSetBody by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the body of a set card, its head over the line of its section chips, set-card-line-gap apart, which takes the rest of the card in the document doc and returns it. */
export function settingsSetBodyElement(doc) {
  return settingsSetBodyApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetBody on root, an element that the caller holds, and returns root. */
export function settingsSetBodyApply(root) {
  root.className = "set-set__body";
  return root;
}
// generated:end settingsSetBody

// generated:begin settingsSetHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the head of a set card, its name, its layout badge and its usage line set-card-name-gap apart on a line that wraps in the document doc and returns it. */
export function settingsSetHeadElement(doc) {
  return settingsSetHeadApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetHead on root, an element that the caller holds, and returns root. */
export function settingsSetHeadApply(root) {
  root.className = "set-set__head";
  return root;
}
// generated:end settingsSetHead

// generated:begin settingsSetTitle by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the name of a set on its card in fg at weight 600, broken anywhere in the document doc, showing text. */
export function settingsSetTitleElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-set__title";
  el.textContent = text;
  return el;
}
// generated:end settingsSetTitle

// generated:begin settingsSetActions by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the actions of a set card, its buttons or the confirmation of its removal, u-2 apart at its end in the document doc and returns it. */
export function settingsSetActionsElement(doc) {
  return settingsSetActionsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetActions on root, an element that the caller holds, and returns root. */
export function settingsSetActionsApply(root) {
  root.className = "set-set__actions";
  return root;
}
// generated:end settingsSetActions

// generated:begin settingsSetConfirm by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the confirmation of the removal of a set, its line and the buttons Cancel and Delete u-4 apart in the document doc and returns it. */
export function settingsSetConfirmElement(doc) {
  return settingsSetConfirmApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetConfirm on root, an element that the caller holds, and returns root. */
export function settingsSetConfirmApply(root) {
  root.className = "set-confirm";
  return root;
}
// generated:end settingsSetConfirm

// generated:begin settingsSetEditor by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the editor of the edited set (.set-edit): its lines u-4 apart in a box padded by u-6 in the rail edge of the small corner of the theme on the card color in the document doc and returns it. */
export function settingsSetEditorElement(doc) {
  return settingsSetEditorApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetEditor on root, an element that the caller holds, and returns root. */
export function settingsSetEditorApply(root) {
  root.className = "set-edit";
  return root;
}
// generated:end settingsSetEditor

// generated:begin settingsSetEditorLine by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of one line of the set editor, its label column and its value column u-6 apart in the document doc and returns it. */
export function settingsSetEditorLineElement(doc) {
  return settingsSetEditorLineApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetEditorLine on root, an element that the caller holds, and returns root. */
export function settingsSetEditorLineApply(root) {
  root.className = "set-edit__line";
  return root;
}
// generated:end settingsSetEditorLine

// generated:begin settingsSetEditorLabel by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the label column of a line of the set editor, set-label-w wide in the document doc and returns it. */
export function settingsSetEditorLabelElement(doc) {
  return settingsSetEditorLabelApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetEditorLabel on root, an element that the caller holds, and returns root. */
export function settingsSetEditorLabelApply(root) {
  root.className = "set-edit__label";
  return root;
}
// generated:end settingsSetEditorLabel

// generated:begin settingsSetEditorValue by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the value column of a line of the set editor, which takes the rest of the line in the document doc and returns it. */
export function settingsSetEditorValueElement(doc) {
  return settingsSetEditorValueApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetEditorValue on root, an element that the caller holds, and returns root. */
export function settingsSetEditorValueApply(root) {
  root.className = "set-edit__value";
  return root;
}
// generated:end settingsSetEditorValue

// generated:begin settingsSetEditorSections by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the sections of the set editor, its chips or the line No sections yet over the select Add section…, u-2 apart in the document doc and returns it. */
export function settingsSetEditorSectionsElement(doc) {
  return settingsSetEditorSectionsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSetEditorSections on root, an element that the caller holds, and returns root. */
export function settingsSetEditorSectionsApply(root) {
  root.className = "set-secs";
  return root;
}
// generated:end settingsSetEditorSections

// generated:begin settingsSetEditorName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the name of a line of the set editor (.lab) in fg at the caption size and the row name weight in the document doc, showing text. */
export function settingsSetEditorNameElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "lab";
  el.textContent = text;
  return el;
}
// generated:end settingsSetEditorName

// generated:begin settingsAccount by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of one account of a plugin (.set-account), a group of its lines u-4 apart: its head, its captions, its error, its usage and its buttons, a group labelled by label in the document doc and returns it. */
export function settingsAccountElement(doc, { name, label = "" } = {}) {
  return settingsAccountApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of settingsAccount on root, an element that the caller holds, and returns root. */
export function settingsAccountApply(root, { name, label = "" } = {}) {
  root.className = "set-account";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end settingsAccount

// generated:begin settingsAccountHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the head of an account, its identifier, its kind value and its login badge u-2 apart on a line that wraps in the document doc and returns it. */
export function settingsAccountHeadElement(doc) {
  return settingsAccountHeadApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsAccountHead on root, an element that the caller holds, and returns root. */
export function settingsAccountHeadApply(root) {
  root.className = "set-account__head";
  return root;
}
// generated:end settingsAccountHead

// generated:begin settingsAccountName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the identifier of an account in the UI mono font at set-text in fg in the document doc, showing text. */
export function settingsAccountNameElement(doc, { text } = {}) {
  const el = doc.createElement("span");
  el.className = "set-account__name";
  el.textContent = text;
  return el;
}
// generated:end settingsAccountName

// generated:begin settingsAccountKind by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the kind value of an account in the UI mono font at set-text-help in fg3, set-account-kind-w wide, with the label of the kind as its tooltip in the document doc, showing text, exposed as the element name. */
export function settingsAccountKindElement(doc, { name, text, tip } = {}) {
  const el = doc.createElement("span");
  el.className = "set-account__kind";
  el.dataset.expose = name;
  el.title = tip;
  el.textContent = text;
  return el;
}
// generated:end settingsAccountKind

// generated:begin settingsAccountButtons by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the buttons of an account u-2 apart on a line that wraps in the document doc and returns it. */
export function settingsAccountButtonsElement(doc) {
  return settingsAccountButtonsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsAccountButtons on root, an element that the caller holds, and returns root. */
export function settingsAccountButtonsApply(root) {
  root.className = "set-account__buttons";
  return root;
}
// generated:end settingsAccountButtons

// generated:begin settingsAccountNew by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the form of a new account (.acct-add): the identifier field, the kind select and the button Add u-4 apart, at the start of the column in the document doc and returns it. */
export function settingsAccountNewElement(doc) {
  return settingsAccountNewApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsAccountNew on root, an element that the caller holds, and returns root. */
export function settingsAccountNewApply(root) {
  root.className = "set-account-new";
  return root;
}
// generated:end settingsAccountNew

// generated:begin settingsAccountKindBox by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the box of the kind select of a new account, set-account-kind-w wide in the document doc and returns it. */
export function settingsAccountKindBoxElement(doc) {
  return settingsAccountKindBoxApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsAccountKindBox on root, an element that the caller holds, and returns root. */
export function settingsAccountKindBoxApply(root) {
  root.className = "set-account-new__kind";
  return root;
}
// generated:end settingsAccountKindBox

// generated:begin settingsAccountKey by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the key of an account of a custom provider: its masked field, which fills the line, and its buttons Set and Clear u-4 apart, centred on one line in the document doc and returns it. */
export function settingsAccountKeyElement(doc) {
  return settingsAccountKeyApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsAccountKey on root, an element that the caller holds, and returns root. */
export function settingsAccountKeyApply(root) {
  root.className = "set-account-key";
  return root;
}
// generated:end settingsAccountKey

// generated:begin settingsAccountModels by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the model mapping of an account of a custom provider, one column of its rows and the add model button u-2 apart, at the start of the column in the document doc and returns it. */
export function settingsAccountModelsElement(doc) {
  return settingsAccountModelsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsAccountModels on root, an element that the caller holds, and returns root. */
export function settingsAccountModelsApply(root) {
  root.className = "set-account-models";
  return root;
}
// generated:end settingsAccountModels

// generated:begin settingsAccountModel by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of one row of the model mapping of an account (.set-account-model): its alias select or field in settingsAccountKindBox, its model field, which fills the line, and its remove button u-2 apart, centred on one line, named by its element and its row number, a group labelled by label in the document doc and returns it. */
export function settingsAccountModelElement(doc, { name, label = "" } = {}) {
  return settingsAccountModelApply(doc.createElement("div"), { name, label });
}

/** Sets the class and the attributes of settingsAccountModel on root, an element that the caller holds, and returns root. */
export function settingsAccountModelApply(root, { name, label = "" } = {}) {
  root.className = "set-account-model";
  if (name !== undefined) root.dataset.expose = name;
  root.setAttribute("role", "group");
  if (label !== "") root.setAttribute("aria-label", label);
  return root;
}
// generated:end settingsAccountModel

// generated:begin settingsPluginActions by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the actions of a plugin row, its buttons and its switch in one line at the start of the action column of the row, set-control-w wide in the document doc and returns it. */
export function settingsPluginActionsElement(doc) {
  return settingsPluginActionsApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginActions on root, an element that the caller holds, and returns root. */
export function settingsPluginActionsApply(root) {
  root.className = "set-plugin-row__actions";
  return root;
}
// generated:end settingsPluginActions

// generated:begin settingsAccountList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the list of the account rows of a plugin, or of one row for each plugin of the agent page, one column that fills the width of its section in the document doc and returns it. */
export function settingsAccountListElement(doc) {
  return settingsAccountListApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsAccountList on root, an element that the caller holds, and returns root. */
export function settingsAccountListApply(root) {
  root.className = "set-accounts-list";
  return root;
}
// generated:end settingsAccountList

// generated:begin settingsPluginList by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the list of the plugin rows of Installed and of a search result, one column of rows that fills the width of its box in the document doc and returns it. */
export function settingsPluginListElement(doc) {
  return settingsPluginListApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginList on root, an element that the caller holds, and returns root. */
export function settingsPluginListApply(root) {
  root.className = "set-plugin-list";
  return root;
}
// generated:end settingsPluginList
// generated:begin settingsPluginRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of one row of the plugin pages (.c-row of a plugin): a plugin row of Installed, the core update row, the row of an outdated sidecar, a row of Browse or the first row of a plugin page before install, a group named label of its lead and its actions, set-plugin-row-gap apart, padded by set-plugin-row-pad-y and set-plugin-row-pad-x; the caller gives it its element name, a group named label, in the document doc and returns it. */
export function settingsPluginRowElement(doc, { lead = [], children = [], label = "" } = {}) {
  return settingsPluginRowApply(doc.createElement("div"), { lead, children, label });
}

/** Sets the class and the attributes of settingsPluginRow on root, an element that the caller holds, and returns root. */
export function settingsPluginRowApply(root, { lead = [], children = [], label = "" } = {}) {
  root.className = "set-plugin-row";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  const doc = root.ownerDocument;
  const leadEl = doc.createElement("div");
  leadEl.className = "set-plugin-row__lead";
  leadEl.append(...lead);
  root.append(leadEl, ...children);
  return root;
}
// generated:end settingsPluginRow
// generated:begin settingsPluginName by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the name of a catalog plugin in its row of Browse (.bl-n), a button of no frame at set-text in weight-strong in fg that opens the page of the plugin in the document doc, showing label, exposed as the element name. */
export function settingsPluginNameElement(doc, { name, label, item = "" } = {}) {
  const el = doc.createElement("button");
  el.className = "set-button--name";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  const labelEl = doc.createElement("span");
  labelEl.className = "set-button--name__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end settingsPluginName
// generated:begin settingsPluginPreviewRow by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the first row of a plugin page before install (.c-row of pluginPreviewC): a group named label of its lead, the Mark and the head set-lead-gap apart, and its install button, set-plugin-row-gap apart, padded by set-plugin-row-pad-y and set-plugin-row-pad-x, a group named label, in the document doc and returns it. */
export function settingsPluginPreviewRowElement(doc, { lead = [], children = [], label = "" } = {}) {
  return settingsPluginPreviewRowApply(doc.createElement("div"), { lead, children, label });
}

/** Sets the class and the attributes of settingsPluginPreviewRow on root, an element that the caller holds, and returns root. */
export function settingsPluginPreviewRowApply(root, { lead = [], children = [], label = "" } = {}) {
  root.className = "set-plugin-preview";
  if (label !== "") {
    root.setAttribute("role", "group");
    root.setAttribute("aria-label", label);
  }
  const doc = root.ownerDocument;
  const leadEl = doc.createElement("div");
  leadEl.className = "set-plugin-preview__lead";
  leadEl.append(...lead);
  root.append(leadEl, ...children);
  return root;
}
// generated:end settingsPluginPreviewRow

// generated:begin settingsPluginOperation by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the wrapped operation caption of a plugin row in muted help size in the document doc, showing text. */
export function settingsPluginOperationElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-plugin-row__operation";
  el.textContent = text;
  return el;
}
// generated:end settingsPluginOperation
// generated:begin settingsPluginMeta by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the meta line of a plugin row, its category, its package or key and its version in the mono font on one line that the row cuts with an ellipsis in the document doc, showing text. */
export function settingsPluginMetaElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-plugin-meta";
  el.textContent = text;
  return el;
}
// generated:end settingsPluginMeta

// generated:begin settingsPluginAbout by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the description of a plugin in a row of Browse, one line at set-text-help in the muted color, which ends with an ellipsis in the document doc, showing text. */
export function settingsPluginAboutElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-plugin-about";
  el.textContent = text;
  return el;
}
// generated:end settingsPluginAbout

// generated:begin settingsMenuLabel by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the label of a group of the settings menu (the settings, plugins, and plugins-with-settings group names) in the document doc, showing text. */
export function settingsMenuLabelElement(doc, { text } = {}) {
  const el = doc.createElement("p");
  el.className = "set-menu__label";
  el.textContent = text;
  return el;
}
// generated:end settingsMenuLabel

/**
 * Page head: the back link and the title with its description at the left, and the scope control and the folder caption at the right.
 * back is a button or null; folder is the path of the project, or null when the page shows no folder (docs/spec/settings.md#page-head).
 */
export function pageHead({ back = null, title, description, descriptionExpose = null, scope = null, folder = null }) {
  const head = settingsPageHeadElement(document);
  const text = element("div", "set-head__text");
  if (back !== null) text.append(back);
  // The title is the heading core.settings-tab.title (docs/spec/settings.md#page-head).
  text.append(settingsPageTitleElement(document, { name: "core.settings-tab.title", text: title }));
  // default: a head without a description, such as the page of a plugin without one, draws no description line.
  // The description is one paragraph, settingsPageDescription of the spec; on a plugin page it is the element descriptionExpose
  // (docs/spec/settings.md#page-head).
  if (description) text.append(settingsPageDescriptionElement(document, { name: descriptionExpose, text: description }));
  const side = settingsHeadScopeElement(document);
  if (scope !== null) side.append(scope);
  if (folder !== null) side.append(settingsHeadFolderElement(document, { name: "core.settings-tab.folder", text: folder }));
  head.append(text, side);
  return head;
}

/** The menu: its search field and its groups in order (docs/spec/settings.md#menu). */
export function menu(search, groups) {
  const nav = settingsMenuElement(document);
  nav.setAttribute("aria-label", "설정 메뉴");
  nav.append(search, ...groups.flat());
  return nav;
}

/** A menu group: its label, settingsMenuLabel of the spec, and its items, which stand in the column of the menu. */
export function menuGroup(label, items) {
  return [settingsMenuLabelElement(document, { text: label }), ...items];
}

/**
 * A menu item, settingsMenuItem of the spec: its declared icon before its label, and the trailing elements at its end. selected marks
 * the item that the tab shows; its press runs command with params.
 */
export function navButton({ label, iconName, expose, command, params = {}, key, selected, trailing = [] }) {
  const item = settingsMenuItemElement(document, { name: expose, label, icon: iconName, selected, end: trailing });
  item.dataset.key = key;
  mark(item, command, params);
  return item;
}

// generated:begin settingsBackLink by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the back link above the title of a plugin page, the arrow and the name of the page it returns to in the accent, underlined under the pointer (.vs-link, .bl-back) in the document doc, showing label, exposed as the element name. */
export function settingsBackLinkElement(doc, { name, label, item = "", icon = "settings-left" } = {}) {
  const el = doc.createElement("button");
  el.className = "set-back";
  el.type = "button";
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.insertAdjacentHTML("beforeend", designIcon(icon, "design"));
  const labelEl = doc.createElement("span");
  labelEl.className = "set-back__label";
  labelEl.textContent = label;
  el.append(labelEl);
  return el;
}
// generated:end settingsBackLink
// generated:begin settingsMenu by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the nav of the side menu of the settings tab (.c-nav): the search field on top, then the label and the items of each group, in one column that scrolls in the document doc and returns it. */
export function settingsMenuElement(doc) {
  return settingsMenuApply(doc.createElement("nav"));
}

/** Sets the class and the attributes of settingsMenu on root, an element that the caller holds, and returns root. */
export function settingsMenuApply(root) {
  root.className = "set-menu";
  return root;
}
// generated:end settingsMenu
// generated:begin settingsMenuItem by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates one item of the settings menu (.c-nav-i): its icon, its page name and its end, a badge, a count or a dot; on bg4 in fg under the pointer and bold in fg on acc-soft while it is the shown page in the document doc, showing label, exposed as the element name. */
export function settingsMenuItemElement(doc, { name, label, item = "", icon, selected = false, end = [] } = {}) {
  const el = doc.createElement("button");
  el.className = "set-menu-item";
  el.type = "button";
  el.dataset.on = String(selected);
  el.dataset.expose = name;
  if (item !== "") el.dataset.key = item;
  el.insertAdjacentHTML("beforeend", designIcon(icon, "design"));
  const labelEl = doc.createElement("span");
  labelEl.className = "set-menu-item__label";
  labelEl.textContent = label;
  el.append(labelEl);
  const endEl = doc.createElement("span");
  endEl.className = "set-menu-item__end";
  endEl.append(...end);
  el.append(endEl);
  return el;
}
// generated:end settingsMenuItem

/** The foot: the line of saving, the ok icon of the design and its text, and the undo toast when one is shown (docs/spec/settings.md#saving-and-undo). */
export function foot(saved, toast = null) {
  // The foot, its line, the ok mark and the text are settingsFoot, settingsFootLine, settingsFootOk and settingsFootSaved of the spec.
  const el = settingsFootElement(document);
  const line = settingsFootLineElement(document);
  line.append(settingsFootOkElement(document, { icon: "badge-ok" }), settingsFootSavedElement(document, { text: saved }));
  el.append(line);
  if (toast !== null) el.append(toast);
  return el;
}

/** The pane: the page or the search result, which the tab scrolls back to the top when scrollKey changes. */
export function pane(scrollKey, children) {
  const el = settingsBodyElement(document);
  el.dataset.expose = "core.settings-tab.pane";
  el.dataset.scrollKey = scrollKey;
  el.append(...children);
  return el;
}

/** The main column: the page head when the search is not shown, the pane and the foot (docs/spec/settings.md#page-head). */
export function mainColumn(head, pane, foot) {
  const main = settingsMainElement(document);
  if (head !== null) main.append(head);
  main.append(pane, foot);
  return main;
}

// generated:begin settingsPluginHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the head of a plugin row (.c-lab-row): the name line, the meta line and the line of its operation, one under the other in the room beside the Mark in the document doc and returns it. */
export function settingsPluginHeadElement(doc) {
  return settingsPluginHeadApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginHead on root, an element that the caller holds, and returns root. */
export function settingsPluginHeadApply(root) {
  root.className = "set-plugin-row__head";
  return root;
}
// generated:end settingsPluginHead
// generated:begin settingsPluginLab by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the name line of a plugin row (.c-lab): the name and the badges on lines that wrap in the document doc and returns it. */
export function settingsPluginLabElement(doc) {
  return settingsPluginLabApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsPluginLab on root, an element that the caller holds, and returns root. */
export function settingsPluginLabApply(root) {
  root.className = "set-plugin-row__lab";
  return root;
}
// generated:end settingsPluginLab
// generated:begin settingsSurface by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the surface of the form components in a document of its own, such as a view: a column of the text color, font, size and line height of the settings tab, the container of its rows, in border boxes and whole words in the document doc and returns it. */
export function settingsSurfaceElement(doc) {
  return settingsSurfaceApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsSurface on root, an element that the caller holds, and returns root. */
export function settingsSurfaceApply(root) {
  root.className = "set-surface";
  return root;
}
// generated:end settingsSurface
// generated:begin settingsMain by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the main column beside the menu of the settings tab (.c-main): the page head, the pane and the foot, one under the other in the room beside the menu and the height of the tab in the document doc and returns it. */
export function settingsMainElement(doc) {
  return settingsMainApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsMain on root, an element that the caller holds, and returns root. */
export function settingsMainApply(root) {
  root.className = "set-main";
  return root;
}
// generated:end settingsMain
// generated:begin settingsBody by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the pane of the settings tab (.c-scroll): the sections of the page or the search result in one column that takes the room between the head and the foot and scrolls them in the document doc and returns it. */
export function settingsBodyElement(doc) {
  return settingsBodyApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBody on root, an element that the caller holds, and returns root. */
export function settingsBodyApply(root) {
  root.className = "set-pane";
  return root;
}
// generated:end settingsBody

// generated:begin settingsMenuDot by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the ok dot at the end of a menu item of an enabled plugin in the document doc, exposed as the element name of the item item and labelled by label. */
export function settingsMenuDotElement(doc, { name, label, item } = {}) {
  const el = doc.createElement("span");
  el.className = "set-dot";
  el.setAttribute("role", "img");
  el.dataset.expose = name;
  el.dataset.key = item;
  el.setAttribute("aria-label", label);
  el.title = label;
  return el;
}
// generated:end settingsMenuDot
// generated:begin settingsPageHead by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the header of the page head: title block (back link, title, description) and the side block (scope control or badge, folder caption), ruled below in the document doc and returns it. */
export function settingsPageHeadElement(doc) {
  return settingsPageHeadApply(doc.createElement("header"));
}

/** Sets the class and the attributes of settingsPageHead on root, an element that the caller holds, and returns root. */
export function settingsPageHeadApply(root) {
  root.className = "set-head";
  return root;
}
// generated:end settingsPageHead

// generated:begin settingsBrowseColumn by scripts/generate-components.mjs from docs/spec/components/settings.json; edit the spec, not this block
/** Creates the div of the column of the page Browse of the plugin settings: its head, the list of the shown plugins and the row that shows more, u-6 apart across the width of the pane in the document doc and returns it. */
export function settingsBrowseColumnElement(doc) {
  return settingsBrowseColumnApply(doc.createElement("div"));
}

/** Sets the class and the attributes of settingsBrowseColumn on root, an element that the caller holds, and returns root. */
export function settingsBrowseColumnApply(root) {
  root.className = "set-browse-column";
  return root;
}
// generated:end settingsBrowseColumn
