// The list of installed plugins and their operations (Plugin screen in docs/spec/installation.md).
import test from "node:test";
import assert from "node:assert/strict";
import { host, selectPageWire } from "@soksak/runtime";
import { createPluginOperations, pluginRows } from "../plugin-operations.js";

// The host calls of a test are answered by its page-wire case (docs/spec/cases/page-wire/README.md); the operations read the host of the
// runtime that the test selected.
let wire;
/** Selects the case plugin-operations-<name>, declares the replies that its calls need, and returns the host of the page. */
function open(name, replies = {}) {
  wire = selectPageWire(`plugin-operations-${name}`);
  for (const [key, reply] of Object.entries(replies)) wire.declareReply(key, reply);
  return host;
}
/** The calls of the page as [name] or [name, payload]. */
const sent = (from = 0) => wire.calls.slice(from).map(({ name, payload }) => (payload === undefined ? [name] : [name, payload]));

const loaded = [
  { id: "tty", name: "터미널", description: "터미널 표면.", version: "0.1.0", dependencies: {} },
  { id: "notes", name: "노트", description: "노트 목록.", version: "1.0.0", dependencies: {} },
  { id: "gone", name: "지운 것", description: "지운 플러그인.", version: "1.0.0", dependencies: {} },
];

// The fields of a plugin entry of the registry index of format 3 beside its versions (docs/spec/installation.md#registry-index).
const listing = (maker = "soksak") => ({ maker, categories: [], updated: "2026-11-01", installs: 7 });
const entry = (id, name, versions) => ({ id, package: `plugin-${id}`, name, description: `${name} 설명.`, ...listing(), versions: versions.map((version) => ({ version, engines: { soksak: "*" }, sidecars: {}, plugins: {} })) });

const state = {
  core: "0.0.24",
  registry: "file:///registry/index.json",
  index: { plugins: [entry("tty", "Terminal", ["0.1.0", "0.10.0", "0.9.0"]), entry("db", "DB", ["2.0.0"]), entry("off", "Off", ["1.0.0"])],
    revoked: { plugins: [], sidecars: [], core: [] } },
  installed: {
    format: 2,
    plugins: {
      tty: { version: "0.1.0", enabled: true, sidecars: {} },
      notes: { version: "1.1.0", enabled: true, sidecars: {} },
      off: { version: "1.0.0", enabled: false, sidecars: {} },
      fresh: { version: "0.1.0", enabled: true, sidecars: {} },
    },
    sidecars: {},
  },
};

// The core version and the registries that the plugin state reads of the page-wire cases name.
const CORE = "0.0.24";
const REGISTRY = "file:///registry/index.json";
const STARTER_REGISTRY = "https://soksak-app.github.io/registry/index.json";
const NO_REVOKED = { plugins: [], sidecars: [], core: [] };
/** An installed plugin of the installed state (docs/spec/installation.md). */
const installed = (version, enabled = true) => ({ version, enabled, sidecars: {} });
/** The reply of a plugin state read: the core version, then the members that the host reports. */
const readState = (members) => ({ result: { core: CORE, ...members } });
/** The reply of a plugin operation: the plugin that it changed, at its version. */
const runReply = (version, enabled = true) => ({ result: { plugin: installed(version, enabled), sidecars: {} } });
/** A plugin state read in the member order of the cases: the registry and index of `state` unless given, then the folders and the installed state. */
const stateOf = ({ registry = state.registry, index = state.index, folders, installed = state.installed }) => ({ core: CORE, registry, index, folders, installed });
/** The state read of the window that lists the plugins of `state` with four plugin folders. */
const listed = { result: stateOf({ folders: 4 }) };
/** The state read after the plugin folders of tty and db are installed at versions that the registry lists newer. */
const updatable = { result: stateOf({ folders: 2, installed: { format: 2, plugins: { tty: installed("0.1.0"), db: installed("1.0.0") }, sidecars: {} } }) };
/** The held update of tty, which waits for the end of the running sidecar service 0.1.0. */
const heldUpdate = {
  plugin: "tty", action: "update", version: "0.10.0",
  error: "plugin tty 0.10.0: sidecar @scope/sidecar-probe 0.2.0 waits for the end of its running service 0.1.0",
  sidecars: [{ sidecar: "@scope/sidecar-probe", planned: "0.2.0", running: "0.1.0", sessions: 1 }],
};
/** The state read of the window with tty installed at the version named, and the held operations that the state lists. */
const heldRead = (version, held) => readState({
  registry: REGISTRY, index: { plugins: [entry("tty", "Terminal", ["0.1.0", "0.10.0"])], revoked: NO_REVOKED }, folders: 1,
  installed: { format: 3, plugins: { tty: installed(version) }, sidecars: {} }, firstRun: false, starter: null, held,
});

test("plugin rows report loaded surface compositions before any tab is open", { timeout: 5000 }, () => {
  const units = [
    { ...loaded[0], surface: true, composition: "view" },
    loaded[1],
  ];
  const compositions = (rows) => rows.map(({ id, composition }) => ({ id, composition }));
  assert.deepEqual(compositions(pluginRows(units, state, new Set())), [
    { id: "db", composition: null },
    { id: "fresh", composition: null },
    { id: "notes", composition: null },
    { id: "off", composition: null },
    { id: "tty", composition: "view" },
  ], "the plugin status omits the surface kind of a view without a tab");
  assert.deepEqual(compositions(pluginRows(units, null, new Set())), [
    { id: "notes", composition: null },
    { id: "tty", composition: "view" },
  ], "a window without a native host must report the same loaded declaration");
});

