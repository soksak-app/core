// The replies of the plugin page that the page-wire tests of the plugin page declare with wire.declareReply. Each value names its source in
// a comment: "fixture" is a field of a manifest under e2e/fixtures (memory-saver/unload-probe/plugin.json and save-close/probe/plugin.json,
// whose maker is "soksak fixtures"), and "shared" is a value of the shared case library-plugins-list at 1d0e832fd. No fixture plugin is
// named db, tty, kept, lone or plain, so the scenario identities, their versions and their sidecars keep the shared case values. The
// plugin index and the installed state are not declared: a recording reads them from its own host state.

// shared: the core version of the plugin page, which the update state reports as current.
const CORE = "0.0.24";

/** The reply of pluginsRun install of db at version 2.0.0, whose sidecar is at 1.0.1. */
export const installDb = {
  result: {
    plugin: { version: "2.0.0", path: "plugins/db/2.0.0", enabled: true, sidecars: { "@x/db": "^1.0.0" } }, // shared
    sidecars: { "@x/db": "1.0.1" }, // shared
  },
};

/** The reply of appUpdateState: the core version is current and no update is available. */
export const appUpdateState = { result: { version: CORE, available: null } }; // shared
