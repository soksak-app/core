// The window interface that asks the native host for window and project folder operations.
//
// The runtime module of a native application exports this interface as `windows`. The browser
// runtime implements the same interface with browser APIs.

export function hostWindows(host) {
  return {
    /** Provides the new folder creation and folder selection dialogs. */
    createsFolders: true,
    /** Provides the Git repository import: the host clones the address into the target folder and answers the target's identity. */
    clonesRepositories: true,
    /** Clones a Git repository. onLine receives each output line of git while the clone runs; the subscription ends with the call. */
    cloneProject: async (request, onLine) => {
      const off = await host.on("project-clone", ({ line }) => onLine(line));
      try { return await host.call("projectClone", request); } finally { if (typeof off === "function") off(); }
    },
    newWindow: (cids) => host.call("windowNew", undefined, { cids }),
    onActivate: (fn) => host.on("project-activate", fn),
    onCloseRequest: (fn) => host.on("project-close-request", fn),
    /** The main page calls it before it registers or raises a surface. It returns after the host cleaned up the state of the previous page. */
    ready: () => host.call("windowReady"),
    close: (cids) => host.call("windowClose", undefined, { cids }),
    /** Receives a window close request and reports that the window was not closed because it keeps a modified tab. The host finishes the termination that the request started. */
    closeKept: (cids) => host.call("windowCloseKept", undefined, { cids }),
    /** The current size and position of the window. */
    state: () => host.call("windowState"),
    folder: (root) => host.call("projectFolder", root),
    chooseFolder: () => host.call("folderChoose"),
    /** Shows the save panel with the suggested name and answers the absolute path that the person chose, or null when the person cancelled. Creates nothing. */
    saveFolder: (request) => host.call("folderSave", request),
    createFolder: (request) => host.call("projectCreate", request),
    /**
     * Opens a project. The host decides from the window ownership whether to open it in this window,
     * and returns `{ local, staged }` to identify local ownership and a new reservation.
     */
    openProject: ({ id, root, separate, geometry }, cids) =>
      host.call("projectOpen", { id, root, separate, geometry }, { cids }),
    /** Publishes the project whose data context the main page has installed. */
    projectShown: (project) => host.call("projectShown", { project: project === null ? null : {
      id: project.id, root: project.root, title: project.title,
    } }),
    releaseProject: (id, cids) => host.call("projectRelease", id, { cids }),
    /** Asks another window that shows the project whether the project may be removed, and fulfills with true if it may be removed. */
    askRemoveProject: (id, cids) => host.call("projectRemoveAsk", id, { cids }),
    onRemoveProjectRequest: (fn) => host.on("project-remove-request", fn),
    answerRemoveProject: (id, allowed) => host.call("projectRemoveAnswer", { id, allowed }),
    /** Publishes the activities of the spaces of a project that this window holds (docs/spec/activity.md#activity-of-a-project). */
    projectActivity: ({ id, spaces }) => host.call("projectActivity", { id, spaces }),
    /** Receives the record {revision, projects} of the project activities of the application at each change and at windowReady. */
    onProjectActivity: (fn) => host.on("project-activity", fn),
  };
}
