// The core pages of the settings tab: Appearance, Workspace, Behavior, Agent integration and Diagnostics (docs/spec/settings.md#pages). Each row is drawn from the
// declaration of settings-rows.js, and each control runs the declared command of its form (docs/spec/settings.md#controls).
import { debugOn, overridden, THEMES } from "./settings.js";
import { DECLARED_PAGES, GROUPS, choicesOf, rangeOf, rowsOf } from "./settings-rows.js";
import { badge, button, choice, row, scopeMarks, slider, toggle, editable } from "./settings-controls.js";
import { caption, number, section, segmented } from "./settings-components.js";
import { folderBox, folderPath, previewBox, previewCard, previewLine, setupActions, setupControl, themeGridBox, themeSwatch } from "./components-pages.js";
import { workspaceSideOrder } from "./settings-sides.js";
import { state, shownValue, writeScope, projectSelected, projectTitle, global } from "./settings-state.js";
import { setupParts } from "./setup-exposure.js";
import { missingKinds } from "./setup-parts.js";
import { hideTabError, recordTabError, showTabError } from "./settings-errors.js";

/** The group of a page with the name, which the pages draw in their own places. */
const groupOf = (page, name) => {
  const found = GROUPS[page].find((item) => item.name === name);
  if (!found) throw new Error(`settings group ${name} is not declared in ${page}`);
  return found;
};

/** The labels of a choice setting, by value, for a badge or a chip. */
const labelsOf = (key) => Object.fromEntries(choicesOf(key));

/** The swatch of one theme: its colors are the colors of that theme, and it runs core.settings.theme (docs/spec/settings.md#pages). */
function swatch(theme) {
  const c = theme[shownValue("mode")];
  const gap = parseFloat(theme.shape.gap);
  // The swatch is drawn in its own colors, so the difference of two themes shows; a gap of 0 keeps a 1px line between the two cards.
  const slit = gap === 0 ? 1 : Math.max(2, Math.round(gap / 4));
  const between = gap === 0 ? c.rule : c.bg;
  const radius = Math.min(parseFloat(theme.shape.r) / 2, 5);
  return themeSwatch({ name: theme.name, pressed: theme.name === shownValue("theme"), scope: writeScope(), colors: c, slit, between, radius });
}

/** The swatch grid of the themes, the control of the component Theme (docs/spec/settings.md#controls). */
export function themeGrid() {
  return themeGridBox(THEMES.map((theme) => swatch(theme)));
}

/** The theme row: the swatch grid of the themes, with the chip of a project override (docs/spec/settings.md#scope-of-a-control). */
function themeRow() {
  const marks = scopeMarks("theme", "테마");
  return row({ wide: true, control: themeGrid(), key: "theme", extras: marks });
}

/** The folder control: the path in the text font of the page and the button that chooses another folder (docs/spec/settings.md#controls). */
function folderControl(key, disabled) {
  const path = folderPath(String(shownValue(key)));
  const choose = button("찾아보기", { expose: "core.settings-tab.choose-folder", command: "core.settings.choose-folder", params: { key, scope: writeScope() }, key, disabled });
  return folderBox([path, choose]);
}

/** One row of a core setting, drawn with the control of its form. */
export function settingRow(def) {
  const { key, label, form, unit = "", description = null, depends = null, step = 1 } = def;
  const parentOff = depends !== null && shownValue(depends) === false;
  const disabled = !editable(key) ? true : parentOff;
  const labels = form === "choice" ? labelsOf(key) : null;
  let control;
  if (form === "choice") control = choice(key, choicesOf(key), shownValue(key), { disabled });
  else if (form === "switch") control = toggle(key, shownValue(key), { disabled, label });
  else if (form === "slider") control = slider(key, rangeOf(key), shownValue(key), { label, unit, disabled });
  else if (form === "stepper") {
    const [min, max] = rangeOf(key);
    control = number({ key, now: shownValue(key), min, max, step, unit, label, disabled, scope: writeScope() });
  }
  else if (form === "folder") control = folderControl(key, disabled);
  else throw new Error(`settings row ${key} has form ${form}, which settingRow does not draw`);
  return row({ label, description, control, key, indent: depends !== null, extras: scopeMarks(key, label, labels, unit) });
}

/** The element of one core row of any form, as the pages and the search draw it (docs/spec/settings.md#pages). */
export function coreRowFor(def) {
  if (def.form === "theme") return themeRow();
  if (def.form === "debug") return debugRow(def);
  if (def.form === "sidebar") return workspaceSideOrder();
  return settingRow(def);
}

/** The rows of a group of a core page, in their order. */
function rowsOfGroup(page, name) {
  return groupOf(page, name).rows.map((def) => coreRowFor(def));
}

/** The debug switch of the declared row: on when the performance trace is on and every log class is at trace (docs/spec/settings.md#pages). */
function debugRow(def) {
  const el = toggle("debug", debugOn(), { command: "core.settings.debug", params: {}, valueName: "on", label: def.label, expose: "core.settings-tab.debug" });
  return row({ label: def.label, control: el, key: "debug" });
}

