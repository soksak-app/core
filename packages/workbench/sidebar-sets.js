// Creating, editing, and deleting the sidebar set list (docs/spec/settings.md).
//
// Takes a list and returns a new list. The set() of the settings stores it. The received list is not changed.
import { LINK_PLACES, scalarLength, SET_TITLE_LIMIT, WINDOW_SIDES } from "@soksak/plugin-api";
import { stateCards } from "./layout-tree.js";

const LAYOUTS = ["list", "tabs"];

/**
 * The cards that chose the set, counted per space of each project in project and space order: [{project, projectTitle, space, spaceTitle, cards}].
 * A card chose a set when one of its sides stores it as its set (docs/spec/settings.md#stored-sets-and-links).
 */
export function cardChoices(projects, setId) {
  const out = [];
  for (const project of projects) {
    for (const space of project.spaces) {
      // default: a card without stored sidebars chooses no set.
      const cards = stateCards(space.layout.state).filter((card) => Object.values(card.data?.sidebars ?? {}).some((side) => side.set === setId)).length;
      if (cards > 0) out.push({ project: project.id, projectTitle: project.title, space: space.id, spaceTitle: space.title, cards });
    }
  }
  return out;
}

/** The sets that a card of a space of the projects chose. */
function chosenSets(projects) {
  const chosen = new Set();
  for (const project of projects) {
    for (const space of project.spaces) {
    // default: a card without stored sidebars chooses no set.
    for (const card of stateCards(space.layout.state)) for (const side of Object.values(card.data?.sidebars ?? {})) if (side.set !== undefined) chosen.add(side.set);
    }
  }
  return chosen;
}

/**
 * Appends a set with the title (the Korean text for "new set"), the layout list, and no sections at the end. The id is the smallest set-<n> that
 * no set and no card of the projects uses, so a deleted set that a card still names does not come back as a new set.
 */
export function createSet(sets, projects) {
  const used = new Set([...sets.map((s) => s.id), ...chosenSets(projects)]);
  let n = 1;
  while (used.has(`set-${n}`)) n++;
  return [...sets, { id: `set-${n}`, title: "새 세트", sections: [], layout: "list" }];
}

/** Changes the title or the layout of one set. changeRow changes the sections. */
export function updateSet(sets, id, change) {
  for (const key of Object.keys(change)) {
    if (!["title", "layout"].includes(key)) throw new Error(`set update has unknown field ${key}`);
  }
  const index = sets.findIndex((s) => s.id === id);
  if (index < 0) throw new Error(`unknown set ${id}`);
  const next = structuredClone(sets[index]);
  if (change.title !== undefined) {
    if (typeof change.title !== "string" || scalarLength(change.title) < 1 || scalarLength(change.title) > SET_TITLE_LIMIT) {
      throw new Error(`set title must be 1 to ${SET_TITLE_LIMIT} characters`);
    }
    next.title = change.title;
  }
  if (change.layout !== undefined) {
    if (!LAYOUTS.includes(change.layout)) throw new Error(`set layout must be ${LAYOUTS.join(" or ")}`);
    next.layout = change.layout;
  }
  return sets.map((s, i) => (i === index ? next : s));
}

/**
 * Changes one section row of a set (sidebar section in docs/spec/settings.md).
 *
 *   remove  removes the row index
 *   add     appends section at the end
 *
 * registered holds the registered section ids in the order of plugins and declarations. A section that is not registered, or that the
 * set already has, is rejected.
 */
export function changeRow(sets, id, { action, index, section }, registered) {
  const at = sets.findIndex((s) => s.id === id);
  if (at < 0) throw new Error(`unknown set ${id}`);
  const rows = [...sets[at].sections];
  const row = () => {
    if (!Number.isInteger(index) || index < 0 || index >= rows.length) throw new Error(`set ${id} has no row ${index}`);
  };
  if (action === "remove") {
    row();
    rows.splice(index, 1);
  } else if (action === "add") {
    if (!registered.includes(section)) throw new Error(`unknown section ${section}`);
    if (rows.includes(section)) throw new Error(`section ${section} is already in set ${id}`);
    rows.push(section);
  } else {
    throw new Error(`unknown row action ${action}`);
  }
  return sets.map((s, i) => (i === at ? { ...structuredClone(s), sections: rows } : s));
}

/**
 * Returns the link list with one sidebar choice changed (sidebar choice in docs/spec/settings.md).
 * choice is a set id or off. When plugin is null, it is the general choice of a side.
 */
export function chooseLink(links, place, plugin, choice) {
  if (!LINK_PLACES.includes(place)) throw new Error(`unknown place ${place}`);
  const general = WINDOW_SIDES.includes(place);
  if (general ? plugin !== null : plugin === null) throw new Error(`invalid plugin for ${place}`);
  if (choice === "inherit") throw new Error(`${place} has no inherit choice`);
  const rest = links.filter(link => !(link.place === place && link.plugin === plugin));
  return choice === "off" ? rest : [...rest, { place, plugin, set: choice }];
}

/**
 * Returns the set that the sidebar shows. It is null when there is none or when it is disabled.
 * The links of the general window, the plugin window, and the four sides of a card are chosen independently.
 */
export function resolveSidebar(links, sets, place, plugin) {
  const chosen = links.find(link => link.place === place && link.plugin === plugin);
  if (!chosen) return null;
  const set = sets.find((s) => s.id === chosen.set);
  if (!set) throw new Error(`link points at a set that is gone: ${chosen.set}`);
  return set;
}

/** Removes a set together with the links that point to it. */
export function deleteSet(sets, links, id) {
  if (!sets.some((s) => s.id === id)) throw new Error(`unknown set ${id}`);
  return { sets: sets.filter((s) => s.id !== id), links: links.filter((l) => l.set !== id) };
}
