// The component set of the settings tab (docs/spec/settings.md#controls). Each component is built once from the markup and the CSS of the
// settings design (settings-36, section 폼 컴포넌트) on the tokens of workbench.json; it carries its element name and runs its declared
// command through the shared binder (commands.js). The pages and the renderer of declared pages draw only these components.
import { isSettingAddress } from "@soksak/plugin-api";
import { CHROME } from "./chrome-metrics.js";
import { mark } from "./commands.js";
import { designIcon } from "./icons.js";
import { hideTabError, showTabError } from "./settings-errors.js";
import shortcutTable from "./shortcuts.json" with { type: "json" };

/** Creates an element with a class and a text. */
function element(tag, className, text = null) {
  const el = document.createElement(tag);
  el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

const BUTTON_VARIANTS = ["primary", "secondary", "ghost", "danger"];
const BUTTON_SIZES = ["md", "sm"];
const TONES = ["ok", "warn", "err", "acc", "neutral"];

/**
 * Button: a variant (primary, secondary, ghost or danger), a size (md 28 or sm 24), an optional declared icon before the label, and an
 * icon-only form that keeps its label as its name and title. Its press runs command with params.
 */
export function button({ label, variant = "secondary", size = "md", icon = null, iconOnly = false, disabled = false, command, params = {},
  expose = "core.settings-tab.button", key = null, title = null }) {
  if (!BUTTON_VARIANTS.includes(variant)) throw new Error(`button variant ${variant} is not one of ${BUTTON_VARIANTS.join(", ")}`);
  if (!BUTTON_SIZES.includes(size)) throw new Error(`button size ${size} is not one of ${BUTTON_SIZES.join(", ")}`);
  if (iconOnly && icon === null) throw new Error(`the icon-only button ${label} names no icon`);
  const el = element("button", "set-btn");
  el.type = "button";
  el.dataset.expose = expose;
  el.dataset.variant = variant;
  if (size === "sm") el.classList.add("set-btn--sm");
  if (key !== null) el.dataset.key = key;
  if (icon !== null) el.insertAdjacentHTML("afterbegin", designIcon(icon));
  if (iconOnly) {
    el.classList.add("set-btn--icon");
    el.setAttribute("aria-label", label);
    el.title = label;
  } else {
    el.append(label);
    if (title !== null) el.title = title;
  }
  el.disabled = disabled;
  mark(el, command, params);
  return el;
}

/** Toggle: the switch of the design. Its press runs command with the other state as value (`core.settings.change {key, value, scope}`). */
export function toggle({ key, now, label, disabled = false, command = "core.settings.change", params = null, scope = "common", valueName = "value",
  expose = "core.settings-tab.set" }) {
  if (typeof now !== "boolean") throw new Error(`the switch ${key} shows ${String(now)}, which is not a boolean`);
  const el = element("button", "set-toggle");
  el.type = "button";
  el.setAttribute("role", "switch");
  el.setAttribute("aria-checked", String(now));
  el.setAttribute("aria-label", label);
  el.dataset.expose = expose;
  el.dataset.set = key;
  el.disabled = disabled;
  mark(el, command, { ...(params ?? { key, scope }), [valueName]: !now });
  return el;
}

/** Segmented: two or three segments in one box of the field height. A segment runs command with its value. */
export function segmented({ key, options, now, icons = {}, disabled = false, command = "core.settings.change", scope = "common" }) {
  if (options.length < 2 || options.length > 3) throw new Error(`Segmented takes 2 or 3 values, and ${key} has ${options.length}`);
  if (!options.some(([value]) => value === now)) throw new Error(`settings choice ${String(now)} of ${key} is not declared`);
  const box = element("span", "set-segmented");
  box.setAttribute("role", "group");
  box.dataset.expose = "core.settings-tab.segmented";
  box.dataset.key = key;
  for (const [value, label] of options) {
    const pressed = value === now;
    const el = element("button", "set-segmented__b");
    el.type = "button";
    el.dataset.expose = "core.settings-tab.choice";
    el.dataset.key = key;
    el.dataset.on = String(pressed);
    el.setAttribute("aria-pressed", String(pressed));
    if (Object.hasOwn(icons, value)) el.insertAdjacentHTML("afterbegin", designIcon(icons[value]));
    el.append(label);
    el.disabled = disabled;
    mark(el, command, { key, value, scope });
    box.append(el);
  }
  return box;
}

/** Badge: a tone (ok, warn, err, acc or neutral) and an optional declared icon before the text. */
export function badge({ text, tone = "neutral", icon = null, title = null, expose = "core.settings-tab.badge", key = null }) {
  if (!TONES.includes(tone)) throw new Error(`badge tone ${tone} is not one of ${TONES.join(", ")}`);
  const el = element("span", "set-badge", text);
  el.dataset.tone = tone;
  el.dataset.expose = expose;
  if (icon !== null) el.insertAdjacentHTML("afterbegin", designIcon(icon));
  if (key !== null) el.dataset.key = key;
  if (title !== null) el.title = title;
  return el;
}

/**
 * Chip: a text, an optional remove button × (`remove`, the command and the params that remove the chip) and the missing form of a
 * section whose plugin is not loaded, which is dashed and struck through with its reason as the title (docs/spec/plugins.md#missing-plugins).
 */
export function chip({ text, remove = null, missing = null, key = null, expose = "core.settings-tab.value-chip" }) {
  const el = element("span", "set-chip", text);
  el.dataset.expose = expose;
  if (key !== null) el.dataset.key = key;
  if (missing !== null) {
    el.classList.add("set-chip--missing");
    el.title = missing;
  }
  if (remove !== null) {
    el.classList.add("set-chip--rm");
    const x = element("button", "set-chip__x");
    x.type = "button";
    x.setAttribute("aria-label", `${text} 빼기`);
    x.title = `${text} 빼기`;
    x.dataset.expose = "core.settings-tab.row-act";
    if (key !== null) x.dataset.key = key;
    x.insertAdjacentHTML("afterbegin", designIcon("settings-close"));
    mark(x, remove.command, remove.params);
    el.append(x);
  }
  return el;
}

/** The window of the component, which places a list beside its control. */
const viewOf = (el) => el.ownerDocument.defaultView;

/**
 * Select: the value and the chevron in one box, and the list of its options under the box, or over it when no room is below
 * (docs/spec/settings.md#controls). ↑ and ↓ move the highlight, Enter chooses, Escape closes and Tab leaves; only a choice runs a command.
 * An option is [value, label] or [value, label, hint]; its press runs command with the value as valueName.
 */
export function select({ key, options, now, label = null, disabled = false, command = "core.settings.change", params = null, scope = "common",
  valueName = "value", expose = "core.settings-tab.choice" }) {
  const chosen = options.find(([value]) => value === now);
  if (!chosen) throw new Error(`settings choice ${String(now)} of ${key} is not declared`);
  const wrap = element("div", "set-select-w");
  const box = element("button", "set-select");
  box.type = "button";
  box.dataset.expose = expose;
  box.dataset.set = key;
  box.value = String(now);
  box.dataset.options = JSON.stringify(options.map(([value]) => String(value)));
  box.setAttribute("aria-haspopup", "listbox");
  box.setAttribute("aria-expanded", "false");
  if (label !== null) box.setAttribute("aria-label", label);
  box.disabled = disabled;
  const shown = element("span", "set-select__v", chosen[1]);
  shown.dataset.expose = "core.settings-tab.select-value";
  shown.dataset.key = key;
  box.append(shown);
  box.insertAdjacentHTML("beforeend", designIcon("settings-down"));
  wrap.append(box);
  let list = null;
  let at = 0;
  const view = () => viewOf(wrap);
  const close = () => {
    if (list === null) return;
    list.remove();
    list = null;
    box.setAttribute("aria-expanded", "false");
    view().removeEventListener("mousedown", outside, true);
    view().removeEventListener("click", afterChoice);
  };
  const outside = (e) => { if (!wrap.contains(e.target)) close(); };
  // The list closes after the delegated command of the option ran: the window hears the click after the root of the tab.
  const afterChoice = (e) => { if (list !== null && list.contains(e.target)) { close(); box.focus(); } };
  const highlight = (index) => {
    at = index;
    [...list.children].forEach((item, i) => item.classList.toggle("set-opt--hi", i === index));
    list.children[index].scrollIntoView({ block: "nearest" });
  };
  const open = () => {
    const r = box.getBoundingClientRect();
    const gap = parseFloat(CHROME["set-pop-gap"]);
    const edge = parseFloat(CHROME["set-pop-edge"]);
    list = element("div", "set-pop");
    list.setAttribute("role", "listbox");
    list.style.left = `${r.left}px`;
    list.style.top = `${r.bottom + gap}px`;
    list.style.minWidth = `${r.width}px`;
    for (const [value, text, hint] of options) {
      const item = element("div", "set-opt");
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", String(value === now));
      item.dataset.expose = expose;
      item.dataset.set = key;
      const check = element("span", "set-opt__check");
      if (value === now) check.innerHTML = designIcon("settings-check");
      item.append(check, element("span", "", text));
      if (hint !== undefined) item.append(element("span", "set-opt__hint", hint));
      // The press keeps the focus on the box, so ↑, ↓, Enter and Escape stay with it.
      item.addEventListener("mousedown", (e) => e.preventDefault());
      item.addEventListener("mousemove", () => highlight([...list.children].indexOf(item)));
      mark(item, command, { ...(params ?? { key, scope }), [valueName]: value });
      list.append(item);
    }
    wrap.append(list);
    const placed = list.getBoundingClientRect();
    if (placed.bottom > view().innerHeight - edge) list.style.top = `${Math.max(edge, r.top - gap - placed.height)}px`;
    box.setAttribute("aria-expanded", "true");
    highlight(Math.max(0, options.findIndex(([value]) => value === now)));
    view().addEventListener("mousedown", outside, true);
    view().addEventListener("click", afterChoice);
  };
  box.addEventListener("click", () => (list === null ? open() : close()));
  box.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (list === null) open();
      else highlight((at + (e.key === "ArrowDown" ? 1 : -1) + options.length) % options.length);
    } else if ((e.key === "Enter" || e.key === " ") && list !== null) {
      e.preventDefault();
      list.children[at].click();
    } else if (e.key === "Escape" && list !== null) {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "Tab") close();
  });
  return wrap;
}

