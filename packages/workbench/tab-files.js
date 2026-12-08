// The tab files of the surfaces tab-files/<surface>/ (docs/spec/native-surfaces.md#data-files, docs/spec/projects.md#persistence): the data
// files that a view names with tab true live as long as the tab state of its surface, so the page removes the folder of a surface on the paths
// that remove the entry of its tab state. F2043 Red: the decisions and the store name their form and remove nothing.

/**
 * The decisions of the tab files over the surfaces that the store lists. A decision returns the actions that the page runs, in order:
 *   {type: "remove", surface}             remove the folder of surface (workspace tabFilesRemove);
 *   {type: "event", level, event, fields} an event of the page log.
 */
export function tabFilesCore() {
  return {
    /** The removals of the listed surfaces that are a dropped tab or a tab overlay of one. */
    dropped: (listed, tabs) => {
      void listed;
      void tabs;
      return [];
    },
    /** The removals of the listed surfaces that kept(id) does not keep, each after its orphan event. */
    reconcile: (listed, kept) => {
      void listed;
      void kept;
      return [];
    },
  };
}

/** Creates the tab files over store, which has tabFiles(), tabFilesRemove(surface) and tabFilesMove(surface, to). */
export function createTabFiles({ store }) {
  void store;
  return {
    /** Removes the folders of the dropped tabs and of their tab overlays after the layout write that drops them is confirmed. */
    async removeAfter(layoutWrite, tabs) {
      void tabs;
      await layoutWrite;
    },
    /** Removes the folder of each listed surface that kept(id) does not keep (storedSurfaceKept of section-surfaces.js). */
    async reconcile(kept) {
      void kept;
    },
    /** Removes the folder of a modal that ended, whose tab state ends with it. */
    async ended(surface) {
      void surface;
    },
    /** Moves the folder of a modal to the tab that core.modal.place makes of it, before the modal ends. */
    async move(surface, to) {
      void surface;
      void to;
    },
  };
}