/** The look page: the sections of its declaration in settingsPages, the first of them the preview of the cards (docs/spec/settings.md#pages). */
export function lookPage() {
  return declaredSections("look").map((item) => {
    if (item.items.some((def) => def.component === "LookPreview")) return section({ id: item.id, card: lookPreview() });
    return section({ id: item.id, label: item.label, description: item.description, rows: item.items.map(declaredRow) });
  });
}

/** The preview of the cards with the applied values (docs/spec/settings.md#pages). */
function lookPreview() {
  const cards = ["터미널", "브라우저"].map((name) => previewCard([
    previewLine("set-preview__head", name),
    previewLine("set-preview__body", name === "터미널" ? "~/project $ claude" : "GET /settings   200"),
  ]));
  return previewBox(cards);
}

/** The window sidebar rows of Workspace, the set select of the side and the on/off switch (docs/spec/settings.md#pages). */
function sidebarGroup() {
  // The shortcuts follow a fixed order, not the rows, and stand under the card (docs/spec/settings.md#order-rows).
  const shortcuts = caption("⌘B 왼쪽 · ⌥⌘B 오른쪽 · ⇧⌘J 위 · ⌘J 아래");
  const declared = groupOf("workspace", "사이드바");
  return section({ id: declared.id, label: "사이드바", description: declared.description, card: workspaceSideOrder(), after: [shortcuts] });
}

/**
 * The size rules of the sidebar widths in the effective values of the shown scope (docs/spec/settings.md#pages). A failing rule shows its
 * line through the error display and, when a fix exists, the fix button under the group.
 */
export function sizeGroup() {
  const min = shownValue("sidebarMinWidth");
  const max = shownValue("sidebarMaxWidth");
  const width = shownValue("sidebarWidth");
  const sizes = groupOf("workspace", "사이드바 크기");
  const rows = sizes.rows.map((def) => settingRow(def));
  const after = [];
  const where = "settings sidebar-size";
  if (min >= max) showTabError(where, `최소 폭(${min}pt)이 최대 폭(${max}pt)보다 작아야 한다.`);
  else if (width < min || width > max) {
    const cut = Math.min(max, Math.max(min, width));
    showTabError(where, `처음 폭 ${width}pt가 범위 ${min}–${max}pt 밖이다.`);
    after.push(button("범위 안으로 맞추기", {
      expose: "core.settings-tab.fix", command: "core.settings.change", params: { key: "sidebarWidth", value: cut, scope: writeScope() }, key: "sidebarWidth", variant: "sm",
    }));
  } else hideTabError(where);
  return section({ id: sizes.id, label: sizes.name, description: sizes.description, rows, after });
}

/** The workspace page: the project and position groups, the four-row sidebar list, and the sizes (docs/spec/settings.md#pages). */
export function workspacePage() {
  // The sidebar and the size sections keep their own drawing, which the rules of the sidebars set (sidebarGroup, sizeGroup).
  return declaredSections("workspace").map((item) => {
    if (item.id === "sidebars") return sidebarGroup();
    if (item.id === "sidebar-size") return sizeGroup();
    return section({ id: item.id, label: item.label, description: item.description, rows: item.items.map(declaredRow) });
  });
}

/** The behavior page: language, cards, memory and notifications (docs/spec/settings.md#pages). */
export function behaviorPage() {
  return GROUPS.behavior.map((item) => section({ id: item.id, label: item.name, description: item.description, rows: rowsOfGroup("behavior", item.name) }));
}

/** The diagnostics page: the sections of its declaration in settingsPages (docs/spec/settings.md#pages). */
export function diagPage() {
  return declaredSections("diag").map((item) => section({ id: item.id, label: item.label, description: item.description, rows: item.items.map(declaredRow) }));
}

/** The sections of a declared page in settingsPages. */
function declaredSections(page) {
  const declared = DECLARED_PAGES.find((item) => item.id === page);
  if (!declared) throw new Error(`no declared page ${page}`);
  return declared.sections;
}

/** The form of each declared component of a core page (docs/spec/settings.md#controls). */
const FORM_OF_COMPONENT = Object.freeze({ Segmented: "choice", Select: "choice", Slider: "slider", Number: "stepper", Toggle: "switch", Folder: "folder" });

/**
 * The row of one declared item. A Toggle that runs core.settings.debug is the debug switch (docs/spec/settings.md#diagnostic-switch);
 * the other components draw the setting row of their form.
 */
function declaredRow(def) {
  if (def.component === "Theme") return themeRow();
  if (def.component === "Toggle" && def.command === "core.settings.debug") return debugRow(def);
  const form = FORM_OF_COMPONENT[def.component];
  if (!form) throw new Error(`no web row draws the declared component ${def.component}`);
  return settingRow({ key: def.key, label: def.label, form, unit: def.unit ?? "", description: def.description ?? null, step: def.step ?? 1, depends: def.depends ?? null });
}

/** The name of a setup part, and the state label of its state (docs/spec/settings.md#agents). */
export const SETUP_NAMES = { path: "명령 경로", skill: "스킬", mcp: "MCP 등록", hook: "훅" };
const SETUP_STATES = { ok: ["설치됨", "ok"] };

