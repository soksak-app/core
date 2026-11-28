// The replies of the plugin page that the page-wire tests of the plugin page declare with wire.declareReply. Each value names its source in
// a comment: "fixture" is a field of a manifest under e2e/fixtures (memory-saver/unload-probe/plugin.json and save-close/probe/plugin.json,
// whose maker is "soksak fixtures"), and "shared" is a value of the shared case library-plugins-list at 1d0e832fd. No fixture plugin is
// named db, tty, kept, lone or plain, so the scenario identities, their versions and their sidecars keep the shared case values. The
// plugin index and the installed state are not declared: a recording reads them from its own host state.

// shared: the core version of the plugin page, which the update state reports as current.
const CORE = "0.0.24";

// shared: the index of the plugin page, the five scenario plugins of library-plugins-list. maker is the fixture maker.
const MAKER = "soksak fixtures"; // fixture
const REGISTRY = "file:///registry/index.json"; // shared
function entry(id, package_, name, description, repository, versions) {
  return { id, package: package_, name, description, license: "MIT", repository, maker: MAKER, categories: [], updated: "2026-11-01", installs: 7, versions }; // license, updated, installs, categories: shared
}
function release(version, engines, sidecars) {
  return { version, release: { url: `https://example.test/${version}.tgz`, sha256: "0".repeat(64) }, engines: { soksak: engines }, sidecars, plugins: {} }; // shared
}
const index = {
  plugins: [
    entry("db", "@x/db", "DB", "데이터베이스 표면.", "https://example.test/db", [release("2.0.0", CORE, { "@x/db": "^1.0.0" })]),
    entry("tty", "@x/tty", "터미널", "명령을 실행하는 표면.", "https://example.test/tty", [release("0.1.0", CORE, { "@scope/sidecar-probe": "^0.1.0" }), release("0.2.0", CORE, { "@scope/sidecar-probe": "^0.1.0" })]),
    entry("kept", "@x/kept", "kept", "", "https://example.test/kept", [release("3.0.0", "0.0.30", {})]),
    entry("lone", "@x/lone", "lone", "", "https://example.test/lone", [release("1.0.0", "0.0.30", {})]),
    entry("plain", "@x/plain", "plain", "", "https://example.test/plain", [release("1.0.0", CORE, {})]),
  ],
  revoked: { plugins: [] }, // shared
};
const installed = {
  format: 3, // shared
  plugins: {
    tty: { version: "0.1.0", path: "plugins/tty/0.1.0", enabled: true, sidecars: { "@scope/sidecar-probe": "^0.1.0" } }, // shared
    kept: { version: "2.0.0", path: "plugins/kept/2.0.0", enabled: true, sidecars: {} }, // shared
    plain: { version: "1.0.0", path: "plugins/plain/1.0.0", enabled: false, sidecars: {} }, // shared
    db: { version: "2.0.0", path: "plugins/db/2.0.0", enabled: true, sidecars: { "@x/db": "^1.0.0" } }, // shared
  },
  sidecars: { "@scope/sidecar-probe": { version: "0.1.2", path: "sidecars/scope-sidecar-probe/0.1.2/darwin-arm64" } }, // shared
};
const held = [
  { plugin: "plain", action: "enable", version: "1.0.0", error: "plugin plain 1.0.0: sidecar @x/plain 0.2.0 waits for the end of its running service unknown", sidecars: [{ sidecar: "@x/plain", planned: "0.2.0", running: null, sessions: null }] }, // shared
  { plugin: "tty", action: "update", version: "0.2.0", error: "plugin tty 0.2.0: sidecar @scope/sidecar-probe 0.1.3 waits for the end of its running service 0.1.2", sidecars: [{ sidecar: "@scope/sidecar-probe", planned: "0.1.3", running: "0.1.2", sessions: 2 }] }, // shared
];

/** The reply of pluginsState after the install of db: the index, the installed state and the held operations (shared). */
export const pluginsStateAfterInstall = {
  result: { core: CORE, registry: REGISTRY, index, folders: 4, installed, firstRun: false, starter: null, held }, // shared
};

/** The reply of pluginsRun install of db at version 2.0.0, whose sidecar is at 1.0.1. */
export const installDb = {
  result: {
    plugin: { version: "2.0.0", path: "plugins/db/2.0.0", enabled: true, sidecars: { "@x/db": "^1.0.0" } }, // shared
    sidecars: { "@x/db": "1.0.1" }, // shared
  },
};

/** The reply of appUpdateState: the core version is current and no update is available. */
export const appUpdateState = { result: { version: CORE, available: null } }; // shared
