// The component set of the settings tab (docs/spec/settings.md#controls). Each component is built once from the markup and the CSS of the
// settings design (settings-36, section 폼 컴포넌트) on the tokens of workbench.json; it carries its element name and runs its declared
// command through the shared binder (commands.js). The pages and the renderer of declared pages draw only these components.
import { mark } from "./commands.js";
import { designIcon } from "./icons.js";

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