test("plugin rows join loaded, installed and registry plugins by id with their states", () => {
  assert.deepEqual(pluginRows(loaded, state, new Set()), [
    { id: "db", name: "DB", description: "DB 설명.", package: "plugin-db", state: "available", composition: null, installed: null, latest: "2.0.0", incompatible: false, sidecars: [], dependencies: [], needs: [], maker: "soksak", categories: [], updated: "2026-11-01", installs: 7 },
    { id: "fresh", name: "fresh", description: "", package: null, state: "reload", composition: null, installed: { version: "0.1.0", enabled: true }, latest: null, incompatible: false, sidecars: [], dependencies: null, needs: null, maker: null, categories: null, updated: null, installs: null },
    { id: "gone", name: "지운 것", description: "지운 플러그인.", package: null, state: "reload", composition: null, installed: null, latest: null, incompatible: false, sidecars: [], dependencies: null, needs: null, maker: null, categories: null, updated: null, installs: null },
    { id: "notes", name: "노트", description: "노트 목록.", package: null, state: "reload", composition: null, installed: { version: "1.1.0", enabled: true }, latest: null, incompatible: false, sidecars: [], dependencies: null, needs: null, maker: null, categories: null, updated: null, installs: null },
    { id: "off", name: "Off", description: "Off 설명.", package: "plugin-off", state: "disabled", composition: null, installed: { version: "1.0.0", enabled: false }, latest: "1.0.0", incompatible: false, sidecars: [], dependencies: [], needs: [], maker: "soksak", categories: [], updated: "2026-11-01", installs: 7 },
    { id: "tty", name: "터미널", description: "터미널 표면.", package: "plugin-tty", state: "loaded", composition: null, installed: { version: "0.1.0", enabled: true }, latest: "0.10.0", incompatible: false, sidecars: [], dependencies: [], needs: [], maker: "soksak", categories: [], updated: "2026-11-01", installs: 7 },
  ]);
});

// The package of a row is the package of its registry entry, which the browse row shows as its meta (docs/spec/settings.md#browse).
test("a plugin row carries the package of its registry entry, or null when the registry lists none", () => {
  const rows = pluginRows(loaded, state, new Set());
  assert.equal(rows.find((row) => row.id === "db").package, "plugin-db");
  assert.equal(rows.find((row) => row.id === "tty").package, "plugin-tty");
  assert.equal(rows.find((row) => row.id === "fresh").package, null);
});

test("the latest version of a row is the newest version whose range contains the running core, and a plugin without one is incompatible", { timeout: 5000 }, () => {
  const ranged = (id, versions) => ({ id, package: `plugin-${id}`, name: id, description: `${id} 설명.`, ...listing(),
    versions: versions.map(([version, range, sidecars = {}]) => ({ version, engines: { soksak: range }, sidecars, plugins: {} })) });
  const running = {
    core: "0.0.24",
    registry: "file:///registry/index.json",
    index: { plugins: [
      ranged("pad", [["0.0.4", ">=0.0.18", { "@x/old": "^0.0.1" }], ["0.0.7", "^0.0.21", { "@x/old": "^0.0.2" }], ["0.0.9", "^0.0.24", { "@x/new": "^0.0.8" }]]),
      ranged("sheet", [["0.0.5", "0.0.21"], ["0.0.6", "0.0.23"]]),
    ], revoked: { plugins: [{ id: "pad", version: "0.0.4", reason: "r" }], sidecars: [], core: [] } },
    installed: { format: 3, plugins: { pad: { version: "0.0.3", enabled: true, sidecars: {} } }, sidecars: {} },
  };
  const rows = pluginRows([], running, new Set());
  assert.deepEqual(rows.map((row) => [row.id, row.latest, row.incompatible]), [["pad", "0.0.9", false], ["sheet", null, true]]);
  // An available plugin names the sidecars of the version that installation selects for the running core.
  const later = { ...running, index: { ...running.index, plugins: [ranged("pad", [["0.0.7", "^0.0.21", { "@x/old": "^0.0.2" }], ["0.0.9", "^0.0.24", { "@x/new": "^0.0.8" }], ["0.0.10", "^0.0.25", { "@x/next": "^0.0.9" }]])] },
    installed: { format: 3, plugins: {}, sidecars: {} } };
  assert.deepEqual(pluginRows([], later, new Set())[0].sidecars, [{ name: "@x/new", range: "^0.0.8", version: null }]);
  // An incompatible plugin that is neither installed nor loaded has no version to name sidecars from.
  assert.equal(rows.find((row) => row.id === "sheet").sidecars, null);
});

test("a row names the plugin dependencies of the registry version that installation selects, and refuses a version without them", () => {
  const needs = { ...state, index: { ...state.index, plugins: [{ id: "db", package: "plugin-db", name: "DB", description: "DB 설명.", ...listing(), versions: [
    { version: "2.0.0", engines: { soksak: "*" }, sidecars: {}, plugins: { "plugin-lone": "^1.0.0", "plugin-tty": "^0.1.0" } }] },
    // The plugins map names each dependency by its package, and the row names it by the id of the plugin with that package.
    ...["lone", "tty"].map((id) => ({ id, package: `plugin-${id}`, name: id, description: "Sample.", ...listing(), versions: [] }))] } };
  assert.deepEqual(pluginRows(loaded, needs, new Set()).find((row) => row.id === "db").dependencies, ["lone", "tty"]);
  // The registry index of format 3 gives each version its plugin dependencies (docs/spec/installation.md#registry-index).
  const earlier = { ...state, index: { ...state.index, plugins: [{ id: "db", package: "plugin-db", name: "DB", description: "DB 설명.", ...listing(), versions: [
    { version: "2.0.0", engines: { soksak: "*" }, sidecars: {} }] }] } };
  assert.throws(() => pluginRows(loaded, earlier, new Set()), /registry index: plugin db 2\.0\.0 has no plugins map of its plugin dependencies, it has undefined/);
});

