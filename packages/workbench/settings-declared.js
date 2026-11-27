// The renderer of a declared settings page (docs/spec/settings.md#declarations). A page draws its sections in declaration order, each
// with its boundary label and description, and each item with the component of the component set that the item names
// (docs/spec/settings.md#controls). The page has no markup of its own: every element comes from a component (settings-components.js).
import { THEMES } from "./settings.js";
import declaration from "./workbench.json" with { type: "json" };
import * as set from "./settings-components.js";
import { badge as statusBadge, button as actionButton, editable, element, row, scopeMarks } from "./settings-controls.js";
import { hideTabError, showTabError } from "./settings-errors.js";
import { setupParts } from "./setup-exposure.js";
import { missingKinds } from "./setup-parts.js";
import { accounts } from "./accounts-exposure.js";
import { accountPluginRow } from "./settings-plugins.js";
import { group } from "./settings-pages.js";
import { shownValue, writeScope } from "./settings-state.js";

/** The options of a choice item, [value, label] in the declared order. */
const optionsOf = (item) => item.values.map(({ value, label }) => [value, label]);

/** The labels of the values of a choice item, by value, for the scope marks of its row. */
const labelsOf = (item) => Object.fromEntries(optionsOf(item));

/** The names of the sides of an Order item (docs/spec/settings.md#dependency-and-validation-rules). */
const SIDE_NAMES = { left: "왼쪽", right: "오른쪽", top: "위", bottom: "아래" };

/**
 * The sources of the data components: a table from a source name to the function that reads its current value. A host status or a
 * host-computed value registers its reader here; an item whose source has no reader refuses its page.
 */
const sources = new Map();

/** Registers the reader of a source. A second reader of the same source is a fault of the caller. */
export function registerSource(name, read) {
  if (sources.has(name)) throw new Error(`settings source ${name} already has a reader`);
  sources.set(name, read);
}

/** The current value of the source of an item. */
function sourceOf(item) {
  const read = sources.get(item.source);
  if (!read) throw new Error(`settings source ${item.source} has no reader`);
  return read();
}

/** The state badges of a source: each value is {label, tone}. */
const badges = (item) => {
  const wrap = document.createElement("span");
  wrap.className = "set-chips";
  wrap.append(...sourceOf(item).map(({ label, tone }) => set.badge({ text: label, tone })));
  return wrap;
};

/** The state badge of a setup part (docs/spec/settings.md#status-rows). */
const PART_BADGES = { ok: { text: "설치됨", tone: "ok", icon: "badge-ok" }, differs: { text: "다름", tone: "warn", icon: "badge-warn" },
  absent: { text: "없음", tone: "warn", icon: "badge-warn" } };

/** The name of a setup part, and the state label of its state (docs/spec/settings.md#agents). */
const SETUP_NAMES = { path: "명령 경로", skill: "스킬", mcp: "MCP 등록", hook: "훅" };
const SETUP_STATES = { ok: ["설치됨", "ok"], missing: ["없음", "warn"] };

/** Whether a part differs: the producer reports a missing part whose reason is differs or `<kind> differs` (docs/spec/cli.md#setup-parts). */
const differs = (part) => part.state === "missing" && part.reason?.endsWith("differs") === true;