/** The error line of a field, under the field. Its text goes through the error display path of the tab (settings-errors.js). */
function helpLine(key) {
  const line = element("div", "set-help set-help--err");
  line.setAttribute("role", "alert");
  line.dataset.expose = "core.settings-tab.text-error";
  line.dataset.key = key;
  return line;
}

const ADDRESS_ERROR = "http:// 또는 https:// 로 시작";

/**
 * Text: one line that stores its value on Enter and on blur. An `address` is empty or an http or https address; an invalid value shows its
 * error line under the field, keeps the typed text and runs no command (docs/spec/settings.md#dependency-and-validation-rules).
 */
export function text({ key, now = "", kind = "text", placeholder = null, maxLength = null, mono = kind === "address", label = null, disabled = false,
  command = "core.settings.change", params = null, scope = "common", valueName = "value", expose = "core.settings-tab.text", error = null }) {
  if (kind !== "text" && kind !== "address") throw new Error(`text kind ${kind} of ${key} is not text or address`);
  const wrap = element("div", "set-text-w");
  const input = element("input", `set-input${mono ? " set-input--mono" : ""}`);
  input.type = "text";
  input.value = now;
  input.spellcheck = false;
  input.autocomplete = "off";
  if (placeholder !== null) input.placeholder = placeholder;
  if (maxLength !== null) input.maxLength = maxLength;
  if (label !== null) input.setAttribute("aria-label", label);
  input.disabled = disabled;
  input.dataset.set = key;
  input.dataset.expose = expose;
  mark(input, command, params ?? { key, scope }, valueName);
  const line = helpLine(key);
  const where = `settings ${key}`;
  const show = (message) => {
    input.classList.toggle("set-input--invalid", message !== null);
    input.setAttribute("aria-invalid", String(message !== null));
    line.replaceChildren();
    if (message === null) return hideTabError(where);
    line.insertAdjacentHTML("afterbegin", designIcon("badge-warn"));
    line.append(message);
    showTabError(where, message);
  };
  const check = () => {
    const message = error ?? (kind === "address" && !isSettingAddress(input.value) ? ADDRESS_ERROR : null);
    show(message);
    return message === null;
  };
  // An invalid value stops its change before the delegated root of the tab, so the stored value stays.
  input.addEventListener("change", (e) => { if (!check()) e.stopPropagation(); });
  input.addEventListener("input", () => { if (kind === "address") check(); });
  wrap.append(input, line);
  if (error !== null) show(error);
  else if (kind === "address" && !isSettingAddress(now)) show(ADDRESS_ERROR);
  return wrap;
}