test("a plugin state whose registry version has no plugins map is the failure of the state, which names the version", async () => {
  const operations = createPluginOperations({ host: open("index-form", { pluginsState: readState({ registry: REGISTRY, index: { plugins: [{ ...entry("db", "DB", ["2.0.0"]), versions: [{ version: "2.0.0", engines: { soksak: "*" }, sidecars: {} }] }], revoked: NO_REVOKED }, folders: 0, installed: starterInstalled() }) }), loaded: () => [], refused: () => new Set(), changed: () => {} });
  await operations.refresh();
  const status = operations.status();
  assert.deepEqual([status.error, status.plugins], ["registry index: plugin db 2.0.0 has no plugins map of its plugin dependencies, it has undefined", []]);
  await wire.finish();
});

test("a plugin whose every registry version is revoked is not offered, and an installed one keeps its row without an update", () => {
  const withdrawn = {
    core: "0.0.24",
    registry: "file:///registry/index.json",
    index: {
      plugins: [entry("appview", "AppView", ["0.0.2"]), entry("tty", "Terminal", ["0.1.0", "0.10.0"])],
      revoked: { plugins: [{ id: "appview", version: "0.0.2", reason: "fixture" }, { id: "tty", version: "0.10.0", reason: "fixture" }], sidecars: [], core: [] },
    },
    installed: { format: 2, plugins: { appview: { version: "0.0.2", enabled: true, sidecars: {} } }, sidecars: {} },
  };
  // The installed row keeps its version and has no latest version, so the update action is not offered for it.
  assert.deepEqual(pluginRows([], withdrawn, new Set()).map((row) => [row.id, row.state, row.latest]), [["appview", "reload", null], ["tty", "available", "0.1.0"]]);
  // Without an installed version, the plugin with only revoked versions has no row.
  const uninstalled = { ...withdrawn, installed: { ...withdrawn.installed, plugins: {} } };
  assert.deepEqual(pluginRows([], uninstalled, new Set()).map((row) => row.id), ["tty"]);
});

test("an installed plugin that the window refused has the state refused and does not wait for a page reload", async () => {
  assert.equal(pluginRows(loaded, state, new Set(["fresh"])).find((row) => row.id === "fresh").state, "refused");
  const operations = createPluginOperations({ host: open("refused", { pluginsState: { result: stateOf({ folders: 2, installed: { ...state.installed, plugins: { tty: installed("0.1.0"), fresh: installed("0.1.0") } } }) } }), loaded: () => [loaded[0]],
    refused: () => new Set(["fresh"]), changed: () => {} });
  await operations.refresh();
  assert.equal(operations.status().reload, false, "a refused plugin made the page wait for a reload, which reloads it again");
  await wire.finish();
});

test("a loaded plugin that was disabled after the window loaded waits for a page reload", () => {
  const disabled = { ...state, installed: { ...state.installed, plugins: { tty: { version: "0.1.0", enabled: false, sidecars: {} } } } };
  assert.equal(pluginRows([loaded[0]], disabled, new Set()).find((row) => row.id === "tty").state, "reload");
});

test("a row names its sidecars from the installed entry, else the registry version that installation selects, else the manifest", () => {
  const probe = "@scope/sidecar-probe";
  const withSidecars = {
    core: "0.0.24",
    registry: "file:///registry/index.json",
    index: { plugins: [{ id: "db", package: "plugin-db", name: "DB", description: "DB 설명.", ...listing(), versions: [
      { version: "1.0.0", engines: { soksak: "*" }, sidecars: { "@x/old": "1.0.0" }, plugins: {} },
      { version: "2.0.0", engines: { soksak: "*" }, sidecars: { "@x/db": "^1.0.0", "@a/b": "1.0.0" }, plugins: {} },
    ] }], revoked: { plugins: [], sidecars: [], core: [] } },
    installed: {
      format: 2,
      plugins: { tty: { version: "0.1.0", enabled: true, sidecars: { [probe]: "^0.1.0" } } },
      sidecars: { [probe]: { version: "0.1.2", path: "/config/sidecars/scope-sidecar-probe/0.1.2/darwin-arm64" } },
    },
  };
  const tty = { ...loaded[0], dependencies: { [probe]: "^0.1.0" } };
  const rows = pluginRows([tty], withSidecars, new Set());
  assert.deepEqual(rows.find((row) => row.id === "tty").sidecars, [{ name: probe, range: "^0.1.0", version: "0.1.2" }]);
  assert.deepEqual(rows.find((row) => row.id === "db").sidecars,
    [{ name: "@a/b", range: "1.0.0", version: null }, { name: "@x/db", range: "^1.0.0", version: null }]);
  // Without a host, it uses the dependencies of the loaded manifest.
  assert.deepEqual(pluginRows([tty], null, new Set())[0].sidecars, [{ name: probe, range: "^0.1.0", version: null }]);
});

test("without a host only the loaded plugins are listed, all loaded, and operations fail", async () => {
  let changes = 0;
  const operations = createPluginOperations({ host: null, loaded: () => loaded, refused: () => new Set(), changed: () => { changes++; } });
  await operations.refresh();
  assert.deepEqual(operations.status().plugins.map((row) => [row.id, row.state]), [["gone", "loaded"], ["notes", "loaded"], ["tty", "loaded"]]);
  await assert.rejects(operations.run("install", "db"), /plugin operations need a native host/);
  assert.equal(changes, 0);
});