/** Whether a part differs: the producer reports a missing part whose reason is differs or `<kind> differs` (docs/spec/cli.md#setup-parts). */
const differs = (part) => part.state === "missing" && part.reason?.endsWith("differs") === true;

/**
 * Whether a part is missing and shows the absent error: a missing part that is not a differing file and whose path is not disabled
 * (docs/spec/settings.md#agents). Its badge has the error tone, and its error goes through the error display path.
 */
const isMissingError = (part) => part.state === "missing" && !differs(part) && !(part.part === "path" && part.enabled === false);

/** The count of setup parts that are not ok, for the menu badge (docs/spec/settings.md#menu). */
export const setupWarnings = () => setupParts.parts().filter((part) => part.state !== "ok").length;

/** The agent page: the summary, one row for each part that applies, and the buttons (docs/spec/settings.md#agents). */
export function agentsPage() {
  const parts = setupParts.parts();
  const warn = parts.filter((part) => part.state !== "ok").length;
  const summary = warn ? badge(`${parts.length}개 중 ${warn}개가 다름`, "warn", { iconName: "badge-warn" }) : badge("모두 설치됨", "ok");
  const rows = parts.map((part) => {
    const where = `setup:${part.part}:${part.file}`;
    let state;
    if (part.state === "error") {
      state = badge("오류", "err");
      showTabError(where, part.error);
    } else if (isMissingError(part)) {
      state = badge("없음", "err");
      recordTabError(where, `${SETUP_NAMES[part.part]} 없음`);
    } else {
      hideTabError(where);
      if (part.part === "path" && part.enabled === false) state = badge("사용 안 함", "neutral");
      else if (differs(part)) state = badge("다름", "warn");
      else state = badge(...SETUP_STATES[part.state]);
    }
    const actions = [];
    if (part.part === "path" && typeof part.enabled === "boolean") {
      actions.push(button(part.enabled ? "끄기" : "켜기", {
        expose: "core.settings-tab.setup-change", command: "core.setup.change", params: { part: "path", enabled: !part.enabled }, key: where, variant: "sm",
      }));
    } else if ((part.part === "skill" || part.part === "mcp") && part.state === "missing") {
      actions.push(button(differs(part) ? "고치기" : "설치", {
        expose: "core.settings-tab.setup-install", command: "core.setup.install", params: { parts: [part.part] }, key: where, variant: "sm",
      }));
    }
    const control = setupControl([state, caption(part.file)]);
    const el = row({ label: SETUP_NAMES[part.part], control, key: where, extras: actions });
    el.dataset.expose = "core.settings-tab.setup";
    return el;
  });
  if (!rows.length) rows.push(caption("이 컴퓨터에서 설정할 에이전트 항목이 없습니다."));
  const kinds = missingKinds(parts);
  const actions = setupActions([
    summary,
    button("다시 확인", { expose: "core.settings-tab.setup-check", command: "core.setup.check", params: {}, variant: "sm" }),
    button("모두 설치", { expose: "core.settings-tab.setup-install-all", command: "core.setup.install", params: { parts: kinds }, disabled: kinds.length === 0, variant: "primary" }),
  ]);
  return [section({ label: "연동 상태", description: "에이전트가 이 애플리케이션을 배우고 다루게 하는 항목.", rows: [...rows, actions] })];
}

/** The keys of a page that a project can override: its rows, the sidebar keys of Workspace, and the sets of Sidebar sets (docs/spec/settings.md#scope-of-a-control). */
const PAGE_KEYS = {
  look: () => rowsOf("look").map((def) => def.key),
  workspace: () => [...rowsOf("workspace").map((def) => def.key), "left", "right", "top", "bottom", "links"],
  sets: () => ["sets", "links"],
  behavior: () => rowsOf("behavior").map((def) => def.key),
  agents: () => [],
  diag: () => [],
};

/** The pages that have a setting outside rowsOf and that no project can override: the agent page, whose setup parts are common (docs/spec/settings.md#agents). */
const GLOBAL_PAGES = new Set(["agents"]);

/**
 * The scope control of the page head (docs/spec/settings.md#page-head): the segment global | <project> · <n> while a project is selected and the page
 * has a setting that a project can override, the badge global only when the page has settings but none that a project can override, and null otherwise.
 */
export function headScope(page) {
  const overridable = PAGE_KEYS[page]().filter((key) => !global(key));
  if (overridable.length === 0) return rowsOf(page).length || GLOBAL_PAGES.has(page) ? badge("전역 전용", "neutral") : null;
  return projectSelected() ? scopeSegment(overridable) : null;
}

/** The scope segment global | <project> · <n>; n counts the keys of the page that the selected project overrides. */
export function scopeSegment(keys) {
  const count = keys.filter((key) => overridden(key)).length;
  return segmented({
    key: "scope", options: [["common", "전역"], ["project", `${projectTitle()} · ${count}`]], now: state.scope, command: "core.settings-tab.scope",
    expose: "core.settings-tab.scope", params: (scope) => ({ scope }), label: "설정 범위",
  });
}