/** The integer that an entry means: the typed value moved to the nearest step inside the range. */
const clamp = (raw, min, max, step) => Math.min(max, Math.max(min, Math.round((Number(raw) || min) / step) * step));

/** Number: the stepper − value unit + of an integer range (docs/spec/settings.md#controls). A step and an entry run command with the value. */
export function number({ key, now, min, max, step = 1, unit = "", label = "", disabled = false, command = "core.settings.change", scope = "common" }) {
  if (!Number.isInteger(now) || now < min || now > max) throw new Error(`the number ${key} shows ${String(now)}, which is not an integer from ${min} to ${max}`);
  const wrap = element("span", `set-stepper${disabled ? " set-stepper--disabled" : ""}`);
  wrap.dataset.expose = "core.settings-tab.stepper";
  wrap.dataset.key = key;
  const stepButton = (sign, title) => {
    const el = element("button", "set-step", sign < 0 ? "−" : "+");
    el.type = "button";
    el.dataset.expose = "core.settings-tab.step";
    el.dataset.key = key;
    el.setAttribute("aria-label", `${label} ${title}`.trim());
    el.title = title;
    el.disabled = disabled || (sign < 0 ? now <= min : now >= max);
    mark(el, command, { key, value: now + sign * step, scope });
    return el;
  };
  const input = element("input", "set-num");
  input.type = "number";
  Object.assign(input, { min: String(min), max: String(max), step: String(step), value: String(now), disabled });
  input.setAttribute("aria-label", label);
  input.dataset.expose = "core.settings-tab.number-value";
  input.dataset.set = key;
  mark(input, command, { key, scope });
  // The entry moves to the range before the delegated root reads it.
  input.addEventListener("change", () => { input.value = String(clamp(input.value, min, max, step)); });
  wrap.append(stepButton(-1, "줄이기"), input);
  if (unit !== "") wrap.append(element("span", "set-unit-in", unit));
  wrap.append(stepButton(1, "늘리기"));
  return wrap;
}