test("status reports the installed plugins that the registry lists in a newer version", async () => {
  const operations = createPluginOperations({ host: open("updates", { pluginsState: listed }), loaded: () => loaded, refused: () => new Set(), changed: () => {} });
  await operations.refresh();
  assert.deepEqual(operations.status().updates, [{ id: "tty", installed: "0.1.0", latest: "0.10.0" }]);
  await wire.finish();
});

test("an operation is recorded as running before the host call and its result after it", async () => {
  const seen = [];
  const operations = createPluginOperations({ host: open("running", { pluginsState: [listed, listed, listed], pluginsRun: [runReply("1.0.0"), { error: "plugin db is not installed" }] }), loaded: () => loaded, refused: () => new Set(), changed: () => seen.push(operations.status().operation) });
  await operations.refresh();
  await operations.run("install", "db");
  await assert.rejects(operations.run("remove", "db"), /plugin db is not installed/);
  assert.deepEqual(sent(), [
    ["pluginsState"], ["pluginsRun", { action: "install", plugin: "db" }], ["pluginsState"],
    ["pluginsRun", { action: "remove", plugin: "db" }], ["pluginsState"],
  ]);
  assert.deepEqual(seen, [
    null,
    { action: "install", plugin: "db", state: "running", error: null },
    { action: "install", plugin: "db", state: "done", error: null },
    { action: "remove", plugin: "db", state: "running", error: null },
    { action: "remove", plugin: "db", state: "failed", error: "plugin db is not installed" },
  ]);
  assert.equal(operations.status().reload, true);
  await wire.finish();
});

test("status lists the held operations of the state, and a run with end passes end to the host", async () => {
  const operations = createPluginOperations({ host: open("held", { pluginsState: [heldRead("0.1.0", [heldUpdate]), heldRead("0.10.0", [])], pluginsRun: runReply("0.10.0") }), loaded: () => loaded, refused: () => new Set(), changed: () => {} });
  assert.deepEqual(operations.status().held, [], "a status before the first read lists held operations");
  await operations.refresh();
  assert.deepEqual(operations.status().held, [{
    plugin: "tty", action: "update", version: "0.10.0",
    error: "plugin tty 0.10.0: sidecar @scope/sidecar-probe 0.2.0 waits for the end of its running service 0.1.0",
    sidecars: [{ sidecar: "@scope/sidecar-probe", planned: "0.2.0", running: "0.1.0", sessions: 1 }],
  }]);
  await operations.run("update", "tty", true);
  assert.deepEqual(sent(), [["pluginsState"], ["pluginsRun", { action: "update", plugin: "tty", end: true }], ["pluginsState"]]);
  assert.deepEqual(operations.status().held, []);
  await wire.finish();
});

test("an unreadable registry index keeps the installed rows and an unreadable state lists none", async () => {
  const operations = createPluginOperations({ host: open("unreadable", { pluginsState: [readState({ registry: REGISTRY, index: { error: "/registry/index.json: no such file" }, folders: 4, installed: state.installed }), { error: "installed.json is not valid JSON" }] }), loaded: () => loaded, refused: () => new Set(), changed: () => {} });
  await operations.refresh();
  assert.equal(operations.status().error, "/registry/index.json: no such file");
  assert.deepEqual(operations.failure(), { kind: "index", message: "/registry/index.json: no such file" });
  assert.deepEqual(operations.status().plugins.map((row) => row.id), ["fresh", "gone", "notes", "off", "tty"]);
  await operations.refresh();
  assert.deepEqual(operations.failure(), { kind: "state", message: "installed.json is not valid JSON" });
  assert.deepEqual(operations.status().plugins, []);
  await assert.rejects(operations.run("rename", "db"), /unknown plugin action rename/);
  await wire.finish();
});

const starterIndex = { plugins: [], revoked: { plugins: [], sidecars: [], core: [] }, packs: [{ name: "starter", description: "Starter.", plugins: ["alpha", "beta"] }] };

/** The installed state of the first run and of the starter pack, with the plugins that are installed. */
const starterInstalled = (plugins = {}) => ({ format: 3, plugins, sidecars: {} });
/** The starter job of the installed state, at the phase named, from the registry of the pack. */
const starterJob = (phase, registry = REGISTRY) => ({ format: 1, state: phase, pack: "starter", registry, plugins: ["alpha", "beta"] });
/** The state read of the starter pack: the pack of the index, the folders, the installed plugins and the starter job. */
const starterRead = ({ registry = REGISTRY, folders, plugins, firstRun, starter = null }) =>
  readState({ registry, index: starterIndex, folders, installed: starterInstalled(plugins), firstRun, starter });
const onlyAlpha = { alpha: installed("1.0.0") };
const both = { alpha: installed("1.0.0"), beta: installed("1.0.0") };
const pendingJob = starterJob("pending");
const completeJob = starterJob("complete");

/** The plugin calls of the page in the calls of the wire so far, as the list of the plugin ids of the pluginsRun calls. */
const runs = () => wire.calls.filter(({ name }) => name === "pluginsRun").map(({ payload }) => payload.plugin);
const makeOperations = () => createPluginOperations({ host, loaded: () => [], refused: () => new Set(), changed: () => {} });

