// The side orders of the settings tab: the workspace order of the window sides and the window and card orders of a plugin. Each order
// is the declared Order component (docs/spec/settings.md#order-rows); this module gives its rows their marks, controls and note.
import { SIDE_NAMES } from "./window-sidebars.js";
import { appliedChip, badge, keyLine, orderRow, section, sideList, shortcutTextOf, button as componentButton, toggle } from "./settings-components.js";
import { editable } from "./settings-controls.js";
import { select } from "./settings-components.js";
import { isOverridden, projectTitle, state, writeScope, shownValue, projectSelected } from "./settings-state.js";
import { overridden, scopedValue } from "./settings.js";

/** The focus note of a window row that the workspace hides while the plugin links a set to it (docs/spec/settings.md#order-rows). */
export const FOCUS_NOTE = "포커스 동안만 보임";

/** The set that a link of the place and plugin selects, or off when no link stores one (docs/spec/settings.md#sidebar-choices). */
export function choiceOf(links, place, plugin) {
  const found = links.find((link) => link.place === place && link.plugin === plugin);
  return found ? found.set : "off";
}

/** The options of a set select: every set with its layout and its section count as the hint. */
const setOptions = (sets) => sets.map((set) => [set.id, set.title, `${set.layout === "tabs" ? "탭" : "목록"} · ${set.sections.length}`]);

/**
 * The set select of one place (docs/spec/settings.md#pages). It runs core.settings.link with place, plugin, the chosen set as set, and the scope,
 * and it is disabled while disabled says so.
 */
export function linkSelect(place, plugin, { disabled = false } = {}) {
  const links = shownValue("links");
  const sets = shownValue("sets");
  const now = choiceOf(links, place, plugin);
  // default: a link without a plugin has an empty plugin part in its control name.
  return select({
    // default: a link without a plugin is keyed by its place alone.
    key: `link:${place}:${plugin ?? ""}`,
    options: [["off", "사용 안 함"], ...setOptions(sets)],
    now,
    command: "core.settings.link",
    params: { place, plugin, scope: writeScope() },
    valueName: "set",
    disabled: disabled || !editable("links"),
    expose: "core.settings-tab.link",
  });
}

/** The on/off switch of a side of the workspace (docs/spec/settings.md#order-rows). */
export function sideSwitch(side) {
  const sw = toggle({ key: side, now: shownValue(side), label: side, scope: writeScope(), disabled: !editable(side), expose: "core.settings-tab.side" });
  sw.setAttribute("aria-label", `${SIDE_NAMES[side]} 사이드바 보이기`);
  return sw;
}

/** Whether the link of a side's place differs from the common link, which the project scope marks (docs/spec/settings.md#pages). */
function linkOverridden(place, plugin) {
  return isOverridden("links") && choiceOf(scopedValue("links", "project"), place, plugin) !== choiceOf(scopedValue("links", "common"), place, plugin);
}

/**
 * The badges and the chip of a row in the scopes. The project scope marks a row whose value the project overrides with the badge of the project;
 * the common scope marks a side switch that the project overrides with a chip (docs/spec/settings.md#pages, docs/spec/settings.md#scope-of-a-control).
 */
function rowMarks(order, side, place, plugin, workspace) {
  const marks = [];
  const overriddenRow = [() => isOverridden(order), () => workspace && isOverridden(side), () => linkOverridden(place, plugin)].some((check) => check());
  if (state.scope === "project" && overriddenRow) {
    marks.push(badge({ text: `${projectTitle()} 값`, tone: "acc", expose: "core.settings-tab.override", key: side }));
  } else if (state.scope === "common" && workspace && isOverridden(side)) {
    marks.push(appliedChip({ text: `${projectTitle()}: ${scopedValue(side, "project") ? "켬" : "끔"}`, key: `applied:${side}` }));
  }
  return marks;
}

/** The reset button of the project overrides, which resets the given keys with one core.settings.reset (docs/spec/settings.md#order-rows). */
function resetButton(label, keys) {
  return componentButton({ label, variant: "ghost", size: "sm", icon: "reset", command: "core.settings.reset", params: { keys, scope: "project" }, expose: "core.settings-tab.reset" });
}

/**
 * The controls of the line after the box of the workspace list: one reset button for every key of the list that the project overrides
 * (docs/spec/settings.md#order-rows).
 */
function workspaceCaption(keys) {
  const overriddenKeys = keys.filter((key) => state.scope === "project" && projectSelected() && overridden(key));
  return overriddenKeys.length === 0 ? [] : [resetButton(`${projectTitle()} 값 지우기`, overriddenKeys)];
}

/** The controls of the line after the box of a plugin list: the project badge and the reset of its order (docs/spec/settings.md#order-rows). */
function orderCaption(key) {
  if (!(state.scope === "project" && projectSelected() && overridden(key))) return [];
  return [badge({ text: `${projectTitle()} 순서`, tone: "acc", expose: "core.settings-tab.override", key }), resetButton("지우기", [key])];
}