/**
 * Slider: the range and the value box with its unit (docs/spec/settings.md#controls). The box follows the drag without a command, and the
 * command runs once at the release; an entry in the box runs it with the value moved into the range.
 */
export function slider({ key, now, min, max, step, unit, label = "", disabled = false, command = "core.settings.change", scope = "common" }) {
  if (!(min < max)) throw new Error(`the slider ${key} has min ${min}, which is not below max ${max}`);
  const wrap = element("div", "set-slider");
  const range = element("input", "set-range");
  range.type = "range";
  Object.assign(range, { min: String(min), max: String(max), step: String(step), value: String(now), disabled });
  range.setAttribute("aria-label", label);
  range.dataset.expose = "core.settings-tab.set";
  range.dataset.set = key;
  mark(range, command, { key, scope });
  const box = element("input", "set-input set-num-box");
  box.type = "number";
  Object.assign(box, { min: String(min), max: String(max), step: String(step), value: String(now), disabled });
  box.setAttribute("aria-label", `${label} 값`.trim());
  box.dataset.expose = "core.settings-tab.number-value";
  box.dataset.set = key;
  mark(box, command, { key, scope });
  const fill = () => range.style.setProperty("--fill-to", `${((Number(range.value) - min) / (max - min)) * 100}%`);
  fill();
  range.addEventListener("input", () => { box.value = range.value; fill(); });
  box.addEventListener("change", () => { box.value = String(clamp(box.value, min, max, step)); range.value = box.value; fill(); });
  const boxWrap = element("div", "set-num-w");
  boxWrap.append(box, element("span", "set-unit", unit));
  wrap.append(range, boxWrap);
  return wrap;
}

