// The page Sidebar sets of the settings tab: the list of the sets, the confirmation of a removal, and the editor of one set
// (docs/spec/settings.md#stored-sets-and-links). The components of the set draw the page; this module gives them the state, the sections
// and the warnings of each set. Every change runs a declared core command of the sets, and the scope of a change is the scope the tab shows.
import { pluginUnits } from "./environment.js";
import { missingGroups, pluginRowsNow } from "./missing-plugins.js";
import { hasSection, section, sectionNames } from "./registry.js";
import { appliedChip, setList, setRow } from "./settings-components.js";
import { state, shownValue, writeScope, isOverridden, projectTitle } from "./settings-state.js";
import * as projects from "./projects.js";
import { settingProject } from "./settings.js";
import { cardChoices } from "./sidebar-sets.js";

/**
 * The names of the places that use a set: the sides and the plugin windows in link order, then the cards that chose it per space, of the
 * projects that the shown scope covers: every project without its own sets for the common scope, the selected project for the project scope
 * (docs/spec/settings.md#stored-sets-and-links).
 */
function usesOf(setId) {
  const names = [];
  for (const link of shownValue("links")) {
    if (link.set !== setId) continue;
    names.push(linkName(link));
  }
  const common = writeScope() === "common";
  // default: a project without stored settings overrides no set, so the common links cover it.
  const covered = projects.all().filter((project) => (common ? !Object.hasOwn(project.settings ?? {}, "sets") : project.id === settingProject()));
  for (const use of cardChoices(covered, setId)) {
    names.push(`${common ? `${use.projectTitle} · ` : ""}${use.spaceTitle} 카드 ${use.cards}개`);
  }
  return names;
}

/** The name of a link's place for the line Used by (docs/spec/settings.md#stored-sets-and-links). */
const SIDE_LABEL = { left: "왼쪽", right: "오른쪽", top: "위", bottom: "아래" };
function linkName(link) {
  // default: a place without a side label is shown as its place.
  if (link.plugin === null) return SIDE_LABEL[link.place] ?? link.place;
  const [, side] = link.place.split("-");
  const name = pluginNameOf(link.plugin);
  // default: a side without a label is shown as its name.
  return `${name} 창 ${SIDE_LABEL[side] ?? side}`;
}

/** The name of a plugin of this window, or its id when the plugin is not loaded. */
// default: a plugin that is not loaded is named by its id.
const pluginNameOf = (id) => pluginUnits().find((unit) => unit.id === id)?.name ?? id;

/**
 * The view of a set for its components: each section with its label and, when its plugin is not loaded, the missing form that names the
 * plugin (docs/spec/plugins.md#missing-plugins).
 */
function viewOf(set) {
  const sections = set.sections.map((id) => {
    if (hasSection(id)) return { id, label: sectionNames([id])[0], missing: null };
    const [group] = missingGroups([id], pluginRowsNow());
    return { id, label: id, missing: `${group.name}(${group.id}) 플러그인 필요` };
  });
  return { ...set, sections };
}

/** The registered sections that the set does not contain, grouped by their plugin in plugin and declaration order. */
function remainingOf(view) {
  const contained = new Set(view.sections.map((item) => item.id));
  const remaining = [];
  for (const unit of pluginUnits()) {
    for (const id of unit.sections) {
      if (!contained.has(id)) remaining.push({ id, label: section(id).name, plugin: unit.id });
    }
  }
  return remaining;
}

/** The row of one set of the list, drawn again alone when its set changes (docs/spec/settings.md#stored-sets-and-links). */
export function setRowOf(set) {
  const view = viewOf(set);
  return setRow({
    set: view, usedBy: usesOf(set.id), editing: state.editing === set.id,
    confirming: state.confirm !== null && state.confirm.kind === "set" && state.confirm.id === set.id,
    scope: writeScope(),
  });
}

/**
 * SetList of the page Sidebar sets: the list of the sets, the editor of the set in edit under its row, the button New set, and the override
 * chip of the sets (docs/spec/settings.md#sidebar-sets). The page draws it as the SetList item of its declaration.
 */
export function setsList() {
  const sets = shownValue("sets");
  if (state.editing !== null && !sets.some((set) => set.id === state.editing)) state.editing = null;
  const views = sets.map(viewOf);
  const confirming = state.confirm !== null && state.confirm.kind === "set" ? state.confirm.id : null;
  const list = setList({
    sets: views, editingId: state.editing, confirmingId: confirming, usedBy: usesOf,
    remainingOf, scope: writeScope(),
    emptyLine: "세트가 없다. 새 세트를 만들어 사이드바에 보여 줄 섹션을 고른다.",
  });
  if (state.scope === "common" && isOverridden("sets")) {
    list.append(appliedChip({ text: `${projectTitle()}: 세트 ${sets.length}개`, key: "applied:sets" }));
  }
  return list;
}