test("the first run installs the starter pack in its order and asks for a reload", async () => {
  open("starter-first-run", {
    pluginsState: [
      starterRead({ folders: 0, firstRun: true }),
      starterRead({ folders: 0, firstRun: true, starter: pendingJob }),
      starterRead({ folders: 1, plugins: onlyAlpha, firstRun: false, starter: pendingJob }),
      starterRead({ folders: 2, plugins: both, firstRun: false, starter: pendingJob }),
      starterRead({ folders: 2, plugins: both, firstRun: false, starter: completeJob }),
    ],
    pluginsStarter: [{ result: pendingJob }, { result: completeJob }],
    pluginsRun: runReply("1.0.0"),
  });
  const operations = makeOperations();
  await operations.refresh();
  assert.equal(await operations.installStarter("starter", null, () => assert.fail("nothing to log")), true);
  assert.deepEqual(wire.calls.filter(({ name }) => name === "pluginsRun").map(({ payload }) => payload),
    [{ action: "install", plugin: "alpha" }, { action: "install", plugin: "beta" }]);
  // After installed.json exists, the plugins are not installed again.
  assert.equal(await operations.installStarter("starter", null, () => {}), false);
  await wire.finish();
});

test("the first run installs nothing without a pack, a host state or a first run", async () => {
  open("starter-later-run", { pluginsState: starterRead({ folders: 0, firstRun: false }) });
  const operations = makeOperations();
  await operations.refresh();
  assert.equal(await operations.installStarter("starter", null, () => {}), false);
  assert.equal(await operations.installStarter(null, null, () => {}), false);
  const hostless = createPluginOperations({ host: null, loaded: () => [], refused: () => new Set(), changed: () => {} });
  assert.equal(await hostless.installStarter("starter", null, () => {}), false);
  await wire.finish();
});

test("the first run without a registry logs and a missing pack or unreadable index fails", async () => {
  const lines = [];
  const unset = createPluginOperations({ host: open("starter-no-registry", { pluginsState: readState({ registry: null, index: null, folders: 0, installed: starterInstalled(), firstRun: true, starter: null }) }), loaded: () => [], refused: () => new Set(), changed: () => {} });
  await unset.refresh();
  const shown = [];
  assert.equal(await unset.installStarter("starter", null, (line) => lines.push(line), (message) => shown.push(message)), false);
  assert.deepEqual(lines, ["first run: no registry is set; the starter pack starter was not installed"]);
  // A window without a plugin states the reason on the screen.
  assert.deepEqual(shown, ["플러그인 레지스트리가 없어 시작 플러그인 묶음 starter을 설치하지 못했습니다. sok registry use 로 레지스트리를 정한 뒤 다시 시작하세요."]);
  await wire.finish();
});

test("a first run that cannot read the registry starts the window without the pack and states why", async () => {
  const cases = [
    ["starter-no-pack", null, "the registry has no pack starter", {
      pluginsState: readState({ registry: REGISTRY, index: { plugins: [], packs: [] }, folders: 0, installed: starterInstalled(), firstRun: true, starter: null }),
    }],
    ["starter-index-error", null, "index.json: no such file or directory", {
      pluginsState: readState({ registry: REGISTRY, index: { error: "index.json: no such file or directory" }, folders: 0, installed: starterInstalled(), firstRun: true, starter: null }),
    }],
    // Without a network the default registry cannot be set.
    ["starter-offline", STARTER_REGISTRY, `${STARTER_REGISTRY}: cannot connect: offline`, {
      pluginsState: readState({ registry: null, index: null, folders: 0, installed: starterInstalled(), firstRun: true, starter: null }),
      pluginsUseRegistry: { error: `${STARTER_REGISTRY}: cannot connect: offline` },
    }],
  ];
  for (const [name, registry, error, replies] of cases) {
    const operations = createPluginOperations({ host: open(name, replies), loaded: () => [], refused: () => new Set(), changed: () => {} });
    await operations.refresh();
    const lines = [];
    const shown = [];
    assert.equal(await operations.installStarter("starter", registry, (line) => lines.push(line), (message) => shown.push(message)), false);
    assert.deepEqual(lines, [`first run: the starter pack starter was not installed: ${error}`]);
    assert.deepEqual(shown, [`시작 플러그인 묶음 starter을 설치하지 못했습니다 · ${error}.`]);
    await wire.finish();
  }
});

test("a first-run package-format failure preserves the error without promising network recovery", async () => {
  const formatError = "plugin.json: surface.module is required";
  const operations = createPluginOperations({ host: open("starter-format-failure", {
    pluginsState: [starterRead({ folders: 0, firstRun: true }), starterRead({ folders: 0, firstRun: true, starter: pendingJob }), starterRead({ folders: 0, firstRun: true, starter: pendingJob })],
    pluginsStarter: { result: pendingJob },
    pluginsRun: { error: formatError },
  }), loaded: () => [], refused: () => new Set(), changed: () => {} });
  await operations.refresh();
  const lines = [];
  const shown = [];
  assert.equal(await operations.installStarter("starter", null, (line) => lines.push(line), (message) => shown.push(message)), false);
  assert.deepEqual(lines, [`first run: the starter pack starter was not installed: ${formatError}`]);
  assert.deepEqual(shown, [`시작 플러그인 묶음 starter을 설치하지 못했습니다 · ${formatError}.`]);
  assert.ok(!shown[0].includes("연결된 뒤 다시 시작하면 다시 설치합니다"));
  await wire.finish();
});