// The macOS symbols of the modifiers in their display order, and of the named keys of shortcuts.json. The key text is a fixed table of the
// keys that shortcuts.json uses; a key outside it is an error.
const MODIFIER_TEXT = [["ctrl", "⌃"], ["opt", "⌥"], ["shift", "⇧"], ["cmd", "⌘"]];
const KEY_TEXT = { Backspace: "⌫", Enter: "↩", Escape: "⎋", Tab: "⇥", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→" };

/** The key text of the shortcuts.json entry whose command is name, such as ⌘F (docs/spec/settings.md#controls). */
export function shortcutText(name) {
  const keys = [...new Set(shortcutTable.shortcuts.filter((entry) => entry.command === name).map((entry) => entry.key))];
  if (keys.length === 0) throw new Error(`the shortcut ${name} has no key in shortcuts.json`);
  if (keys.length > 1) throw new Error(`the shortcut ${name} has ${keys.length} keys in shortcuts.json: ${keys.join(", ")}`);
  const parts = keys[0].split("+");
  const key = parts.pop();
  for (const part of parts) {
    if (!MODIFIER_TEXT.some(([modifier]) => modifier === part)) throw new Error(`the shortcut ${name} has the modifier ${part}, which has no key text`);
  }
  const modifiers = MODIFIER_TEXT.filter(([modifier]) => parts.includes(modifier)).map(([, text]) => text).join("");
  if (key.length === 1) return `${modifiers}${key.toUpperCase()}`;
  if (!Object.hasOwn(KEY_TEXT, key)) throw new Error(`the shortcut ${name} has the key ${key}, which has no key text`);
  return `${modifiers}${KEY_TEXT[key]}`;
}

/** Search: the search icon, one line and the shortcut hint. Each typed text runs command with the text as valueName. */
export function search({ placeholder, now = "", kbd = null, command, params = {}, valueName = "query", expose = "core.settings-tab.find" }) {
  const wrap = element("div", "set-search-c");
  wrap.innerHTML = designIcon("search");
  const input = element("input", "set-input");
  input.type = "search";
  input.value = now;
  input.placeholder = placeholder;
  input.spellcheck = false;
  input.setAttribute("aria-label", placeholder);
  input.dataset.expose = expose;
  input.dataset.live = "";
  mark(input, command, params, valueName);
  wrap.append(input);
  if (kbd !== null) wrap.append(element("span", "set-kbd", kbd));
  return wrap;
}

/**
 * Order: one row per item with its number, its label and the buttons ↑ and ↓ (docs/spec/settings.md#order-rows). Each button runs command
 * with the whole new order as value. labels maps an item to its name.
 */
export function order({ key, now, labels, disabled = false, command = "core.settings.change", scope = "common" }) {
  const list = element("ol", "set-order");
  list.setAttribute("aria-label", "순서");
  list.dataset.key = key;
  const swapped = (from, to) => { const next = [...now]; [next[from], next[to]] = [next[to], next[from]]; return next; };
  now.forEach((item, index) => {
    if (!Object.hasOwn(labels, item)) throw new Error(`the order ${key} has the item ${item}, which has no label`);
    const row = element("li", "set-order-row");
    row.dataset.key = `${key}:${item}`;
    const move = (to, iconName, title) => button({ label: `${labels[item]} ${title}`, variant: "ghost", size: "sm", icon: iconName, iconOnly: true,
      disabled: disabled || to < 0 || to >= now.length, command, params: { key, value: to < 0 || to >= now.length ? now : swapped(index, to), scope },
      expose: "core.settings-tab.order", key });
    const buttons = element("span", "set-order__buttons");
    buttons.append(move(index - 1, "settings-up", "위로"), move(index + 1, "settings-down", "아래로"));
    row.append(element("span", "set-order__n", String(index + 1)), element("span", "set-order__l", labels[item]), buttons);
    list.append(row);
  });
  return list;
}

/**
 * Theme: one swatch per theme in the colors of the shown mode, with its name (docs/spec/settings.md#controls). A swatch runs
 * core.settings.theme with its name.
 */
export function theme({ themes, now, mode, disabled = false, scope = "common" }) {
  const grid = element("div", "set-themes");
  grid.setAttribute("role", "radiogroup");
  grid.setAttribute("aria-label", "테마");
  for (const t of themes) {
    const on = t.name === now;
    const c = t[mode];
    const el = element("button", "set-theme");
    el.type = "button";
    el.setAttribute("role", "radio");
    el.setAttribute("aria-checked", String(on));
    el.dataset.on = String(on);
    el.dataset.expose = "core.settings-tab.theme";
    el.dataset.key = `theme:${t.name}`;
    el.disabled = disabled;
    mark(el, "core.settings.theme", { name: t.name, scope });
    const preview = element("span", "set-theme__pv");
    preview.style.background = c.bg;
    preview.style.borderColor = c.rule;
    preview.style.setProperty("--dot", c.rail);
    const rail = element("i", "");
    rail.style.background = c.rail;
    preview.append(rail);
    for (let i = 0; i < 2; i += 1) {
      const card = element("b", "");
      card.style.background = c.card;
      card.style.borderColor = c.edge;
      preview.append(card);
    }
    el.append(preview, element("span", "set-theme__n", t.name));
    grid.append(el);
  }
  return grid;
}

/**
 * Status: one row per part with its badge, its title over its path and its action at the end (docs/spec/settings.md#status-rows). A row is
 * {key, badge: {text, tone, icon?}, title, path, action?: {label, command, params, expose, variant?}}.
 */
export function status({ rows, expose = "core.settings-tab.setup" }) {
  const list = element("div", "set-status");
  for (const part of rows) {
    const row = element("div", "set-status__row");
    row.dataset.expose = expose;
    row.dataset.key = part.key;
    const body = element("div", "");
    const path = element("div", "set-status__p", part.path);
    path.title = part.path;
    body.append(element("div", "set-status__l", part.title), path);
    row.append(badge(part.badge), body);
    if (part.action) {
      const { label, command, params = {}, expose: actionExpose, variant = "secondary" } = part.action;
      row.append(button({ label, variant, size: "sm", command, params, expose: actionExpose, key: part.key }));
    }
    list.append(row);
  }
  return list;
}
