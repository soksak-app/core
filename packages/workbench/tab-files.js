// The tab files of the surfaces tab-files/<surface>/ (docs/spec/native-surfaces.md#data-files, docs/spec/projects.md#persistence): the data
// files that a view names with tab true live as long as the tab state of its surface, so the page removes the folder of a surface on the paths
// that remove the entry of its tab state: after the layout write that drops its tab, with the folders of the tab overlays of that tab, at the
// end of a modal, and by the reconciliation at load. core.modal.place moves the folder of a modal to its new tab.

import { emitEvent } from "./page-log.js";

/** Whether the surface id is a tab overlay of one of the tabs, `overlay/<tab id>/<overlay>`, whose last "/" ends the tab id. */
function overlayOfOne(surface, tabs) {
  if (!surface.startsWith("overlay/")) return false;
  const end = surface.lastIndexOf("/");
  return end > "overlay/".length && tabs.has(surface.slice("overlay/".length, end));
}

/**
 * The decisions of the tab files over the surfaces that the store lists. A decision returns the actions that the page runs, in order:
 *   {type: "remove", surface}             remove the folder of surface (workspace tabFilesRemove);
 *   {type: "event", level, event, fields} an event of the page log.
 */
export function tabFilesCore() {
  return {
    /** The removals of the listed surfaces that are a dropped tab or a tab overlay of one. */
    dropped: (listed, tabs) => {
      const gone = new Set(tabs);
      return listed.filter((surface) => gone.has(surface) || overlayOfOne(surface, gone)).map((surface) => ({ type: "remove", surface })); // default: folders unrelated to dropped tabs remain stored.
    },
    /** The removals of the listed surfaces that kept(id) does not keep, each after its orphan event. */
    reconcile: (listed, kept) => listed.filter((surface) => !kept(surface)).flatMap((surface) => [
      { type: "event", level: "info", event: "workbench.tab.files.orphan", fields: { surface } },
      { type: "remove", surface },
    ]),
  };
}

/** Creates the tab files over store, which has tabFiles(), tabFilesRemove(surface) and tabFilesMove(surface, to). */
export function createTabFiles({ store }) {
  const core = tabFilesCore();
  // The moves that have not ended, by the surface that takes the folder, so a tab file call of that surface runs after its move.
  const moving = new Map();

  // Runs the actions of a decision: the events first in their order, and the removals of the folders together.
  async function perform(actions) {
    const removals = [];
    for (const action of actions) {
      // events: workbench.tab.files.orphan
      if (action.type === "event") emitEvent(action.level, action.event, action.fields);
      else if (action.type === "remove") removals.push(store.tabFilesRemove(action.surface));
      else throw new Error(`tab files action ${action.type} is not declared`);
    }
    await Promise.all(removals);
  }

  return {
    /** Removes the folders of the dropped tabs and of their tab overlays after the layout write that drops them is confirmed. */
    async removeAfter(layoutWrite, tabs) {
      await layoutWrite;
      await perform(core.dropped(await store.tabFiles(), tabs));
    },
    /** Removes the folder of each listed surface that kept(id) does not keep (storedSurfaceKept of section-surfaces.js). */
    async reconcile(kept) {
      await perform(core.reconcile(await store.tabFiles(), kept));
    },
    /** Removes the folder of a modal that ended, whose tab state ends with it. */
    async ended(surface) {
      await store.tabFilesRemove(surface);
    },
    /** Moves the folder of a modal to the tab that core.modal.place makes of it, before the modal ends. */
    async move(surface, to) {
      const moved = store.tabFilesMove(surface, to);
      const ended = moved.then(() => {}, () => {});
      moving.set(to, ended);
      ended.then(() => { if (moving.get(to) === ended) moving.delete(to); });
      await moved;
    },
    /** Resolves when the move of a folder to surface that started before has ended, so the files of surface are in their folder. */
    // default: a surface that takes no folder has no move to wait for.
    ready: (surface) => moving.get(surface) ?? Promise.resolve(),
  };
}