test("a refused starter install keeps its text in operation, log, and display", async () => {
  // The host answers a failed call with a text, and the runtime of each application rejects with an Error that holds it, so the reason
  // is that text; the formatting of a rejection with a code and data is judged by test/error-text.test.mjs.
  const operations = createPluginOperations({ host: open("starter-install-refused", {
    pluginsState: [starterRead({ folders: 0, firstRun: true }), starterRead({ folders: 0, firstRun: true, starter: pendingJob }), starterRead({ folders: 0, firstRun: true, starter: pendingJob })],
    pluginsStarter: { result: pendingJob },
    pluginsRun: { error: "starter install refused" },
  }), loaded: () => [], refused: () => new Set(), changed: () => {} });
  await operations.refresh();
  const lines = [];
  const shown = [];
  assert.equal(await operations.installStarter("starter", null, (line) => lines.push(line), (message) => shown.push(message)), false);
  const reason = "starter install refused";
  assert.equal(operations.status().operation.error, reason);
  assert.deepEqual(lines, [`first run: the starter pack starter was not installed: ${reason}`]);
  assert.deepEqual(shown, [`시작 플러그인 묶음 starter을 설치하지 못했습니다 · ${reason}.`]);
  await wire.finish();
});

test("the first run sets the default registry of the environment before it installs the starter pack", async () => {
  open("starter-default-registry", {
    pluginsState: [
      readState({ registry: null, index: null, folders: 0, installed: starterInstalled(), firstRun: true, starter: null }),
      starterRead({ registry: STARTER_REGISTRY, folders: 0, firstRun: true }),
      starterRead({ registry: STARTER_REGISTRY, folders: 0, firstRun: true, starter: starterJob("pending", STARTER_REGISTRY) }),
      starterRead({ registry: STARTER_REGISTRY, folders: 1, plugins: onlyAlpha, firstRun: false, starter: starterJob("pending", STARTER_REGISTRY) }),
      starterRead({ registry: STARTER_REGISTRY, folders: 2, plugins: both, firstRun: false, starter: starterJob("pending", STARTER_REGISTRY) }),
      starterRead({ registry: STARTER_REGISTRY, folders: 2, plugins: both, firstRun: false, starter: starterJob("complete", STARTER_REGISTRY) }),
    ],
    pluginsUseRegistry: { result: { index: STARTER_REGISTRY } },
    pluginsStarter: [{ result: starterJob("pending", STARTER_REGISTRY) }, { result: starterJob("complete", STARTER_REGISTRY) }],
    pluginsRun: runReply("1.0.0"),
  });
  const operations = makeOperations();
  await operations.refresh();
  const registry = "https://soksak-app.github.io/registry/index.json";
  assert.equal(await operations.installStarter("starter", registry, () => assert.fail("nothing to log"), () => assert.fail("nothing to show")), true);
  assert.deepEqual(sent().filter(([method]) => method !== "pluginsState"), [
    ["pluginsUseRegistry", { index: registry }],
    ["pluginsStarter", { state: "pending", pack: "starter", registry,
      plugins: ["alpha", "beta"] }],
    ["pluginsRun", { action: "install", plugin: "alpha" }],
    ["pluginsRun", { action: "install", plugin: "beta" }],
    ["pluginsStarter", { state: "complete", pack: "starter", registry,
      plugins: ["alpha", "beta"] }],
  ]);
  await wire.finish();
});

test("a pending starter job resumes missing plugins after restart and stops enforcing after completion", async () => {
  open("starter-resume", {
    pluginsState: [
      starterRead({ folders: 0, firstRun: true }),
      starterRead({ folders: 0, firstRun: true, starter: pendingJob }),
      starterRead({ folders: 1, plugins: onlyAlpha, firstRun: false, starter: pendingJob }),
      starterRead({ folders: 1, plugins: onlyAlpha, firstRun: false, starter: pendingJob }),
      starterRead({ folders: 1, plugins: onlyAlpha, firstRun: false, starter: pendingJob }),
      starterRead({ folders: 2, plugins: both, firstRun: false, starter: pendingJob }),
      starterRead({ folders: 2, plugins: both, firstRun: false, starter: completeJob }),
      starterRead({ folders: 1, plugins: onlyAlpha, firstRun: false, starter: completeJob }),
    ],
    pluginsStarter: [{ result: pendingJob }, { result: completeJob }],
    pluginsRun: [runReply("1.0.0"), { error: "beta install failed once" }, runReply("1.0.0")],
  });
  // The case answers pluginsStarter with the pending job before the first plugin install: the job is durable first.
  const first = makeOperations();
  await first.refresh();
  assert.equal(await first.installStarter("starter", null, () => {}, () => {}), false);
  assert.equal(first.state().starter.state, "pending", "a failed plugin install must leave its job pending");
  assert.deepEqual(Object.keys(first.state().installed.plugins), ["alpha"]);

  const restarted = makeOperations();
  await restarted.refresh();
  assert.equal(restarted.state().firstRun, false, "the successful first plugin has created installed state");
  assert.equal(await restarted.installStarter("starter", null, () => {}, () => {}), true,
    "the pending starter job must resume although this is no longer the first run");
  assert.deepEqual(runs(), ["alpha", "beta", "beta"], "restart must install only the plugin missing from the pending job");
  assert.equal(restarted.state().starter.state, "complete");

  const afterUserRemoval = makeOperations();
  await afterUserRemoval.refresh();
  assert.equal(await afterUserRemoval.installStarter("starter", null, () => {}, () => {}), false,
    "a completed job must not reinstall a plugin that the user later removed");
  assert.deepEqual(runs(), ["alpha", "beta", "beta"]);
  await wire.finish();
});