/** The focus note of a window row (docs/spec/settings.md#order-rows). */
function focusNote(side, place, plugin) {
  if (!place.startsWith("window-") || shownValue(side) !== false) return null;
  return choiceOf(shownValue("links"), place, plugin) === "off" ? null : FOCUS_NOTE;
}

/** The workspace order card of the window sides: the set select and the switch of each side, with no note (docs/spec/settings.md#order-rows). */
function workspaceSideOrder(label) {
  const key = "sidebarOrder";
  return sideList({
    key, label, now: shownValue(key), labels: SIDE_NAMES, disabled: !editable(key), scope: writeScope(),
    rowMarks: (side) => rowMarks(key, side, side, null, true),
    rowControls: (side) => [linkSelect(side, null, { disabled: shownValue(side) === false }), sideSwitch(side)],
  });
}

/**
 * The workspace sidebar section of the declared section { id, label, description }: the order card in the box, then the line after the
 * box with the shortcuts in the fixed order left, right, top, bottom, which does not follow the rows, and the reset of the project
 * overrides (docs/spec/settings.md#order-rows). Each shortcut is the key of core.sidebar.toggle for the side; a side without a key is left
 * out. The section is drawn again for a change of sidebarOrder.
 */
export function workspaceSideSection({ id, label, description }) {
  const key = "sidebarOrder";
  const pairs = ["left", "right", "top", "bottom"].map((side) => [shortcutTextOf("core.sidebar.toggle", "side", side), SIDE_NAMES[side]]);
  const line = keyLine(pairs.filter(([text]) => text !== null), workspaceCaption([...["left", "right", "top", "bottom"], "links", key]));
  return section({ id, label, description, row: key, card: workspaceSideOrder(label), after: [line] });
}

/** The workspace order card as one row of a search result, drawn again for a change of sidebarOrder (docs/spec/settings.md#search). */
export function workspaceSideRow(label) {
  return orderRow("sidebarOrder", workspaceSideOrder(label));
}

/** The window or card order card of a plugin: the set select of each side's place, with the focus note of a window row (docs/spec/settings.md#plugin-page). */
function pluginSideOrder(plugin, kind) {
  const key = `${plugin}.${kind}.order`;
  const prefix = kind === "win" ? "window-" : "card-";
  return sideList({
    key, label: PLUGIN_SIDE_SECTIONS[kind].label, now: shownValue(key), labels: SIDE_NAMES, disabled: !editable(key), scope: writeScope(),
    rowMarks: (side) => rowMarks(key, side, `${prefix}${side}`, plugin, false),
    rowControls: (side) => [linkSelect(`${prefix}${side}`, plugin)],
    rowNote: (side) => (kind === "win" ? focusNote(side, `${prefix}${side}`, plugin) : null),
  });
}

/** The title and the description of the window and the card sidebar sections of a plugin page (docs/spec/settings.md#plugin-page). */
const PLUGIN_SIDE_SECTIONS = {
  win: { label: "창 사이드바", description: "이 플러그인의 탭이 포커스 카드의 활성 탭인 동안 쓰는 창 사이드바. 세트를 고른 변만 바뀌고, 위에 있는 줄부터 자리를 잡는다." },
  card: { label: "카드 사이드바", description: "카드 안쪽 네 변. 세트를 고른 변만 보이고, 위에 있는 줄부터 자리를 잡는다. 순서는 이 플러그인의 카드에만 적용된다." },
};

/**
 * The window or card sidebar section of a plugin page: the order card in the box, and, while the project overrides the order, the line after
 * the box with the project badge and the reset (docs/spec/settings.md#order-rows). The section is drawn again for a change of its order key.
 */
export function pluginSideSection(plugin, kind) {
  const key = `${plugin}.${kind}.order`;
  const caption = orderCaption(key);
  return section({ ...PLUGIN_SIDE_SECTIONS[kind], row: key, card: pluginSideOrder(plugin, kind), after: caption.length === 0 ? [] : [keyLine([], caption)] });
}

/**
 * The row controls and the note that a declared Order item names (docs/spec/settings.md#order-rows): a "toggle" is the switch of the side, and
 * a select entry is the link of <prefix><side>. plugin is the plugin of the page, or null on Workspace.
 */
export function declaredOrderRows(item, plugin = null) {
  const entries = item.rowControls;
  const hasToggle = entries.includes("toggle");
  const rowControls = (side) => entries.map((entry) => (entry === "toggle"
    ? sideSwitch(side)
    : linkSelect(`${entry.prefix}${side}`, plugin, { disabled: hasToggle && shownValue(side) === false })));
  const entry = entries.find((item) => typeof item === "object");
  const rowNote = (side) => (item.note === "focus" && entry !== undefined ? focusNote(side, `${entry.prefix}${side}`, plugin) : null);
  return { rowControls, rowNote };
}

