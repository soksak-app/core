// The standard control set of the settings tab (docs/spec/settings.md#controls). Each form has one control, every control runs a declared
// command through the shared binder (commands.js), and every control and every reset, chip and badge of a row follows the scope rule
// (docs/spec/settings.md#scope-of-a-control).
import { mark } from "./commands.js";
import { designIcon } from "./icons.js";
import { appliedChip, badge, button as componentButton, segmented, select } from "./settings-components.js";
import { isOverridden, global, projectSelected, projectTitle, state, writeScope } from "./settings-state.js";
import { scopedValue } from "./settings.js";

/** The text of a value in a badge or a chip: a switch shows on or off, a choice shows its label, and a number shows its unit. */
export function valueText(value, labels = null, unit = "") {
  if (typeof value === "boolean") return value ? "켬" : "끔";
  if (labels && Object.hasOwn(labels, value)) return labels[value];
  return `${value}${unit}`;
}

/** Creates an element with a class and a text. It is private because no other module imports it (F1290-32). */
function element(tag, className = "", text = null) {
  const el = document.createElement(tag);
  if (className) el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/** An icon-only button of a row: the small ghost icon-only Button of the component set with the design icon of its name, which keeps its
 * title as its name and tip, as the design draws UI.button('', {variant: 'ghost', size: 'sm', icon}) (docs/spec/settings.md#controls). */
export function iconButton(name, title, { expose, command, params = {}, key = null, disabled = false }) {
  return componentButton({ label: title, variant: "ghost", size: "sm", icon: name, iconOnly: true, disabled, command, params, expose, key });
}

/**
 * The row of a setting: its label in bold, its description under the label and its control in the 260-point control column. A row
 * without a label keeps an empty label cell (docs/spec/settings.md#rows). wide rows take the whole row.
 */
export function row({ label = "", description = null, meta = null, lead = null, control = null, key = null, wide = false, indent = false, extras = [], badges = [] }) {
  const el = element("div", "set-row");
  if (wide) el.classList.add("set-row--wide");
  if (indent) el.classList.add("set-row--indent");
  if (key !== null) el.dataset.row = key;
  const head = element("div", "set-row__label");
  const name = element("span", "set-row__name", label);
  // The badges stand after the name on its line (docs/spec/settings.md#plugin-page).
  head.append(name, ...badges);
  // A description is a text under the name, the .c-desc help caption of the design, or an element that the row draws in its place
  // (docs/spec/settings.md#plugin-page).
  if (description) head.append(typeof description === "string" ? element("p", "set-caption set-caption--help", description) : description);
  // The meta line of a plugin row, under its name (.pl-meta of the settings design).
  if (meta) head.append(element("p", "set-plugin-meta", meta));
  if (lead === null) el.append(head);
  else {
    // A lead element, such as the letter icon of a plugin, stands before the name (docs/spec/settings.md#plugin-page).
    const wrap = element("div", "set-row__lead");
    wrap.append(lead, head);
    el.append(wrap);
  }
  if (control || extras.length) {
    const column = element("div", "set-row__control");
    if (control) column.append(control);
    column.append(...extras);
    el.append(column);
  }
  return el;
}

/** The control of a choice: the Segmented for two or three values (docs/spec/settings.md#controls), the Select for four or more. */
export function choice(key, options, now, { command = "core.settings.change", scope = writeScope(), disabled = false } = {}) {
  if (!options.some(([value]) => value === now)) throw new Error(`settings choice ${String(now)} of ${key} is not declared`);
  if (options.length >= 4) return select({ key, options, now, disabled, command, scope });
  return segmented({ key, options, now, disabled, command, scope });
}

/** A one-line text field that stores its value on Enter and on blur (docs/spec/settings.md#controls). */
export function textField(key, { command, params = {}, now = "", maxLength = 40, mono = false, placeholder = null, expose = "core.settings-tab.text", valueName = "value" }) {
  const el = element("input", `text-field${mono ? " text-field--mono" : ""}`);
  el.type = "text";
  el.value = now;
  if (placeholder !== null) el.placeholder = placeholder;
  el.maxLength = maxLength;
  el.dataset.set = key;
  el.dataset.expose = expose;
  mark(el, command, params, valueName);
  return el;
}

/** The reset control ↺ of a project override, which removes the project value (docs/spec/settings.md#scope-of-a-control). */
export function resetButton(key, label) {
  return iconButton("settings-reset", `${label} 전역 값으로 되돌리기`, {
    expose: "core.settings-tab.reset", command: "core.settings.reset", params: { keys: [key], scope: "project" }, key,
  });
}

/**
 * The scope marks of the row of key, in the scope that the tab shows (docs/spec/settings.md#scope-of-a-control):
 * the project scope shows the badge `<project> value` and the reset control of an override, or the badge `global only` of a global setting;
 * the common scope shows the chip `<project>: <value>` of an override, which opens the project scope.
 */
export function scopeMarks(key, label, valueLabels = null, unit = "") {
  const marks = [];
  if (state.scope === "project") {
    if (global(key)) marks.push(badge({ text: "전역 전용" }));
    else if (isOverridden(key)) {
      marks.push(badge({ text: `${projectTitle()} 값`, tone: "acc", expose: "core.settings-tab.override", key }));
      marks.push(resetButton(key, label));
    }
  } else if (isOverridden(key) && !global(key)) {
    const projectValue = valueText(projectOverride(key), valueLabels, unit);
    marks.push(appliedChip({ text: `${projectTitle()}: ${projectValue}`, key: `applied:${key}` }));
  }
  return marks;
}

/** The project value of key: the applied value of the selected project, which is its override while the project overrides key. */
function projectOverride(key) {
  if (!projectSelected()) throw new Error(`no project is selected for the override of ${key}`);
  return scopedValue(key, "project");
}

/** Whether a row can be changed in the current scope: a global setting is disabled in the project scope. */
export const editable = (key) => !(state.scope === "project" && global(key));