test("setting the registry runs pluginsUseRegistry and reads the state again", async () => {
  const operations = createPluginOperations({ host: open("use-registry", {
    pluginsState: [
      readState({ registry: null, index: null, folders: 0, installed: starterInstalled(), firstRun: false, starter: null }),
      readState({ registry: "https://127.0.0.1:8443/index.json", index: starterIndex, folders: 0, installed: starterInstalled(), firstRun: false, starter: null }),
    ],
    pluginsUseRegistry: { result: { index: "https://127.0.0.1:8443/index.json" } },
  }), loaded: () => [], refused: () => new Set(), changed: () => {} });
  await operations.refresh();
  assert.equal(operations.status().registry, null);
  await operations.useRegistry("https://127.0.0.1:8443/index.json");
  assert.deepEqual(sent().at(-2), ["pluginsUseRegistry", { index: "https://127.0.0.1:8443/index.json" }]);
  assert.deepEqual(sent().at(-1), ["pluginsState"]);
  assert.equal(operations.status().registry, "https://127.0.0.1:8443/index.json");
  const hostless = createPluginOperations({ host: null, loaded: () => [], refused: () => new Set(), changed: () => {} });
  await assert.rejects(hostless.useRegistry("https://127.0.0.1:8443/index.json"), /plugin operations need a native host/);
  await wire.finish();
});

test("status reports the outdated sidecars that the host lists", async () => {
  const outdated = [{ sidecar: "@fixture/sidecar-service", running: "0.0.3", installed: "0.0.7", sessions: 2, surfaces: ["surface-1", "surface-2"] }];
  const operations = createPluginOperations({ host: open("outdated", { sidecarsOutdated: { result: outdated } }), loaded: () => loaded, refused: () => new Set(), changed: () => {} });
  assert.deepEqual(operations.status().outdated, []);
  await operations.refreshOutdated();
  assert.deepEqual(operations.status().outdated, outdated);
  await wire.finish();
});

test("an outdated entry without its surfaces is refused by name, and no outdated sidecar is shown", async () => {
  const operations = createPluginOperations({ host: open("outdated-without-surfaces", { sidecarsOutdated: { result: [{ sidecar: "@fixture/sidecar-service", running: "0.0.3", installed: "0.0.7", sessions: 1 }] } }), loaded: () => loaded, refused: () => new Set(), changed: () => {} });
  await operations.refreshOutdated();
  assert.deepEqual(operations.failure(), { kind: "state", message: "sidecarsOutdated entry @fixture/sidecar-service has no surfaces list" });
  assert.deepEqual(operations.status().outdated, []);
  await wire.finish();
});

test("replacing a sidecar runs the host call and reads the outdated sidecars again, also after a failure", async () => {
  const operations = createPluginOperations({ host: open("replace", {
      sidecarsReplace: [{ result: null }, { error: "sidecar probe: replace: close owner: boom" }],
      sidecarsOutdated: [{ result: [] }, { result: [{ sidecar: "probe", running: "0.0.3", installed: "0.0.7", sessions: 0, surfaces: [] }] }],
    }), loaded: () => loaded, refused: () => new Set(), changed: () => {} });
  await operations.replace("probe");
  await assert.rejects(operations.replace("probe"), /close owner: boom/);
  assert.deepEqual(sent(), [
    ["sidecarsReplace", { sidecar: "probe" }], ["sidecarsOutdated"], ["sidecarsReplace", { sidecar: "probe" }], ["sidecarsOutdated"],
  ]);
  assert.equal(operations.status().outdated.length, 1);
  await wire.finish();
});

test("without a host the outdated sidecars are empty and replacing fails", async () => {
  const operations = createPluginOperations({ host: null, loaded: () => loaded, refused: () => new Set(), changed: () => {} });
  await operations.refreshOutdated();
  assert.deepEqual(operations.status().outdated, []);
  await assert.rejects(operations.replace("probe"), /plugin operations need a native host/);
});

test("update-all updates the plugins of updates one after the other and stops at the first failure", async () => {
  const operations = createPluginOperations({ host: open("update-all", {
    pluginsState: [updatable, updatable, updatable, { result: stateOf({ folders: 1, installed: { format: 2, plugins: { tty: installed("0.10.0") }, sidecars: {} } }) }],
    pluginsRun: [runReply("1.0.0"), { error: "plugin tty cannot be updated" }],
  }), loaded: () => loaded, refused: () => new Set(), changed: () => {} });
  await operations.refresh();
  assert.deepEqual(operations.status().updates.map((update) => update.id), ["db", "tty"]);
  await assert.rejects(operations.updateAll(), /plugin tty cannot be updated/);
  assert.deepEqual(sent(), [
    ["pluginsState"], ["pluginsRun", { action: "update", plugin: "db" }], ["pluginsState"],
    ["pluginsRun", { action: "update", plugin: "tty" }], ["pluginsState"],
  ]);
  // Without an update the command does nothing and asks the host for nothing.
  const before = wire.calls.length;
  const quiet = createPluginOperations({ host, loaded: () => loaded, refused: () => new Set(), changed: () => {} });
  await quiet.refresh();
  assert.deepEqual(quiet.status().updates, []);
  await quiet.updateAll();
  assert.deepEqual(sent(before), [["pluginsState"]]);
  await wire.finish();
});

test("a plugin state read that ended after a newer read does not replace its state", async () => {
  const operations = createPluginOperations({ host: open("read-order", {
      pluginsState: [
        { result: stateOf({ registry: "https://older.example/index.json", folders: 4 }) },
        { result: stateOf({ registry: "file:///newer/index.json", folders: 4 }) },
      ],
    }), loaded: () => [], refused: () => new Set(), changed: () => {} });
  // The reply of the older read is held, and the newer read is answered first.
  wire.holdNext("pluginsState");
  const older = operations.refresh();
  const newer = operations.refresh();
  await newer;
  wire.release();
  await older;
  assert.equal(operations.status().registry, "file:///newer/index.json", "the older read replaced the state of the newer read");
  await wire.finish();
});