/** The row of one setup part: its state, its file, and its action, which runs the install or change command of the item (docs/spec/settings.md#agents). */
function setupRow(part, { install, change }) {
  const where = `setup:${part.part}:${part.file}`;
  let state;
  if (part.state === "error") {
    state = statusBadge("오류", "warn");
    showTabError(where, part.error);
  } else {
    hideTabError(where);
    if (part.part === "path" && part.enabled === false) state = statusBadge("사용 안 함", "neutral");
    else if (differs(part)) state = statusBadge("다름", "warn");
    else state = statusBadge(...SETUP_STATES[part.state]);
  }
  const actions = [];
  if (part.part === "path" && typeof part.enabled === "boolean") {
    actions.push(actionButton(part.enabled ? "끄기" : "켜기", {
      expose: "core.settings-tab.setup-change", command: change, params: { part: "path", enabled: !part.enabled }, key: where, variant: "sm",
    }));
  } else if ((part.part === "skill" || part.part === "mcp") && part.state === "missing") {
    actions.push(actionButton(differs(part) ? "고치기" : "설치", {
      expose: "core.settings-tab.setup-install", command: install, params: { parts: [part.part] }, key: where, variant: "sm",
    }));
  }
  const control = element("span", "set-setup");
  control.append(state, element("span", "set-caption", part.file));
  const el = row({ label: SETUP_NAMES[part.part], control, key: where, extras: actions });
  el.dataset.expose = "core.settings-tab.setup";
  return el;
}

/**
 * The components of the set, each returning the control of the row, whether it takes the whole row, and the labels of its values for the
 * scope marks. A component of a stored setting (`key`) runs `core.settings.change {key, value, scope}`, or `core.settings.theme` for Theme.
 */
const COMPONENTS = {
  Toggle: (item, disabled) => ({ control: set.toggle({ key: item.key, now: shownValue(item.key), label: item.label, disabled, scope: writeScope() }) }),
  Segmented: (item, disabled) => ({
    control: set.segmented({ key: item.key, options: optionsOf(item), now: shownValue(item.key), icons: item.icons ?? {}, disabled, scope: writeScope() }),
    labels: labelsOf(item),
  }),
  Select: (item, disabled) => ({
    control: set.select({ key: item.key, options: optionsOf(item), now: shownValue(item.key), label: item.label, disabled, scope: writeScope() }),
    labels: labelsOf(item),
  }),
  Text: (item, disabled) => ({
    control: set.text({ key: item.key, now: String(shownValue(item.key)), kind: item.kind ?? "text", placeholder: item.placeholder ?? null,
      maxLength: item.maxLength ?? null, label: item.label, disabled, scope: writeScope() }),
  }),
  Number: (item, disabled) => ({
    control: set.number({ key: item.key, now: shownValue(item.key), min: item.min, max: item.max, step: item.step ?? 1, unit: item.unit ?? "",
      label: item.label, disabled, scope: writeScope() }),
  }),
  Slider: (item, disabled) => ({
    control: set.slider({ key: item.key, now: shownValue(item.key), min: item.min, max: item.max, step: item.step, unit: item.unit, label: item.label,
      disabled, scope: writeScope() }),
  }),
  Search: (item) => ({ control: set.search({ placeholder: item.placeholder ?? item.label, command: item.command, expose: "core.settings-tab.find" }) }),
  Badge: (item) => ({ control: badges(item) }),
  Chip: (item) => {
    const wrap = document.createElement("span");
    wrap.className = "set-chips";
    // default: a Chip without remove has no × on its chips.
    const remove = item.remove ?? null;
    wrap.append(...optionsOf(item).map(([value, label]) => set.chip({ text: label, key: String(value),
      remove: remove === null ? null : { command: remove, params: { value } } })));
    return { control: wrap };
  },
  Order: (item, disabled) => ({
    control: set.order({ key: item.key, now: shownValue(item.key), labels: SIDE_NAMES, disabled, scope: writeScope() }), wide: true,
  }),
  Theme: (item, disabled) => ({ control: set.theme({ themes: THEMES, now: shownValue("theme"), mode: shownValue("mode"), disabled, scope: writeScope() }), wide: true }),
  Button: (item) => ({
    control: set.button({ label: item.label, variant: item.variant ?? "secondary", size: item.size ?? "md", icon: item.icon ?? null,
      iconOnly: item.icon !== undefined && item.iconOnly === true, disabled: item.disabled === true, command: item.command }),
  }),
  Status: (item) => {
    const [command] = item.commands;
    return {
      control: set.status({ rows: sourceOf(item).map((part) => ({ key: part.id, badge: PART_BADGES[part.state], title: part.label, path: part.path,
        action: part.state === "ok" ? undefined : { label: "고치기", command, params: { id: part.id }, expose: "core.settings-tab.setup-install" } })) }),
      wide: true,
    };
  },
  // The agent setup status: the parts of the machine, one row each, and the summary with the check and install-all buttons. The commands of
  // the item are check, install and change, by position (docs/spec/settings.md#agents).
  SetupStatus: (item) => {
    const [check, install, change] = item.commands;
    const parts = sourceOf(item);
    const warn = parts.filter((part) => part.state !== "ok").length;
    const summary = warn ? statusBadge(`${parts.length}개 중 ${warn}개가 다름`, "warn", { iconName: "badge-warn" }) : statusBadge("모두 설치됨", "ok");
    const rows = parts.map((part) => setupRow(part, { install, change }));
    if (rows.length === 0) rows.push(element("p", "set-caption", "이 컴퓨터에서 설정할 에이전트 항목이 없습니다."));
    const kinds = missingKinds(parts);
    const actions = element("div", "set-actions");
    actions.append(
      summary,
      actionButton("다시 확인", { expose: "core.settings-tab.setup-check", command: check, params: {}, variant: "sm" }),
      actionButton("모두 설치", { expose: "core.settings-tab.setup-install-all", command: install, params: { parts: kinds }, disabled: kinds.length === 0, variant: "primary" }),
    );
    const control = element("div", "set-setups");
    control.append(...rows, actions);
    return { control, wide: true };
  },
  // The accounts of every shown plugin that declares them, one AccountList for each plugin (docs/spec/settings.md#agents).
  AccountList: (item) => {
    const status = sourceOf(item);
    const control = element("div", "set-accounts-list");
    for (const entry of status?.plugins ?? []) control.append(accountPluginRow(entry.plugin, entry.accounts, item.commands));
    return { control, wide: true };
  },
};

