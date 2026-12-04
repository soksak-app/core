// The tab actions that the loaded plugins declare in tabActions (docs/spec/plugins.md#tab-actions): which actions stand on a tab, and the
// params of the tab that an action opens. Core draws and runs them from the declarations alone, so no page of a plugin takes part.

/**
 * The declared actions of the loaded plugins units, each {action, plugin, label, on, open} with action <plugin>.<id>, in the order of
 * the plugin ids and, for one plugin, in the order of its list.
 */
export function declaredTabActions(units) {
  return [...units].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
    .flatMap((unit) => unit.tabActions.map(({ id, label, on, open }) => ({ action: `${unit.id}.${id}`, plugin: unit.id, label, on, open })));
}

/**
 * The actions of declared that stand on a tab whose plugin lists categories and whose program state is program, or null for none, as
 * {action, label} in their order: the plugin lists the category of the action, and an action with apps needs the app of the program
 * state in its list.
 */
export function actionsOnTab(declared, categories, program) {
  return declared.filter(({ on }) => categories.includes(on.category) &&
    // default: an action without apps stands on every tab of its category.
    (on.apps === undefined || (program !== null && program.app !== null && on.apps.includes(program.app))))
    .map(({ action, label }) => ({ action, label }));
}

/** The params of the tab that an action opens from the tab tab: each member of open.params, which is "$tab", takes the id of the tab. */
export function tabActionParams(open, tab) {
  return Object.fromEntries(Object.keys(open.params).map((name) => [name, tab]));
}