test("a read that finds what the page holds calls no listener, and a read that finds a change calls it once", async () => {
  let changes = 0;
  const operations = createPluginOperations({ host: open("changed-once", {
      pluginsState: [
        listed,
        listed,
        { result: stateOf({ registry: "https://registry.test/other.json", folders: 4 }) },
        { error: "the state cannot be read" },
        { error: "the state cannot be read" },
      ],
      sidecarsOutdated: [{ result: [] }, { result: [] }, { result: [{ sidecar: "a/b" }] }, { result: [{ sidecar: "a/b" }] }],
    }), loaded: () => loaded, refused: () => new Set(), changed: () => { changes += 1; } });
  const counted = async (read) => { const before = changes; await read(); return changes - before; };
  assert.equal(await counted(operations.refresh), 1, "the first state");
  assert.equal(await counted(operations.refresh), 0, "the same state");
  assert.equal(await counted(operations.refresh), 1, "another state");
  assert.equal(await counted(operations.refresh), 1, "a failed read");
  assert.equal(await counted(operations.refresh), 0, "the same failure");
  assert.equal(await counted(operations.refreshOutdated), 0, "no outdated sidecar, as the page held");
  assert.equal(await counted(operations.refreshOutdated), 0, "still none");
  assert.equal(await counted(operations.refreshOutdated), 1, "an outdated sidecar");
  assert.equal(await counted(operations.refreshOutdated), 0, "the same outdated sidecar");
  await wire.finish();
});

test("an installed and enabled plugin that the window does not load because a plugin category it requires is unserved has the state requires", () => {
  const state = { core: "0.0.24", registry: null, index: null,
    installed: { format: 3, plugins: { gamma: { version: "0.1.0", enabled: true, sidecars: {} } }, sidecars: {} } };
  assert.deepEqual(pluginRows([], state, new Set(), new Map([["gamma", "terminal"]])).map((row) => [row.id, row.state]),
    [["gamma", "requires"]]);
  // Without the unmet requirement the same enabled plugin waits for a page reload, as before.
  assert.deepEqual(pluginRows([], state, new Set()).map((row) => [row.id, row.state]), [["gamma", "reload"]]);
});

test("a row carries the maker, the categories and the update date of its registry entry, and an entry without them is refused", () => {
  const made = { ...state, index: { ...state.index, plugins: [{ ...entry("db", "DB", ["2.0.0"]), maker: "acme", categories: ["database"], updated: "2026-11-20", installs: 12 }] } };
  const db = pluginRows(loaded, made, new Set()).find((row) => row.id === "db");
  assert.deepEqual([db.maker, db.categories, db.updated, db.installs], ["acme", ["database"], "2026-11-20", 12]);
  // A plugin that the registry does not list has none of them.
  const notes = pluginRows(loaded, made, new Set()).find((row) => row.id === "notes");
  assert.deepEqual([notes.maker, notes.categories, notes.updated, notes.installs], [null, null, null, null]);
  for (const [field, value, found] of [["maker", undefined, "undefined"], ["maker", "", '""'], ["categories", "database", '"database"'], ["categories", [1], "[1]"],
    ["updated", "2026-11-20T00:00:00Z", '"2026-11-20T00:00:00Z"'], ["installs", undefined, "undefined"], ["installs", -1, "-1"], ["installs", 1.5, "1.5"]]) {
    const broken = { ...state, index: { ...state.index, plugins: [{ ...entry("db", "DB", ["2.0.0"]), [field]: value }] } };
    assert.throws(() => pluginRows(loaded, broken, new Set()), new RegExp(`registry index: plugin db has no ${field} of the index form, it has ${found.replace(/[[\]]/g, "\\$&")}`), field);
  }
});

test("a plugin state whose registry entry has no maker is the failure of the state, which names the plugin", async () => {
  const operations = createPluginOperations({ host: open("index-maker", {
    pluginsState: readState({
      registry: REGISTRY,
      index: { plugins: [{ id: "db", package: "plugin-db", name: "DB", description: "DB 설명.", categories: [], updated: "2026-11-01", installs: 7, versions: [{ version: "2.0.0", engines: { soksak: "*" }, sidecars: {}, plugins: {} }] }], revoked: NO_REVOKED },
      folders: 0, installed: starterInstalled(),
    }),
  }), loaded: () => [], refused: () => new Set(), changed: () => {} });
  await operations.refresh();
  const status = operations.status();
  assert.deepEqual([status.error, status.plugins], ["registry index: plugin db has no maker of the index form, it has undefined", []]);
  await wire.finish();
});

test("a plugin state without the folder count of plugins/ is the failure of the state, which names the value it has", async () => {
  const operations = createPluginOperations({ host: open("folders-missing", { pluginsState: readState({ registry: null, index: null, installed: starterInstalled() }) }), loaded: () => [], refused: () => new Set(), changed: () => {} });
  await operations.refresh();
  assert.deepEqual([operations.status().error, operations.state()], ["plugin state: folders is not a count of plugin folders, it has undefined", null]);
  await wire.finish();
});

// The rows of the status before the plugin state is read: each loaded plugin is listed as loaded, so a list that has not been read is not empty
// (docs/spec/installation.md#plugin-states).
test("the status lists the loaded plugins before the plugin state is read", () => {
  const operations = createPluginOperations({ host: open("index-form-the-status-lists-the-loaded-plugins"), loaded: () => [loaded[0]], refused: () => new Set(), changed: () => {} });
  assert.deepEqual(operations.status().plugins.map((row) => [row.id, row.state]), [["tty", "loaded"]]);
});