/** The row of one item, drawn with its component. A dependent item is indented and disabled while its parent is off. */
function itemRow(item) {
  const draw = COMPONENTS[item.component];
  if (!draw) throw new Error(`component ${item.component} is not in the component set`);
  const stored = item.key !== undefined;
  const depends = item.dependsOn ?? null;
  const disabled = (stored && !editable(item.key)) || (depends !== null && shownValue(depends) === false);
  const { control, wide = false, labels = null } = draw(item, disabled);
  // default: an item without a key keeps no key on its row and has no scope marks.
  const key = stored ? item.key : null;
  const el = row({
    label: item.label, description: item.description ?? null, control, key, wide, indent: depends !== null,
    extras: stored ? scopeMarks(item.key, item.label, labels, item.unit ?? "") : [],
  });
  el.dataset.component = item.component;
  return el;
}

/** The sections of a declared page, each a group of its rows. An item that its component refuses refuses the whole page, and the error
 * names the page, the section, the item and the reason. */
export function declaredPage(page) {
  return page.sections.map((section) => {
    const rows = section.items.map((item, index) => {
      try {
        return itemRow(item);
      } catch (error) {
        throw new Error(`settings page ${page.id}, section ${section.id}, item ${index}: ${error.message}`, { cause: error });
      }
    });
    return group(section.label, section.description ?? null, rows, section.id);
  });
}

/** The declared page of the id in workbench.json, drawn by declaredPage (docs/spec/settings.md#declarations). */
export function declaredPageOf(id) {
  const page = declaration.settingsPages.find((item) => item.id === id);
  if (!page) throw new Error(`settings page ${id} is not declared`);
  return declaredPage(page);
}

// The sources of the declared agents page: the setup parts and the accounts that the page shows (docs/spec/settings.md#agents).
registerSource("core.setup", () => setupParts.parts());
registerSource("core.accounts", () => accounts.status());
