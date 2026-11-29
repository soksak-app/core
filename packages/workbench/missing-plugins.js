// The sections of a set whose plugin is not loaded, and the texts, lines and chips that show them (docs/spec/plugins.md#missing-plugins).
// The plugin states come from the plugin operations of this window; installed-plugins.js registers the provider at load, so a module
// that draws a set does not load the host.
import { designIcon } from "./icons.js";
import { button } from "./settings-components.js";
import { hasSection } from "./registry.js";
import * as parts from "./components-sidebar.js";

const PHRASE = {
  absent: "플러그인이 없어", available: "플러그인이 없어", disabled: "플러그인이 꺼져 있어", refused: "플러그인을 불러오지 못해", requires: "플러그인을 불러오지 못해",
};

let rows = () => [];

/** Registers the function that returns the plugin rows of the plugin operations of this window (pluginRows of plugin-operations.js). */
export function setPluginRows(provider) {
  rows = provider;
}

/** The plugin rows that decide the states of the missing plugins. */
export const pluginRowsNow = () => rows();

/**
 * The missing plugins of a set's section ids, one group per plugin in the order of the first section, with the sections of the plugin
 * that are not loaded. state is the row state of the plugin, or absent when no row exists. The plugin id is the text before the first `.`.
 */
export function missingGroups(sectionIds, pluginRows) {
  const groups = new Map();
  for (const id of sectionIds) {
    if (hasSection(id)) continue;
    const plugin = id.slice(0, id.indexOf("."));
    if (!groups.has(plugin)) {
      // default: a plugin without a row is absent, with no latest version and its id as its name.
      const row = pluginRows.find((r) => r.id === plugin) ?? null;
      groups.set(plugin, { id: plugin, name: row?.name ?? plugin, sections: [], state: row?.state ?? "absent", latest: row?.latest ?? null }); // default: see the row above.
    }
    groups.get(plugin).sections.push(id);
  }
  return [...groups.values()];
}

// The state words of the sidebar note: a missing or available plugin is missing, a disabled plugin is turned off (settings-36 11, missingNote; docs/spec/plugins.md#missing-plugins).
// A refused or a requires plugin is an error and has no note.
const NOTE_STATE = { absent: "없어", available: "없어", disabled: "꺼져 있어" };

/**
 * The sidebar text of a group's warning: the plugin name, the state word and the count of its missing sections in the set, as the design
 * states it. It names the plugin once for each group, and it is null for a state that is an error (refused, requires).
 */
export function sidebarNote(group) {
  const word = NOTE_STATE[group.state];
  if (word === undefined) return null;
  return `${group.name} 플러그인이 ${word} 섹션 ${group.sections.length}개를 못 보여 준다`;
}

/**
 * The sidebar text of a group's warning: the plugin name and the count of its missing sections in the set, as the design states it
 * (settings-36 11, missingNote). It names the plugin once for each group.
 */
export function sidebarNote(group) {
  return `${group.name} 플러그인이 없어 섹션 ${group.sections.length}개를 못 보여 준다`;
}

/**
 * The title, text and button of a group's warning, or null when the plugin needs no warning (a plugin that is reloading). The title names
 * the plugin and the text states its state and its section count (docs/spec/plugins.md#missing-plugins). The install button is absent when
 * the catalog does not list the plugin (latest is null).
 */
export function missingText(group) {
  const phrase = PHRASE[group.state];
  if (phrase === undefined) return null;
  const title = `${group.name}(${group.id})`;
  const text = `${phrase} 섹션 ${group.sections.length}개를 못 보여 준다.`;
  let button = null;
  if (group.state === "available" && group.latest !== null) button = { label: `${group.name} 설치`, command: "core.plugins.install", params: { plugin: group.id } };
  if (group.state === "disabled") button = { label: "켜기", command: "core.plugins.enable", params: { plugin: group.id } };
  if (group.state === "refused" || group.state === "requires") button = { label: "설치됨 보기", command: "core.plugins.browse", params: {} };
  return { title, text, button };
}

/**
 * The warning line of a group, the missing note of the settings design, or null when the group has no warning: the warn icon, the title
 * and the text of the warning, and the small secondary Button of its state. A set card draws the card form, and a sidebar the side form
 * (side: true) (docs/spec/plugins.md#missing-plugins).
 */
export function missingLineNode(document, group, options) {
  const line = missingText(group);
  if (line === null) return null;
  const button = line.button ? { label: line.button.label, command: line.button.command, params: line.button.params } : null;
  if (options?.sidebar) {
    const note = sidebarNote(group);
    return note === null ? null : parts.missingLine(document, { plugin: group.id, title: "", text: note, button }, options);
  }
  return parts.missingLine(document, { plugin: group.id, title: line.title, text: line.text, button }, options);
}

/** The chip of a missing section in the set editor: dashed and struck through, with the tooltip `<name>(<id>) plugin required`. */
export function missingChipNode(document, sectionId, group) {
  return parts.missingChip(document, { sectionId, name: group.name, pluginId: group.id });
}
