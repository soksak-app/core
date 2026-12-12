// Checks the answers of the workbench to the call requests of a view (docs/spec/native-surfaces.md#view-surfaces). A test mounts a view
// surface with the real surface modules, and the case that it selects (docs/spec/cases/page-wire/README.md) delivers each call of the
// view to the view-call listener of the surface as a notice and answers the host calls of the page. The reply of the page to each
// call reaches the host as the call viewReply, which the test reads.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test, { afterEach } from "node:test";
import { JSDOM } from "jsdom";
import { host, selectPageWire } from "@soksak/runtime";
import { viewStopState } from "@soksak/plugin-api/view-answer";
import { pageIdentity } from "../page-identity.js";
import { drained } from "./support/drained.mjs";

// The host is read when host.js is imported, so the case of the import is selected first; the page sends no call while it imports.
const importing = selectPageWire("log-import-view-calls");

// The host replies of each view-calls case, by the case name. A reply is declared as the case holds it: a sequence holds one reply per
// call in order, and `held` counts the calls of the key whose reply the host holds until the test releases it.
const NULL_REPLY = { result: null };
// The line of a room that the data file cases append (docs/spec/cases/page-wire/view-calls-data-file-tab.json).
const ROOM_LINE = '{"speaker":"owner","text":"안녕"}\n';
const CASE_REPLIES = {
  "cancel-pending": { compositionDeclare: { replies: NULL_REPLY }, viewSidecarSend: { replies: NULL_REPLY, held: 1 },
    viewReply: { replies: [NULL_REPLY, NULL_REPLY] }, linkOpen: { replies: NULL_REPLY } },
  "changed": { compositionDeclare: { replies: NULL_REPLY }, "exposureForward": { replies: [{ result: { result: null } }, { result: { result: null } }] },
    "exposureRegister:status": { replies: NULL_REPLY }, viewReply: { replies: [NULL_REPLY, NULL_REPLY, NULL_REPLY] } },
  "clipboard-persist-png": { compositionDeclare: { replies: NULL_REPLY }, clipboardPersistViewPNG: { replies: { result: { path: "/tmp/it's.png" } } },
    viewReply: { replies: NULL_REPLY } },
  "clipboard-read-png-invalid": { compositionDeclare: { replies: NULL_REPLY },
    clipboardReadViewPNG: { replies: { result: { present: true, type: "png", data: "AQID" } } }, viewReply: { replies: NULL_REPLY } },
  "clipboard-read-png": { compositionDeclare: { replies: NULL_REPLY }, clipboardReadViewPNG: { replies: [
    { result: { present: true, type: "png", binary: "0123456789abcdef0123456789abcdef" } }, { result: { present: false, type: "png" } }] },
    viewReply: { replies: [NULL_REPLY, NULL_REPLY] } },
  "clipboard-read-text": { compositionDeclare: { replies: NULL_REPLY },
    clipboardRead: { replies: { result: { present: true, type: "text", text: "text value" } } }, viewReply: { replies: [NULL_REPLY, NULL_REPLY] } },
  "clipboard-write-text": { compositionDeclare: { replies: NULL_REPLY }, clipboardWriteText: { replies: NULL_REPLY }, viewReply: { replies: NULL_REPLY } },
  "command-core-owned": { compositionDeclare: { replies: NULL_REPLY }, exposureForward: { replies: { result: { result: { owned: true } } } },
    viewReply: { replies: [NULL_REPLY, NULL_REPLY] } },
  "command-owned-cids": { compositionDeclare: { replies: NULL_REPLY }, exposureForward: { replies: { result: { result: { owned: true } } } },
    viewReply: { replies: NULL_REPLY } },
  "command-owned-no-cids": { compositionDeclare: { replies: NULL_REPLY }, exposureForward: { replies: { result: { result: null } } },
    viewReply: { replies: NULL_REPLY } },
  "command-run-surface": { compositionDeclare: { replies: NULL_REPLY }, exposureForward: { replies: { result: { result: { owned: true } } } },
    viewReply: { replies: NULL_REPLY } },
  "links-open": { compositionDeclare: { replies: NULL_REPLY }, linkOpen: { replies: NULL_REPLY }, viewReply: { replies: NULL_REPLY } },
  "native-call": { compositionDeclare: { replies: NULL_REPLY }, exposureReply: { replies: NULL_REPLY }, viewReply: { replies: NULL_REPLY } },
  "pending-id-refused": { compositionDeclare: { replies: NULL_REPLY }, viewSidecarSend: { replies: NULL_REPLY, held: 1 },
    viewReply: { replies: [NULL_REPLY, NULL_REPLY] } },
  "data-file-tab": { compositionDeclare: { replies: NULL_REPLY }, dataFileAppend: { replies: { result: { offset: 0, size: 36 } } },
    dataFileRead: { replies: { result: { text: ROOM_LINE, size: 36 } } }, dataFileRemove: { replies: NULL_REPLY },
    viewReply: { replies: Array.from({ length: 4 }, () => NULL_REPLY) } },
  "data-file-spec-tab": { compositionDeclare: { replies: NULL_REPLY }, dataFileAppend: { replies: { result: { offset: 0, size: 36 } } },
    viewReply: { replies: NULL_REPLY } },
  "service-tab-reports": { compositionDeclare: { replies: NULL_REPLY }, viewReply: { replies: Array.from({ length: 16 }, () => NULL_REPLY) } },
  "data-file-tab-refused": { compositionDeclare: { replies: NULL_REPLY }, dataFileAppend: { replies: { result: { offset: 0, size: 36 } } },
    viewReply: { replies: [NULL_REPLY, NULL_REPLY] } },
  "program-run": { compositionDeclare: { replies: NULL_REPLY }, programRun: { replies: [{ result: null },
    { result: { code: 0, stdout: "ok", stderr: "", truncated: { stdout: false, stderr: false } } }], held: 1 },
    programCancel: { replies: NULL_REPLY }, viewReply: { replies: [NULL_REPLY, NULL_REPLY] } },
  "files-watch": { compositionDeclare: { replies: NULL_REPLY }, filesWatch: { replies: [{ result: { watch: 1 } }, { result: { watch: 2 } }] },
    filesUnwatch: { replies: [NULL_REPLY, { error: "file watch: no watch 1" }] }, viewReply: { replies: Array.from({ length: 7 }, () => NULL_REPLY) } },
  "registered-command": { compositionDeclare: { replies: NULL_REPLY }, "exposureRegister:command": { replies: NULL_REPLY },
    viewReply: { replies: [NULL_REPLY, NULL_REPLY] } },
  "registered": { compositionDeclare: { replies: NULL_REPLY }, "exposureRegister:status": { replies: NULL_REPLY },
    "exposureRegister:element": { replies: NULL_REPLY }, viewReply: { replies: [NULL_REPLY, NULL_REPLY] } },
  "sidecar-send": { compositionDeclare: { replies: NULL_REPLY }, viewSidecarSend: { replies: NULL_REPLY },
    viewReply: { replies: [NULL_REPLY, NULL_REPLY, NULL_REPLY] } },
  "status-unwatch-closed-surface": { compositionDeclare: { replies: NULL_REPLY }, exposureForward: { replies: { result: { result: null } } },
    viewEvent: { replies: NULL_REPLY }, viewReply: { replies: [NULL_REPLY, NULL_REPLY] } },
  "push-refused": { compositionDeclare: { replies: NULL_REPLY }, viewReply: { replies: [NULL_REPLY, NULL_REPLY, NULL_REPLY] },
    viewEvent: { replies: { error: "the host refused the view event" } } },
  "subscription-calls": { compositionDeclare: { replies: NULL_REPLY }, viewSidecarRoute: { replies: [NULL_REPLY, NULL_REPLY] },
    viewReply: { replies: [NULL_REPLY, NULL_REPLY, NULL_REPLY] }, viewEvent: { replies: [NULL_REPLY, NULL_REPLY] } },
  "status-watch-surface": { compositionDeclare: { replies: NULL_REPLY },
    exposureForward: { replies: Array.from({ length: 3 }, () => ({ result: { result: null } })) },
    viewReply: { replies: Array.from({ length: 3 }, () => NULL_REPLY) } },
};
// The plane tells the card and the target of each tab; the tabs of this file are held by the card card-test.
const { setTargetOfTab } = await import("../tab-reports.js");
setTargetOfTab((id) => ({ card: "card-test", tab: id, plugin: "probe", label: `label ${id}` }));
const { registerDependencies, registerPlugin } = await import("../registry.js");
const { seedSourceOrigins } = await import("../source-origins.js");
const { notifyTextSize, setSurfaceTextSize } = await import("../text-size.js");
const { contributionsOf, contributionsState, installContributions } = await import("../contributions.js");
const { beginSettings, setPluginSettings } = await import("../settings.js");
const { logGate } = await import("../log-gate.js");
const reports = await import("../tab-reports.js");
const { viewFocusOf } = await import("../view-focus.js");
const { HostWorkspaceStore } = await import("../host-store.js");
const projects = await import("../projects.js");
const { endNoticesWriter } = await import("../notices-file.js");

setSurfaceTextSize(() => 1);
// The plugin probe declares surface.menu, and the plugin probe-bare declares none (null, as the declaration of a plugin without it).
registerPlugin({ id: "probe", surface: () => null, menu: [{ label: "Run", command: "probe.run" }] });
registerPlugin({ id: "probe-bare", surface: () => null, menu: null });
registerPlugin({ id: "probe-reader", surface: () => null, menu: null });
registerPlugin({ id: "fixture-unload", surface: () => null });
// Every loaded plugin registers its dependencies (F1969). The plugin probe-reader lists the package of the plugin other in its
// dependencies, so its views read and follow the project data of other.
for (const [id, ids] of [["probe", []], ["probe-bare", []], ["probe-reader", ["other"]], ["fixture-unload", []], ["other", []]]) registerDependencies(id, ids);
setPluginSettings([{ id: "probe", settings: [{ id: "main", label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", items: [{ component: "Text", label: "홈 주소", key: "home", kind: "address", default: "https://example.test" }] }] }] }, { id: "other", settings: [{ id: "main", label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", items: [{ component: "Text", label: "X", key: "x", kind: "text", maxLength: 40, default: "a" }] }] }] }]);
globalThis.location = new URL("http://soksak.test/index.html");
// The first flush of the events of the page reads the clock of the host, which belongs to the start of the page and not to a test.
const { flushEvents, recordWorkbenchStart } = await import("../page-log.js");
recordWorkbenchStart({ href: "http://soksak.test/index.html" }, 0);
await flushEvents();
await importing.finish();

const UNLOAD = { format: 2, maxBytes: 64 };

// The registry of the window holds the declarations of the core (exposure.json) and of the plugin probe. The surfaces of the window that a
// test registers belong to the plugin probe through the table of data that the registry reads (owners), and the applied frame of a
// surface through the table frames, as the layout of the window gives them.
const { registry } = await import("../exposure.js");
const { declareProjectData, compareProjectData } = await import("../plugin-data.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const probeExposes = {
  status: [
    { name: "probe.lines", description: "Lines.", schema: { type: "array" } },
    { name: "probe.count", description: "Count.", schema: { type: "integer" } },
    { name: "probe.state", description: "State.", schema: {} },
  ],
  commands: [{ name: "probe.run", description: "Runs.", params: { type: "object" }, result: {} }],
  element: [{ name: "probe.view", description: "View." }],
};
registry.declare("probe", probeExposes);
declareProjectData("probe", { note: { schema: { type: "string" }, default: "default" } });
declareProjectData("other", { note: { schema: { type: "string" }, default: "default" } });
const owners = new Map();
const frames = new Map();
const preferredSurfaces = [];
// The surfaces of the fixtures that the window holds as no tab, by kind (docs/spec/exposure.md#surface-ids).
const fixtureKinds = { "spc-aaaaaa/left/files.tree": "section", "overlay/tab-a/probe.gui": "overlay" };
// default: a fixture surface that fixtureKinds does not name is a tab.
registry.configure({ surfaceKind: (surface) => fixtureKinds[surface] ?? "tab", surfacePlugin: (surface) => owners.get(surface) ?? null, preferred: () => preferredSurfaces, surfaceFrame: (surface) => frames.get(surface) ?? null });
// The core commands that the tests run. A core command is registered by the module that owns it; these record the params that they receive.
const ran = { core: [] };
const failing = new Set();
for (const name of ["core.tab.select", "core.home.search.focus", "core.surface.menu", "core.file.place"]) {
  registry.command(name, async (params, context) => {
    ran.core.push({ name, params, cids: context?.cids });
    if (failing.has(name)) throw new Error("no focus target");
    return null;
  });
}
// The core status core.grid holds a value that its module changes; the listeners are the watches of the document.
const grid = { value: null, listeners: new Set() };
registry.status("core.grid", () => grid.value, (listener) => {
  grid.listeners.add(listener);
  return () => grid.listeners.delete(listener);
});
const setGrid = (value) => {
  grid.value = value;
  for (const listener of [...grid.listeners]) listener(value);
};

/** Registers the surfaces of the plugin probe in the registry for the entries, as the surface pages of the window do; returns the function that ends them. */
function holdSurfaces(...entries) {
  for (const [surface, kind, name] of entries) {
    owners.set(surface, "probe");
    registry.registered({ surface, kind, name });
  }
  return () => {
    for (const surface of new Set(entries.map(([entry]) => entry))) {
      registry.registered({ surface, closed: true });
      owners.delete(surface);
    }
  };
}

/** The tab state store of the memory saver, which projects.initialise opens over the host store; the plugin fixture-unload declares surface.unload. */
async function openTabStateStore() {
  // Each test starts the project list of its own case from the state of a new window: an earlier test of this file leaves its projects.
  projects.resetProjectList();
  await projects.initialise(new HostWorkspaceStore(host), (plugin) => (plugin === "fixture-unload" ? UNLOAD : false));
  wire.markStart();
  return projects.tabStateStore();
}

let wire;
// The view of the running test. A test that fails before it closes its view leaves the view open, and the view then receives the changes of
// the next test: the view is closed after each test.
let openView = null;
afterEach(async () => {
  if (openView !== null) await openView.close();
});
// The texts of the window error events of the last mounted view document (F1311-2).
const documentErrors = [];
let instance = 0;
// The surfaces of the plugin probe declare what the plugin declares.
const declarations = probeExposes;

/**
 * Mounts the view surface id of the plugin probe, which declares the sidecar fixture-sidecar, over the case of the name. store opens the project store of the window, which the document regions read their session from. unload makes the
 * plugin declare the tab state; project places the start values of the view with that project, as the placement of the window does,
 * and opens the project store of the window over the case.
 */
async function mountView(name, { id = "probe-surface", plugin = "probe", unload = false, overlay, project, regions = [], store: opensStore = false, workspace } = {}) {
  // The gate counts the refused events of every test of this file until a flush reports them. The drain reports the counts of the
  // earlier tests before this case is selected, so the case counts only its own events.
  await flushEvents();
  wire = selectPageWire(`view-calls-${name}`);
  // The replies of the case are declared before the view makes its first call (CASE_REPLIES).
  for (const [key, { replies, held = 0 }] of Object.entries(CASE_REPLIES[name] ?? {})) {
    wire.declareReply(key, replies);
    for (let i = 0; i < held; i += 1) wire.holdNext(key);
  }
  // A recording of a test that writes the project data answers the workspace patch from the workspace that the host holds (the case workspace).
  if (workspace !== undefined) wire.seedWorkspace(structuredClone(workspace));
  const store = unload || overlay?.state || project !== undefined || opensStore ? await openTabStateStore() : null;
  const dom = new JSDOM("<main><div id=slot></div></main>", { url: "http://localhost/" });
  globalThis.document = dom.window.document;
  // The reports of a view page go to the window as error events (surface-modules.js report); the window of this document records them.
  globalThis.dispatchEvent = dom.window.dispatchEvent.bind(dom.window);
  globalThis.ErrorEvent = dom.window.ErrorEvent;
  documentErrors.length = 0;
  dom.window.addEventListener("error", (event) => documentErrors.push(event.message));
  // The page reads the language of its document, not the locale of the machine that runs the test.
  Object.defineProperty(globalThis, "navigator", { value: dom.window.navigator, configurable: true });
  dom.window.ResizeObserver = class { observe() {} disconnect() {} };
  dom.window.requestAnimationFrame = () => 1;
  dom.window.cancelAnimationFrame = () => {};
  const modules = await import(`../surface-modules.js?view-calls-${++instance}`);
  const mounted = [];
  const origins = {};
  // Mounts one more view of the case, which is answered by the same module instance.
  const mount = async (surfaceId, surfacePlugin, startProject) => {
    reports.recordOrigin(surfaceId, null, "test fixture");
    // A tab overlay starts with the origin of its tab (docs/spec/plugins.md#tab-overlays).
    if (overlay !== undefined) reports.recordOrigin(overlay.tab, null, "test fixture");
    origins[surfaceId] = 1;
    seedSourceOrigins({ floor: 1, views: { ...origins } });
    modules.authorizeSurface(surfaceId);
    const surface = { surfaceId, pluginId: surfacePlugin, declarations, sidecars: ["fixture-sidecar"], unload,
      ...(overlay === undefined ? {} : { overlay, params: { tab: overlay.tab }, section: null, dialog: null }),
      contributions: (point) => contributionsOf(surfacePlugin, point),
      composition: { kind: "view", page: "ui/page.html", regions, overlays: [] } };
    owners.set(surfaceId, surfacePlugin);
    if (startProject !== undefined) modules.surfacePlacementsForHost([{ id: surfaceId, surface }], startProject, () => "test fixture");
    await modules.mountSurface(document.querySelector("#slot"), surface);
    await modules.waitSurfaceCompositionDeclared(surfaceId);
    mounted.push(surfaceId);
  };
  await mount(id, plugin, project);
  // Plays the next view call of the case and resolves with the reply that the view receives; the calls of these tests run in
  // microtasks, so after the end of the microtask queue the reply has reached the wire.
  const deliver = async (notice) => {
    const before = wire.calls.length;
    wire.deliverNotice(notice);
    await drained();
    return wire.calls.slice(before).filter(({ name }) => name === "viewReply").map(({ payload }) => {
      assert.equal(payload.page, pageIdentity);
      return payload;
    });
  };
  const call = async (notice) => {
    const replies = await deliver(notice);
    assert.equal(replies.length, 1, `the view call was answered ${replies.length} times`);
    return replies[0];
  };
  const after = (from) => wire.calls.slice(from).filter(({ name }) => name !== "viewReply");
  /** The calls of the page to the host since from, as [name, payload] of the calls that are not the replies of the view. */
  const sent = (from, names) => after(from).filter((entry) => names.includes(entry.name)).map(({ name, payload }) => [name, payload]);
  // The surface is mounted again after its view ended, as the restart of a view does.
  const restart = async (surfaceId = id, surfacePlugin = plugin) => {
    await modules.disposeSurface(surfaceId);
    mounted.splice(mounted.indexOf(surfaceId), 1);
    await mount(surfaceId, surfacePlugin, project);
  };
  const view = { call, deliver, after, sent, mount, restart, id, modules, store, close: async () => {
    if (view.closed) return;
    view.closed = true;
    openView = null;
    for (const surfaceId of mounted) {
      await modules.disposeSurface(surfaceId);
      owners.delete(surfaceId);
    }
    // The notice writer ends with its test, so no later test's change reaches this case's wire.
    endNoticesWriter();
    if (store) await store.flush();
    await flushEvents();
    dom.window.close();
    await wire.finish();
  } };
  openView = view;
  return view;
}

// The project of the start values of a view: the project that the window shows, as the placement of the window names it.
const START_PROJECT = { id: "p1", root: "/projects/p1" };
// The stored workspace that the recording of the project data tests seeds: the project p1 of their snapshot reply in the shared case
// view-calls-data-get-set (1d0e832fd).
const P1_WORKSPACE = { projects: { format: 5, projects: [{ id: "p1", root: "/projects/p1", identity: "p1", title: "p1", color: "#fff", named: 1, activeSpaceId: "spc-p1", spaces: [{ id: "spc-p1", title: "SPACE1", layout: { state: { root: { card: "main" } } } }], settings: {} }] } };
// The workspace of the dependency test: the note that the plugin other holds in the project p1 of the window.
const DEPENDENCY_WORKSPACE = { projects: { format: 5, projects: [{ ...P1_WORKSPACE.projects.projects[0], plugins: { other: { note: { format: 1, value: "from other" } } } }] } };
/** Plays the next change step of the case with the change that the test makes; the state must be the named one. */
const playChange = (state, declared) => {
  const change = wire.change({ state, ...declared });
  assert.equal(change.state, state, "the case records another change of the window");
  return change;
};
/** The project data patches that the page sent to the host since from. */
const patches = (h, from) => h.sent(from, ["workspace"]).map(([, payload]) => payload).filter(({ kind }) => kind === "patch");

// The installed plugins whose manifests give the extension point language to probe and two contributions to it. The entry 0 of
// the plugin two names a range that the point does not accept, so only its entry 1 is connected.
const plugin = (id, manifest) => ({ id, package: `@scope/plugin-${id}`, version: "0.1.0", folder: "/installed/plugin", manifest: { id, name: id, description: "검사용.", ...manifest } });
const CONTRIBUTORS = () => [
  plugin("probe", { mark: "p", icon: "<path/>", surface: { module: "ui/probe.js", composition: { kind: "dom" } },
    extends: { language: { version: "1.0.0", schema: { type: "object" } } } }),
  plugin("one", { contributes: { "probe.language": [{ range: "^1.0.0", module: "ui/one.js", name: "one" }] } }),
  plugin("two", { contributes: { "probe.language": [{ range: "^2.0.0", module: "ui/skipped.js", name: "skipped" }, { range: "^1.0.0", module: "ui/two.js", name: "two" }] } }),
];

// The regions that a view declares: a document region and an image region.
const REGIONS = [{ name: "doc", kind: "document", input: "native" }, { name: "picture", kind: "image" }];
const REGION_HOST_NAMES = ["compositionPlace", "documentAttach", "documentLoad", "documentZoom", "documentGo", "documentPost", "documentSubscribe", "documentUnsubscribe",
  "documentDetach", "imageAttach", "imageFocus", "imageCaret", "imageText", "imageDetach"];
// The host calls that the page makes for them: each carries the surface of the view and only the named fields of the call, so the field
// surface of the params of composition.place and document.attach does not reach the host.
const EXPECTED_REGION_CALLS = [
  ["compositionPlace", { revision: 1, regions: [{ name: "doc", left: 1, top: 2, right: 3, bottom: 4, visible: true }], overlays: [], surface: "probe-surface" }],
  ["documentAttach", { document: "doc", surface: "probe-surface" }],
  ["documentLoad", { document: "doc", url: "https://example.test/", surface: "probe-surface" }],
  ["documentZoom", { document: "doc", zoom: 1.5, surface: "probe-surface" }],
  ["documentGo", { document: "doc", action: "back", surface: "probe-surface" }],
  ["documentGo", { document: "doc", action: "entry", offset: -2, surface: "probe-surface" }],
  ["documentPost", { document: "doc", message: { a: 1 }, surface: "probe-surface" }],
  ["documentSubscribe", { document: "doc", stream: "elements", surface: "probe-surface" }],
  ["documentUnsubscribe", { document: "doc", handle: 3, surface: "probe-surface" }],
  ["documentDetach", { document: "doc", surface: "probe-surface" }],
  ["imageAttach", { name: "picture", sidecar: "@probe/sidecar", surface: "probe-surface" }],
  ["imageFocus", { name: "picture", surface: "probe-surface" }],
  ["imageCaret", { name: "picture", x: 1, y: 2, width: 3, height: 4, surface: "probe-surface" }],
  ["imageText", { name: "picture", text: "probe", surface: "probe-surface" }],
  ["imageDetach", { name: "picture", surface: "probe-surface" }],
];

// A binary id of the binary store of the view (docs/spec/plugin-processes.md#binary-path).
const BINARY_ID = "0123456789abcdef0123456789abcdef";

test("a status watch with a surface follows the status on that surface of the view's plugin", async () => {
  const notices254 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.status.watch", params: { name: "probe.lines" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.status.watch", params: { name: "probe.lines", surface: "spc-aaaaaa/left/files.tree" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.status.unwatch", params: { name: "probe.lines", surface: "spc-aaaaaa/left/files.tree" } } }];
  let next254 = 0;
  const end = holdSurfaces(["tab-a", "status", "probe.lines"], ["spc-aaaaaa/left/files.tree", "status", "probe.lines"]);
  preferredSurfaces.push("tab-a");
  const h = await mountView("status-watch-surface");
  const from = wire.calls.length;
  try {
    // runtime.status.watch {name}, runtime.status.watch {name, surface of the section} and runtime.status.unwatch of that surface
    for (let n = 0; n < 3; n += 1) assert.equal((await h.call(notices254[next254++])).result, null);
    assert.deepEqual(h.sent(from, ["exposureForward"]).map(([, forward]) => [forward.surface, forward.method, forward.params]), [
      ["tab-a", "status.watch", { name: "probe.lines" }],
      ["spc-aaaaaa/left/files.tree", "status.watch", { name: "probe.lines" }],
      ["spc-aaaaaa/left/files.tree", "status.unwatch", { name: "probe.lines" }],
    ]);
  } finally {
    preferredSurfaces.length = 0;
    end();
    await h.close();
  }
});

test("a status watch names only a surface that the window holds for the view's plugin, and otherwise runs nothing", async () => {
  const h = await mountView("status-watch-other-surface");
  const from = wire.calls.length;
  // runtime.status.watch {name: "probe.lines", surface: "other-surface"}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.status.watch", params: { name: "probe.lines", surface: "other-surface" } } })).error.message, /view call runtime.status.watch surface other-surface is not a surface of probe/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a status unwatch of a surface that the window no longer holds ends the view's own watch", async () => {
  // An unwatch ends only a watch of this view, whose surface was checked when it started; the surface can close before the view
  // unwatches it. Here the view holds a watch of the surface tab-z, which closes before the unwatch.
  const end = holdSurfaces(["tab-z", "status", "probe.lines"]);
  const h = await mountView("status-unwatch-closed-surface");
  const from = wire.calls.length;
  // runtime.status.watch {name, surface: "tab-z"}, the close of tab-z, and runtime.status.unwatch of it
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.status.watch", params: { name: "probe.lines", surface: "tab-z" } } })).result, null);
  end();
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.status.unwatch", params: { name: "probe.lines", surface: "tab-z" } } })).result, null);
  assert.deepEqual(h.sent(from, ["exposureForward"]).map(([, forward]) => [forward.surface, forward.method]), [["tab-z", "status.watch"]]);
  await h.close();
});

test("runtime.command.run runs a command of the view's plugin on a surface that the window holds for the plugin", async () => {
  const end = holdSurfaces(["tab-a", "command", "probe.run"]);
  const h = await mountView("command-run-surface");
  const from = wire.calls.length;
  try {
    // runtime.command.run {name: "probe.run", params: {x: 1}, surface: "tab-a"}
    assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.command.run", params: { name: "probe.run", params: { x: 1 }, surface: "tab-a" } } })).result, { owned: true });
    assert.deepEqual(h.sent(from, ["exposureForward"]).map(([, forward]) => [forward.surface, forward.method, forward.params]),
      [["tab-a", "command.run", { name: "probe.run", params: { x: 1 }, surface: "tab-a", caller: { kind: "surface", surface: "probe-surface" } }]]);
  } finally {
    end();
    await h.close();
  }
});

test("runtime.command.run refuses a surface that the window does not hold for the plugin and a command of another owner", async () => {
  const end = holdSurfaces(["tab-a", "command", "probe.run"]);
  const h = await mountView("command-run-refused");
  const from = wire.calls.length;
  try {
    // runtime.command.run on the surface tab-z, of the command core.tab.select, and without a surface
    assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.command.run", params: { name: "probe.run", params: null, surface: "tab-z" } } })).error.message, /^view call runtime.command.run surface tab-z is not a surface of probe$/);
    assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.command.run", params: { name: "core.tab.select", params: null, surface: "tab-a" } } })).error.message, /^view call runtime.command.run core.tab.select is not a command of probe$/);
    assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.command.run", params: { name: "probe.run", params: null } } })).error.message, /^view call runtime.command.run requires a non-empty surface$/);
    assert.deepEqual(h.after(from), []);
  } finally {
    end();
    await h.close();
  }
});

test("runtime.data.get and runtime.data.set answer for the start project of the view", async () => {
  const h = await mountView("data-get-set", { workspace: P1_WORKSPACE, project: START_PROJECT });
  const from = wire.calls.length;
  // runtime.data.get {key: "note"}, runtime.data.set {key: "note", value: "kept"}, runtime.data.get {key: "note"}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.data.get", params: { key: "note" } } })).result, "default");
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.data.set", params: { key: "note", value: "kept" } } })).result, null);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.data.get", params: { key: "note" } } })).result, "kept");
  assert.deepEqual(patches(h, from), [{ kind: "patch", id: "p1", patch: { plugins: { probe: { note: { format: 1, value: "kept" } } } } }]);
  await h.close();
});

// contract: project-data.replace.requires-base
test("runtime.data.replace answers for the start project of the view and requires its base", async () => {
  const h = await mountView("data-replace", { workspace: P1_WORKSPACE, project: START_PROJECT });
  const from = wire.calls.length;
  // runtime.data.replace {key: "note", base: "default", value: "kept"}, and the same without base
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.data.replace", params: { key: "note", base: "default", value: "kept" } } })).result, true);
  assert.deepEqual(patches(h, from), [{ kind: "patch", id: "p1", patch: { plugins: { probe: { note: { format: 1, value: "kept" } } } } }]);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.data.replace", params: { key: "note", value: "x" } } })).error.message, /^view call runtime.data.replace requires base$/);
  assert.equal(patches(h, from).length, 1);
  await h.close();
});

// contract: project-data.dependency.reads-and-follows
test("runtime.data.get and runtime.data.on read and follow the project data of a dependency for the start project", async () => {
  const h = await mountView("data-dependency", { workspace: DEPENDENCY_WORKSPACE, project: START_PROJECT, plugin: "probe-reader" });
  const from = wire.calls.length;
  // runtime.data.get {key: "note", plugin: "other"}, runtime.data.on {plugin: "other"}, and the change of the note of other that the window reads
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe-reader", generation: 1, id: 1, command: "runtime.data.get", params: { key: "note", plugin: "other" } } })).result, "from other");
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe-reader", generation: 1, id: 2, command: "runtime.data.on", params: { plugin: "other" } } })).result, null);
  assert.equal(h.sent(from, ["viewEvent"]).length, 0);
  const change = playChange("data", { plugin: "other", key: "note", value: "moved" });
  assert.equal(change.plugin, "other", "the change names the dependency");
  compareProjectData([{ id: "p1", plugins: { other: { note: { format: 1, value: "from other" } } } }],
    [{ id: "p1", plugins: { other: { note: { format: 1, value: change.value } } } }]);
  await drained();
  assert.deepEqual(h.sent(from, ["viewEvent"]), [["viewEvent", { generation: 1, event: "data:other", data: { key: "note" }, surface: "probe-surface" }]]);
  await h.close();
});

// contract: project-data.dependency.refusals
test("runtime.data.set names another plugin, runtime.data.get names a plugin that is not a dependency, and runtime.data.on names the plugin itself, and each runs nothing", async () => {
  const h = await mountView("data-dependency-refused", { project: START_PROJECT, plugin: "probe-reader" });
  const from = wire.calls.length;
  // runtime.data.set {key: "note", value: "x", plugin: "other"}, runtime.data.get {key: "note", plugin: "other2"}, runtime.data.on {plugin: "probe-reader"}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe-reader", generation: 1, id: 1, command: "runtime.data.set", params: { key: "note", value: "x", plugin: "other" } } })).error.message, "view call runtime.data.set other is read-only for probe-reader: a view changes only the project data of its own plugin");
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe-reader", generation: 1, id: 2, command: "runtime.data.get", params: { key: "note", plugin: "other2" } } })).error.message, "view call runtime.data.get other2 is not a dependency of probe-reader");
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe-reader", generation: 1, id: 3, command: "runtime.data.on", params: { plugin: "probe-reader" } } })).error.message, "view call runtime.data.on probe-reader is not a dependency of probe-reader");
  assert.deepEqual(patches(h, from), []);
  await h.close();
});

test("runtime.data calls refuse a view whose start values carry no project, and run nothing", async () => {
  const h = await mountView("data-no-project", { project: null });
  const from = wire.calls.length;
  // runtime.data.get {key: "note"}, runtime.data.set {key: "note", value: "x"}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.data.get", params: { key: "note" } } })).error.message, /view call runtime.data.get requires a project/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.data.set", params: { key: "note", value: "x" } } })).error.message, /view call runtime.data.set requires a project/);
  assert.deepEqual(patches(h, from), []);
  await h.close();
});

// A view without a project subscribes too, since it follows the plugin keys of its plugin (docs/spec/plugins.md#plugin-data).
test("runtime.data.on subscribes to the changes of the project data of the start project, and a view without a project subscribes to the plugin keys", async () => {
  const h = await mountView("data-on", { workspace: P1_WORKSPACE, project: START_PROJECT });
  await h.mount("probe-surface-none", "probe", null);
  const from = wire.calls.length;
  // runtime.data.on, a write of the key note by the view, and runtime.data.on of a second view whose start values carry no project
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.data.on", params: null } })).result, null);
  assert.equal(h.sent(from, ["viewEvent"]).length, 0);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.data.set", params: { key: "note", value: "x" } } })).result, null);
  assert.deepEqual(h.sent(from, ["viewEvent"]), [["viewEvent", { generation: 1, event: "data", data: { key: "note" }, surface: "probe-surface" }]]);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface-none", plugin: "probe", generation: 1, id: 3, command: "runtime.data.on", params: null } })).result, null);
  assert.equal(h.sent(from, ["viewEvent"]).length, 1, "a write of a project key reaches no view without a project");
  await h.close();
});

test("runtime.data calls refuse a key that the plugin does not declare, and a key that is not text", async () => {
  const h = await mountView("data-key-refused", { project: START_PROJECT });
  const from = wire.calls.length;
  // runtime.data.get {key: "secret"}, runtime.data.set {key: "secret", value: 1}, runtime.data.get {key: ""}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.data.get", params: { key: "secret" } } })).error.message, /view call runtime.data.get secret is not a data key of probe/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.data.set", params: { key: "secret", value: 1 } } })).error.message, /view call runtime.data.set secret is not a data key of probe/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.data.get", params: { key: "" } } })).error.message, /view call runtime.data.get requires a non-empty key/);
  assert.deepEqual(patches(h, from), []);
  await h.close();
});

test("a forwarded tab.state.read returns the tab state of its surface", { timeout: 5000 }, async () => {
  const h = await mountView("tab-state-read", { id: "tab-view", plugin: "fixture-unload", unload: UNLOAD });
  h.store.write("tab-view", { format: 2, value: { count: 2 } });
  // tab.state.read
  assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "tab-view", plugin: "fixture-unload", generation: 1, id: 1, command: "tab.state.read", params: null } })).result, { count: 2 });
  await h.close();
});

test("tab.state.read is refused when the surface declares no tab state", { timeout: 5000 }, async () => {
  const h = await mountView("tab-state-read-undeclared");
  // tab.state.read, twice: a surface without surface.unload has no tab state handlers
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "tab.state.read", params: null } })).error.message, /tab state is not declared/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "tab.state.read", params: null } })).error.message, /tab state is not declared/);
  await h.close();
});

test("a command of another plugin is refused and runs nothing", { timeout: 5000 }, async () => {
  const h = await mountView("other-plugin-command");
  const from = wire.calls.length;
  // other.run {}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "other.run", params: {} } })).error.message, /belongs to other, not probe/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a core command runs through runCore and a command of the plugin through runOwned", async () => {
  const end = holdSurfaces(["probe-surface", "command", "probe.run"]);
  const h = await mountView("command-core-owned");
  const from = wire.calls.length;
  const before = ran.core.length;
  try {
    // core.tab.select {a: 1}... as the params of a core command, and probe.run {b: 2}
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "core.tab.select", params: { tab: "tab-a" } } })).result, null);
    assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "probe.run", params: { b: 2 } } })).result, { owned: true });
    assert.deepEqual(ran.core.slice(before), [{ name: "core.tab.select", params: { tab: "tab-a" }, cids: undefined }]);
    assert.deepEqual(h.sent(from, ["exposureForward"]).map(([, forward]) => [forward.surface, forward.method, forward.params]),
      [["probe-surface", "command.run", { name: "probe.run", params: { b: 2 }, surface: "probe-surface", caller: { kind: "surface", surface: "probe-surface" } }]],
      "a command of the plugin carries the surface of the calling view");
  } finally {
    end();
    await h.close();
  }
});

test("a call request without an integer id is refused and runs nothing", { timeout: 5000 }, async () => {
  const h = await mountView("call-without-id");
  const from = wire.calls.length;
  // core.surface.open {}, without an id
  const reply = (await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, command: "core.surface.open", params: {} } }));
  assert.match(reply.error.message, /has no integer id/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("tab.state.write stores the params as the tab state of its surface", { timeout: 5000 }, async () => {
  const h = await mountView("tab-state-write", { id: "tab-view", plugin: "fixture-unload", unload: UNLOAD });
  // tab.state.write {page: 3}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "tab-view", plugin: "fixture-unload", generation: 1, id: 1, command: "tab.state.write", params: { page: 3 } } })).result, null);
  assert.deepEqual(h.store.entry("tab-view").state, { format: 2, value: { page: 3 } });
  await h.close();
});

test("tab.state.write is refused when the surface declares no tab state", { timeout: 5000 }, async () => {
  const h = await mountView("tab-state-write-undeclared");
  const from = wire.calls.length;
  // tab.state.write {}, twice
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "tab.state.write", params: {} } })).error.message, /tab state is not declared/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "tab.state.write", params: {} } })).error.message, /tab state is not declared/);
  assert.deepEqual(h.after(from), [], "a refused write reached the host");
  await h.close();
});

// The overlay state of a tab overlay that declares state (docs/spec/plugins.md#overlay-state): the entry of the overlay surface id in the tab
// state store, beside the tab state of its tab, which stays refused to the overlay.
const OVERLAY = "overlay/tab-a/probe.gui";
const overlayOf = (state) => ({ tab: "tab-a", overlay: "probe.gui", pluginName: "Probe", state });
const overlayCall = (id, command, params) => ({ event: "view-call", payload: { surface: OVERLAY, plugin: "probe", generation: 1, id, command, params } });

// contract: tab-overlay.keeps-its-state
test("overlay.state.write stores the params as the entry of the overlay surface and overlay.state.read returns them", { timeout: 5000 }, async () => {
  const h = await mountView("overlay-state", { id: OVERLAY, overlay: overlayOf({ format: 3, maxBytes: 32 }) });
  assert.equal((await h.call(overlayCall(1, "overlay.state.read", null))).result, null, "an overlay without an entry reads null");
  assert.equal((await h.call(overlayCall(2, "overlay.state.write", { draft: "hi", queue: ["a"] }))).result, null);
  assert.deepEqual(h.store.entry(OVERLAY), { state: { format: 3, value: { draft: "hi", queue: ["a"] } } });
  assert.equal(h.store.entry("tab-a"), null, "the overlay state is not the tab state of its tab");
  assert.deepEqual((await h.call(overlayCall(3, "overlay.state.read", null))).result, { draft: "hi", queue: ["a"] });
  assert.equal((await h.call(overlayCall(4, "overlay.state.write", { draft: "x".repeat(40) }))).error.message,
    `tab overlay ${OVERLAY} state of 52 bytes exceeds 32`);
  assert.deepEqual(h.store.entry(OVERLAY).state.value, { draft: "hi", queue: ["a"] }, "a refused write keeps the stored state");
  h.store.write(OVERLAY, { format: 2, value: { draft: "old" } });
  assert.equal((await h.call(overlayCall(5, "overlay.state.read", null))).error.message, `tab overlay ${OVERLAY} state format 2 is not 3`);
  assert.equal((await h.call(overlayCall(6, "tab.state.read", null))).error.message, "view call tab.state.read is not served to a tab overlay");
  await h.store.flush();
  await h.close();
});

// contract: tab-overlay.keeps-its-state
test("overlay.state calls are refused for a tab overlay without state and for a tab", { timeout: 5000 }, async () => {
  const h = await mountView("overlay-state-undeclared", { id: OVERLAY, overlay: overlayOf(null) });
  const from = wire.calls.length;
  assert.equal((await h.call(overlayCall(1, "overlay.state.read", null))).error.message, "view call overlay.state.read: the overlay state is not declared");
  assert.equal((await h.call(overlayCall(2, "overlay.state.write", {}))).error.message, "view call overlay.state.write: the overlay state is not declared");
  assert.deepEqual(h.after(from), [], "a refused write reached the host");
  await h.close();
  const tab = await mountView("overlay-state-tab", { id: "tab-view", plugin: "fixture-unload", unload: UNLOAD });
  const call = (id, command, params) => tab.call({ event: "view-call", payload: { surface: "tab-view", plugin: "fixture-unload", generation: 1, id, command, params } });
  assert.equal((await call(1, "overlay.state.read", null)).error.message, "view call overlay.state.read is served to a tab overlay only");
  assert.equal((await call(2, "overlay.state.write", {})).error.message, "view call overlay.state.write is served to a tab overlay only");
  assert.equal(tab.store.entry("tab-view"), null, "a refused write stores nothing");
  await tab.close();
});

test("runtime.native.call runs the host call of the surface with its name and payload", { timeout: 5000 }, async () => {
  const h = await mountView("native-call");
  const from = wire.calls.length;
  // runtime.native.call {name: "exposureReply", payload: {id: 7, result: "a"}}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.call", params: { name: "exposureReply", payload: { id: 7, result: "a" } } } })).result, null);
  assert.deepEqual(h.after(from), [{ name: "exposureReply", payload: { id: 7, result: "a", surface: "probe-surface" } }]);
  await h.close();
});

test("runtime.native.call refuses a missing or empty name and runs nothing", { timeout: 5000 }, async () => {
  const h = await mountView("native-call-empty-name");
  const from = wire.calls.length;
  // runtime.native.call {name: ""}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.call", params: { name: "" } } })).error.message, /requires a non-empty name/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

// The page registers its listener of the sidecar failures with the first call that needs it, and keeps it for the rest of the run. This
// test is the first of the file that does, so its case is the one that delivers the failure of the sidecar.
test("a subscription call of the view runs its page subscription and replies null", async () => {
  const notices505 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.on", params: { name: "document-state" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.sidecar.on", params: { id: "probe", sidecar: "fixture-sidecar" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.sidecar.onFailure", params: { id: "probe-surface" } } }];
  let next505 = 0;
  const h = await mountView("subscription-calls");
  const from = wire.calls.length;
  // runtime.native.on {name: "document-state"}, runtime.sidecar.on {id: "probe", sidecar: "fixture-sidecar"} and runtime.sidecar.onFailure {id: "probe-surface"}
  for (let n = 0; n < 3; n += 1) assert.equal((await h.call(notices505[next505++])).result, null);
  assert.deepEqual(h.sent(from, ["viewSidecarRoute"]), [["viewSidecarRoute", { generation: 1, sidecar: "fixture-sidecar", id: "probe", on: true, surface: "probe-surface" }]]);
  // The host event document-state of the surface and the failure of its sidecar reach the view as events.
  wire.deliverNotice({ event: "document-state", payload: { surface: "probe-surface", name: "doc", url: "https://example.test/" } });
  wire.deliverNotice({ event: "sidecar-failure", payload: { sidecar: "fixture-sidecar", surface: "probe-surface", reason: "the sidecar ended" } });
  await drained();
  assert.deepEqual(h.sent(from, ["viewEvent"]), [
    ["viewEvent", { generation: 1, event: "document-state", data: { surface: "probe-surface", name: "doc", url: "https://example.test/" }, surface: "probe-surface" }],
    ["viewEvent", { generation: 1, event: "sidecar.failure", data: { id: "probe-surface", reason: "the sidecar ended" }, surface: "probe-surface" }],
  ]);
  await h.close();
});

test("runtime.sidecar.send sends the body with its correlation identifiers through the named sidecar", { timeout: 5000 }, async () => {
  const h = await mountView("sidecar-send");
  const from = wire.calls.length;
  // runtime.sidecar.send {id: "probe-surface", sidecar: "fixture-sidecar", body: {n: 1}, cids: ["c1"]}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.sidecar.send", params: { id: "probe-surface", sidecar: "fixture-sidecar", body: { n: 1 }, cids: ["c1"] } } })).result, null);
  assert.deepEqual(h.after(from), [{ name: "viewSidecarSend",
    payload: { source: "probe-surface", generation: 1, sidecar: "fixture-sidecar", surface: "probe-surface", body: { n: 1 }, cids: ["c1"] } }]);
  // runtime.sidecar.send without a sidecar, and with an empty one
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.sidecar.send", params: { id: "probe-surface", body: 1, cids: [] } } })).error.message, /requires a non-empty sidecar/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.sidecar.send", params: { id: "probe-surface", sidecar: "", body: 1, cids: [] } } })).error.message, /requires a non-empty sidecar/);
  assert.equal(h.after(from).length, 1, "a send without a sidecar name reached the runtime");
  await h.close();
});

test("runtime.clipboard.read returns the text of the clipboard and refuses an unknown type", { timeout: 5000 }, async () => {
  const h = await mountView("clipboard-read-text");
  const from = wire.calls.length;
  // runtime.clipboard.read "text"
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.clipboard.read", params: "text" } })).result, "text value");
  assert.deepEqual(h.after(from), [{ name: "clipboardRead", payload: { type: "text", userInitiated: true } }]);
  // runtime.clipboard.read "image"
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.clipboard.read", params: "image" } })).error.message, /runtime.clipboard.read image is not served/);
  assert.equal(h.after(from).length, 1);
  await h.close();
});

test("runtime.clipboard.read png returns the binary id of the PNG in the view store, or null when the clipboard holds none", { timeout: 5000 }, async () => {
  const h = await mountView("clipboard-read-png");
  const from = wire.calls.length;
  // runtime.clipboard.read "png"
  assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.clipboard.read", params: "png" } })).result, { present: true, type: "png", binary: BINARY_ID });
  // runtime.clipboard.read "png", answered with an absent PNG
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.clipboard.read", params: "png" } })).result, null);
  assert.deepEqual(h.after(from), [
    { name: "clipboardReadViewPNG", payload: { userInitiated: true, surface: "probe-surface" } },
    { name: "clipboardReadViewPNG", payload: { userInitiated: true, surface: "probe-surface" } },
  ]);
  await h.close();
});

test("runtime.clipboard.read png refuses a host reply without a binary id", { timeout: 5000 }, async () => {
  const h = await mountView("clipboard-read-png-invalid");
  // runtime.clipboard.read "png", answered with {present: true, type: "png", data: "AQID"}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.clipboard.read", params: "png" } })).error.message,
    /clipboard png reply of the host is invalid: \{"present":true,"type":"png","data":"AQID"\}/);
  await h.close();
});

test("runtime.clipboard.persistPNG persists the PNG of a binary id of the view store and returns the shell path", { timeout: 5000 }, async () => {
  const h = await mountView("clipboard-persist-png");
  const from = wire.calls.length;
  // runtime.clipboard.persistPNG {binary: BINARY_ID}
  assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.clipboard.persistPNG", params: { binary: "0123456789abcdef0123456789abcdef" } } })).result, { path: "/tmp/it's.png", shellQuotedPath: "'/tmp/it'\\''s.png'" });
  assert.deepEqual(h.after(from), [{ name: "clipboardPersistViewPNG", payload: { binary: BINARY_ID, surface: "probe-surface" } }]);
  await h.close();
});

test("runtime.clipboard.persistPNG refuses params without a binary id, and base64 data, and persists nothing", { timeout: 5000 }, async () => {
  const h = await mountView("clipboard-persist-png-refused");
  const from = wire.calls.length;
  // runtime.clipboard.persistPNG "AQID"
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.clipboard.persistPNG", params: "AQID" } })).error.message, /requires an object/);
  // runtime.clipboard.persistPNG {}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.clipboard.persistPNG", params: {} } })).error.message, /requires binary, the id of an upload to the binary path of the view/);
  // runtime.clipboard.persistPNG {binary: "ABC"}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.clipboard.persistPNG", params: { binary: "ABC" } } })).error.message, /requires binary, the id of an upload to the binary path of the view/);
  // runtime.clipboard.persistPNG {data: "AQID"}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "runtime.clipboard.persistPNG", params: { data: "AQID" } } })).error.message, /takes the binary id of an upload, not base64 data/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("runtime.clipboard.writeText writes the text and replies null", { timeout: 5000 }, async () => {
  const h = await mountView("clipboard-write-text");
  const from = wire.calls.length;
  // runtime.clipboard.writeText "hi"
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.clipboard.writeText", params: "hi" } })).result, null);
  assert.deepEqual(h.after(from), [{ name: "clipboardWriteText", payload: "hi" }]);
  await h.close();
});

test("runtime.links.open opens the link of its params", { timeout: 5000 }, async () => {
  const h = await mountView("links-open");
  const from = wire.calls.length;
  // runtime.links.open "https://example.test"
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.links.open", params: "https://example.test" } })).result, null);
  assert.deepEqual(h.after(from), [{ name: "linkOpen", payload: { url: "https://example.test" } }]);
  await h.close();
});

test("the tab reports of a view reach the handlers of its surface and reply null", { timeout: 5000 }, async () => {
  const notices612 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "tab.title", params: "문서" } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "tab.footer", params: "1 of 3" } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "tab.directory", params: "/tmp" } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "tab.modified", params: true } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, command: "tab.error", params: "저장하지 못했습니다" } }];
  let next612 = 0;
  const h = await mountView("tab-reports");
  const from = wire.calls.length;
  // tab.title, tab.footer "1 of 3", tab.directory "/tmp", tab.modified true and tab.error, with the Korean title and error of the case
  for (let id = 1; id <= 5; id += 1) assert.equal((await h.call(notices612[next612++])).result, null);
  assert.deepEqual([reports.tabLabel(h.id), reports.tabFooter(h.id), reports.tabModified(h.id), reports.tabError(h.id)],
    ["문서", "1 of 3", true, "저장하지 못했습니다"]);
  assert.deepEqual(h.after(from), []);
  await h.close();
  reports.reportModified(h.id, false);
});

test("tab.notify takes the notice record and replies its id, tab.progress and tab.done take their fields, and tab.keep takes {reason, on}", { timeout: 5000 }, async () => {
  const h = await mountView("tab-notify-keep");
  // tab.notify {kind: "progress", title, action, system: true}, which replies the id of the notice
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "tab.notify", params: { kind: "progress", title: "빌드", text: "", action: { label: "중지", command: "probe.stop", params: { job: 1 } }, system: true } } })).result, "notice-1");
  // tab.progress {id: "notice-1", progress: 0.5}, then tab.done {id, kind: "success", title}, then tab.keep {reason: "busy", on: true}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "tab.progress", params: { id: "notice-1", progress: 0.5 } } })).result, null);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "tab.done", params: { id: "notice-1", kind: "success", title: "끝났습니다" } } })).result, null);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "tab.keep", params: { reason: "busy", on: true } } })).result, null);
  assert.deepEqual(reports.tabNotices().filter(([tab]) => tab === h.id), [[h.id, "빌드"]], "the system notice is kept under its tab");
  assert.deepEqual(reports.tabKeeps(h.id), ["keep:busy"]);
  await h.close();
});

test("tab.keep with on false clears the busy keep that the same view set with on true", { timeout: 5000 }, async () => {
  const h = await mountView("tab-keep-off");
  // tab.keep {reason: "busy", on: true}, then tab.keep {reason: "busy", on: false}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "tab.keep", params: { reason: "busy", on: true } } })).result, null);
  assert.deepEqual(reports.tabKeeps(h.id), ["keep:busy"]);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "tab.keep", params: { reason: "busy", on: false } } })).result, null);
  assert.deepEqual(reports.tabKeeps(h.id), []);
  await h.close();
});

test("tab.focus records the {name, index} of the view, clears it with null, and refuses any other value", { timeout: 5000 }, async () => {
  const h = await mountView("tab-focus");
  const from = wire.calls.length;
  // tab.focus {name: "doc", index: 2}, then null, then {name: "", index: 0}, which is refused
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "tab.focus", params: { name: "doc", index: 2 } } })).result, null);
  assert.deepEqual(viewFocusOf(h.id), { name: "doc", index: 2 });
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "tab.focus", params: null } })).result, null);
  assert.equal(viewFocusOf(h.id), null);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "tab.focus", params: { name: "", index: 0 } } })).error.message, 'view call tab.focus requires {name, index} or null, not {"name":"","index":0}');
  assert.equal(viewFocusOf(h.id), null, "a refused value records nothing");
  assert.deepEqual(h.after(from), [], "the page sends no host call for a focus");
  await h.close();
});

test("core.file.place runs the core command with the params of the view and replies its result", { timeout: 5000 }, async () => {
  const h = await mountView("core-file-place");
  const before = ran.core.length;
  // core.file.place {name: "notes.txt"}, which the registered core command answers with null
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "core.file.place", params: { name: "notes.txt" } } })).result, null);
  assert.deepEqual(ran.core.slice(before), [{ name: "core.file.place", params: { name: "notes.txt" }, cids: undefined }]);
  await h.close();
});

test("tab.notify, tab.progress, tab.done and tab.keep refuse the params that the check refuses, and run nothing", { timeout: 5000 }, async () => {
  const notices682 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "tab.notify", params: "끝났습니다" } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "tab.notify", params: { text: "끝났습니다", policy: "system" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "tab.notify", params: { kind: "loud", title: "빌드", text: "" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "tab.notify", params: { kind: "info", title: "", text: "x" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, command: "tab.notify", params: { kind: "info", title: "빌드", text: "a\u0007" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 6, command: "tab.notify", params: { kind: "info", title: "빌드", text: "x", action: { label: "", command: "probe.stop" } } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 7, command: "tab.notify", params: { kind: "info", title: "빌드", text: "x", system: "yes" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 8, command: "tab.progress", params: { id: "notice-1", progress: 1.5 } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 9, command: "tab.progress", params: { id: "", progress: 0.5 } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 10, command: "tab.done", params: { id: "notice-1", kind: "info", title: "끝" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 11, command: "tab.keep", params: null } }];
  let next682 = 0;
  const h = await mountView("tab-notify-keep-refused");
  // The refusals of the case in order: a string, the policy field, an invalid kind, title, text and action, system, progress, id, done kind, and keep null
  const refusals = [
    "view call tab.notify requires an object",
    "a notice takes only kind, title, text, action and system; found policy",
    "a notice kind must be success, info, warning, error or progress",
    "a notice title must be 1 to 120 characters without control characters",
    "a notice text must be 0 to 1024 characters without control characters",
    "a notice action label must be 1 to 24 characters",
    "a notice system must be true or false",
    "a notice progress must be a number from 0 to 1, or null while the amount is unknown",
    "a notice id must be a non-empty string",
    "a finished notice must be success or error",
    "view call tab.keep requires an object",
  ];
  for (const message of refusals) assert.equal((await h.call(notices682[next682++])).error.message, message);
  assert.deepEqual(reports.tabKeeps(h.id), []);
  await h.close();
});

test("runtime.log writer batches are not handled by the workbench view-call relay", { timeout: 5000 }, async () => {
  const h = await mountView("log-batch");
  const from = wire.calls.length;
  // runtime.log {action: "batch", events: []}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.log", params: { action: "batch", events: [] } } })).error.message, "view call runtime.log is not served");
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a view call runtime.log.levels is refused as not served and runs no subscription", { timeout: 5000 }, async () => {
  // A view has no level query: the record is passed to runtime.log and the writer of the event log decides (docs/spec/native-surfaces.md).
  const h = await mountView("log-levels");
  const from = wire.calls.length;
  // runtime.log.levels
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.log.levels", params: null } })).error.message, "view call runtime.log.levels is not served");
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("the workbench does not accept the earlier single-record runtime.log payload", { timeout: 5000 }, async () => {
  const h = await mountView("log-single");
  const from = wire.calls.length;
  // runtime.log {level: "info", event: "saved", fields: {}}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.log", params: { level: "info", event: "saved", fields: {} } } })).error.message, "view call runtime.log is not served");
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("runtime.error writes the error line of the view to the application log with its surface and replies null", { timeout: 5000 }, async () => {
  const h = await mountView("error-line");
  const from = wire.calls.length;
  // runtime.error {where: "save", text: "disk full"}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.error", params: { where: "save", text: "disk full" } } })).result, null);
  await flushEvents();
  const batch = wire.calls.slice(from).find(({ name, payload }) => name === "log" && payload.action === "batch");
  assert.deepEqual(batch.payload.events.filter(({ level }) => level === "error").map(({ event, fields }) => [event, fields]),
    [["workbench.record.error", { where: "surface probe-surface save", text: "disk full" }]]);
  await h.close();
});

test("runtime.error refuses a place or a text that the error line cannot carry and writes nothing", { timeout: 5000 }, async () => {
  const notices734 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.error", params: { where: "", text: "disk full" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.error", params: { where: "save: now", text: "disk full" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "runtime.error", params: { where: "save\nnow", text: "disk full" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, command: "runtime.error", params: { where: 7, text: "disk full" } } }];
  let next734 = 0;
  const notices737 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 6, command: "runtime.error", params: { where: "save", text: "" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 7, command: "runtime.error", params: { where: "save", text: null } } }];
  let next737 = 0;
  const h = await mountView("error-refused");
  const from = wire.calls.length;
  // runtime.error "disk full"
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.error", params: "disk full" } })).error.message, /view call runtime\.error requires an object/);
  // runtime.error with the places "", "save: now", "save\nnow" and 7
  for (let n = 0; n < 4; n += 1) {
    assert.match((await h.call(notices734[next734++])).error.message, /view call runtime\.error requires a non-empty where without a control character or ": "/);
  }
  // runtime.error with the texts "" and null
  for (let n = 0; n < 2; n += 1) assert.match((await h.call(notices737[next737++])).error.message, /view call runtime\.error requires a non-empty text/);
  await flushEvents();
  assert.deepEqual(wire.calls.slice(from).filter(({ name, payload }) => name === "log" && payload.events.some(({ level }) => level === "error")), []);
  await h.close();
});

test("runtime.contributions returns the connected items of the point with their modules on the core root and the folders of their contributors", async () => {
  installContributions(CONTRIBUTORS());
  const h = await mountView("contributions");
  const from = wire.calls.length;
  // runtime.contributions {point: "language"} and {point: "format"}
  assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.contributions", params: { point: "language" } } })).result, [
    { plugin: "one", index: 0, item: { name: "one" }, module: "soksak://core/modules/@scope/plugin-one/ui/one.js", folder: "/installed/plugin" },
    { plugin: "two", index: 1, item: { name: "two" }, module: "soksak://core/modules/@scope/plugin-two/ui/two.js", folder: "/installed/plugin" },
  ]);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.contributions", params: { point: "format" } } })).error.message, /extension point format is not declared by probe/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("runtime.contributions.fail makes the named connected item invalid with its reason and replies null", async () => {
  installContributions(CONTRIBUTORS());
  const h = await mountView("contributions-fail");
  // runtime.contributions.fail {point: "language", plugin: "two", index: 1, reason: "extend is not a function"}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.contributions.fail", params: { point: "language", plugin: "two", index: 1, reason: "extend is not a function" } } })).result, null);
  assert.deepEqual(contributionsState().map(({ plugin, index, state, reason }) => [plugin, index, state, reason]), [
    ["one", 0, "connected", null],
    ["two", 0, "version-mismatch", "range ^2.0.0 does not contain probe.language 1.0.0"],
    ["two", 1, "invalid", "extend failed: extend is not a function"],
  ]);
  await h.close();
});

test("runtime.contributions.fail refuses an item that is not connected and a reason that is not text", async () => {
  installContributions(CONTRIBUTORS());
  const h = await mountView("contributions-fail-refused");
  // runtime.contributions.fail of the entry 0 of two, which is not connected, and of the entry 1 with an empty reason
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.contributions.fail", params: { point: "language", plugin: "two", index: 0, reason: "broken" } } })).error.message, /view call runtime\.contributions\.fail: language has no connected item 0 of two/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.contributions.fail", params: { point: "language", plugin: "two", index: 1, reason: "" } } })).error.message, /view call runtime\.contributions\.fail requires a non-empty reason/);
  assert.deepEqual(contributionsState().map(({ state }) => state), ["connected", "version-mismatch", "connected"]);
  await h.close();
});

test("runtime.shortcuts.read returns the rows of the workbench and view owners, and no native menu row", async () => {
  const h = await mountView("shortcuts-read");
  // runtime.shortcuts.read: the rows of packages/workbench/shortcuts.json whose owner is the workbench or the view
  assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.shortcuts.read", params: null } })).result, [
    { key: "shift+cmd+n", owner: "workbench", command: "core.window.new" },
    { key: "cmd+Backspace", owner: "workbench", command: "core.home.confirm" },
    { key: "cmd+o", owner: "workbench", command: "core.home.search.focus" },
    { key: "cmd+f", owner: "workbench", command: "core.settings-tab.find.focus" },
    { key: "cmd+b", owner: "workbench", command: "core.sidebar.toggle" },
    { key: "opt+cmd+b", owner: "workbench", command: "core.sidebar.toggle" },
    { key: "shift+cmd+j", owner: "workbench", command: "core.sidebar.toggle" },
    { key: "cmd+j", owner: "workbench", command: "core.sidebar.toggle" },
    { key: "ArrowUp", owner: "workbench", command: "core.home.select" },
    { key: "ArrowDown", owner: "workbench", command: "core.home.select" },
    { key: "Escape", owner: "workbench", command: "core.home.search" },
    { key: "Enter", owner: "workbench", command: "core.rename.commit" },
    { key: "Escape", owner: "workbench", command: "core.rename.cancel" },
    { key: "Enter", owner: "workbench", command: "core.home.open" },
    { key: "Escape", owner: "workbench", command: "core.picker.close" },
    { key: "Tab", owner: "workbench", command: "core.picker.close" },
    { key: "shift+Tab", owner: "workbench", command: "core.picker.close" },
    { key: "ArrowUp", owner: "workbench", command: "core.picker.focus" },
    { key: "ArrowDown", owner: "workbench", command: "core.picker.focus" },
    { key: " ", owner: "workbench", command: "core.settings.change" },
    { key: "Escape", owner: "workbench", command: "core.toasts.list" },
    { key: "Escape", owner: "workbench", command: "core.notices.toggle" },
    { key: "Escape", owner: "workbench", command: "core.modal.dismiss" },
    { key: "Escape", owner: "view", command: "none" },
    { key: "text input keys", owner: "view", command: "none" },
  ]);
  await h.close();
});

test("runtime.shortcuts.missing and runtime.shortcuts.run are not served and write nothing", async () => {
  const notices814 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.shortcuts.missing", params: { key: "cmd+j" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.shortcuts.run", params: { key: "cmd+j" } } }];
  let next814 = 0;
  const h = await mountView("shortcuts-not-served");
  const from = wire.calls.length;
  const before = ran.core.length;
  // runtime.shortcuts.missing and runtime.shortcuts.run, each with {key: "cmd+j"}
  for (const command of ["runtime.shortcuts.missing", "runtime.shortcuts.run"]) {
    assert.match((await h.call(notices814[next814++])).error.message, new RegExp(`view call ${command.replace(/\./g, "\\.")} is not served`));
  }
  await flushEvents();
  assert.deepEqual(wire.calls.slice(from).filter(({ name, payload }) => name === "log" && payload.events.some(({ event }) => event === "workbench.input.shortcut.failed")), []);
  assert.deepEqual(h.sent(from, ["exposureForward", "workspace", "viewEvent"]), []);
  assert.equal(ran.core.length, before);
  await h.close();
});

test("runtime.command runs a core command through runCore, and a failed workbench row writes workbench.input.shortcut.failed", async () => {
  const h = await mountView("command-core-shortcut");
  const from = wire.calls.length;
  const before = ran.core.length;
  const failures = () => wire.calls.slice(from).filter(({ name, payload }) => name === "log" && payload.action === "batch")
    .flatMap(({ payload }) => payload.events).filter(({ event }) => event === "workbench.input.shortcut.failed").map(({ level, fields }) => [level, fields]);
  // core.home.search.focus is a row of the workbench in shortcuts.json: it runs, then it fails; core.tab.select is no row and fails
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "core.home.search.focus", params: {} } })).result, null);
  assert.deepEqual(ran.core.slice(before), [{ name: "core.home.search.focus", params: {}, cids: undefined }]);
  failing.add("core.home.search.focus");
  failing.add("core.tab.select");
  try {
    assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "core.home.search.focus", params: {} } })).error.message, /no focus target/);
    await flushEvents();
    assert.deepEqual(failures(), [["error", { plugin: "probe", command: "core.home.search.focus" }]]);
    assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "core.tab.select", params: { tab: "current" } } })).error.message, /no focus target/);
    await flushEvents();
    assert.equal(failures().length, 1, "a core command that is not a workbench row wrote a shortcut record");
  } finally {
    failing.clear();
  }
  await h.close();
});

test("runtime.textSize.read returns the scale of the surface and runtime.textSize.on subscribes once", async () => {
  setSurfaceTextSize(() => 1.5);
  const h = await mountView("text-size");
  const from = wire.calls.length;
  try {
    // runtime.textSize.read, runtime.textSize.on twice, and a change of the scale
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.textSize.read", params: null } })).result, 1.5);
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.textSize.on", params: null } })).result, null);
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.textSize.on", params: null } })).result, null);
    assert.deepEqual(h.sent(from, ["viewEvent"]), []);
    // The change of the scale that the case records before the push, applied through the scale of the surface
    const change = playChange("textSize", { value: 2 });
    setSurfaceTextSize(() => change.value);
    notifyTextSize();
    await drained();
    assert.deepEqual(h.sent(from, ["viewEvent"]), [["viewEvent", { generation: 1, event: "textSize", data: change.value, surface: "probe-surface" }]]);
  } finally {
    setSurfaceTextSize(() => 1);
  }
  await h.close();
});

test("runtime.log.levels.on subscribes the view to the changes of the stored levels", async () => {
  // A page reads the stored levels to skip building data that the writer would not store (docs/spec/native-surfaces.md#view-surfaces).
  const kept = logGate.classes();
  const h = await mountView("log-levels-on");
  const from = wire.calls.length;
  try {
    // runtime.log.levels.on, and a change of the policy of the page gate
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.log.levels.on", params: null } })).result, null);
    const change = playChange("logLevels", { value: {"lifecycle":"info","input":"error","call":"error","io":"error","frame":"error"} });
    logGate.set(change.value);
    await drained();
    assert.deepEqual(h.sent(from, ["viewEvent"]), [["viewEvent", { generation: 1, event: "log.levels", data: change.value, surface: "probe-surface" }]]);
  } finally {
    logGate.set(kept);
  }
  await h.close();
});

test("runtime.settings.on pushes nothing when only the setting of another plugin changes", async () => {
  const h = await mountView("settings-other");
  await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.settings.read", params: null } });
  await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.settings.on", params: null } });
  await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.settings.on", params: null } });
  const from = wire.calls.length;
  // The window changes the setting x of other and keeps the home of probe, so the view receives no value that it has not read.
  const change = playChange("settings", { value: {"home":"https://example.test"} });
  try {
    beginSettings({ common: { "probe.home": change.value.home, "other.x": "changed" }, projects: [] }, null);
    await drained();
    assert.deepEqual(h.sent(from, ["viewEvent"]), []);
  } finally {
    beginSettings({ common: {}, projects: [] }, null);
    await h.close();
  }
});

test("runtime.settings.read returns the settings of the plugin and runtime.settings.on subscribes once", async () => {
  const h = await mountView("settings");
  const from = wire.calls.length;
  // runtime.settings.read, runtime.settings.on twice, and a change of the setting probe.home
  assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.settings.read", params: null } })).result, { home: "https://example.test" });
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.settings.on", params: null } })).result, null);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.settings.on", params: null } })).result, null);
  // The changed setting that the case records before the push, applied through the settings of the plugin
  const change = playChange("settings", { value: {"home":"https://changed.test"} });
  try {
    beginSettings({ common: { "probe.home": change.value.home }, projects: [] }, null);
    await drained();
    assert.deepEqual(h.sent(from, ["viewEvent"]), [["viewEvent", { generation: 1, event: "settings", data: change.value, surface: "probe-surface" }]]);
  } finally {
    // The settings of the module outlive the test, so the common settings return even when an assertion fails.
    beginSettings({ common: {}, projects: [] }, null);
  }
  await h.close();
});

test("a view event that the host refuses is reported on the window with its text, and the view keeps its subscription", { timeout: 5000 }, async () => {
  const h = await mountView("push-refused");
  await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.settings.read", params: null } });
  await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.settings.on", params: null } });
  await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.settings.on", params: null } });
  const change = playChange("settings", { value: {"home":"https://changed.test"} });
  try {
    beginSettings({ common: { "probe.home": change.value.home }, projects: [] }, null);
    await drained();
    assert.ok(documentErrors.some((text) => text.includes("view event settings: the host refused the view event")), `no window error names the refused push: ${JSON.stringify(documentErrors)}`);
  } finally {
    // The settings of the module outlive the test, so the common settings return even when an assertion fails.
    beginSettings({ common: {}, projects: [] }, null);
  }
  await h.close();
});

test("a runtime or tab entry that the route does not serve is refused as not served", { timeout: 5000 }, async () => {
  const h = await mountView("entry-not-served");
  const from = wire.calls.length;
  // runtime.unknown.run {}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.unknown.run", params: {} } })).error.message, /runtime.unknown.run is not served/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a cancel ends the pending call, which replies cancelled, and the pending call is removed", { timeout: 5000 }, async () => {
  const h = await mountView("cancel-pending");
  const from = wire.calls.length;
  // runtime.sidecar.send with the id 5, whose host reply is held
  assert.deepEqual(await h.deliver({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, command: "runtime.sidecar.send", params: { id: "probe-surface", sidecar: "fixture-sidecar", body: 1, cids: [] } } }), []);
  assert.deepEqual(h.after(from).map(({ name }) => name), ["viewSidecarSend"]);
  // the cancel of the call 5 replies for the call that it ends
  const [cancelled] = await h.deliver({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, cancel: true } });
  assert.deepEqual([cancelled.id, cancelled.error.message], [5, "cancelled"]);
  // the call 5 is removed from the pending calls, so the id 5 serves a later call
  assert.deepEqual([(await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, command: "runtime.links.open", params: "https://example.test" } })).id, wire.calls.at(-1).name], [5, "viewReply"]);
  wire.release();
  await h.close();
});

test("a program run reaches programRun with its arguments, a cancel ends it with programCancel, and a later run replies its result", { timeout: 5000 }, async () => {
  const h = await mountView("program-run");
  const from = wire.calls.length;
  // runtime.program.run {name: "probe-tool", args: ["a"]} with the id 5, whose host reply is held
  assert.deepEqual(await h.deliver({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, command: "runtime.program.run", params: { name: "probe-tool", args: ["a"] } } }), []);
  assert.deepEqual(h.after(from).map(({ name }) => name), ["programRun"]);
  // the cancel of the run 5 ends it in the host, and the call 5 replies for the call that it ends
  const [cancelled] = await h.deliver({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, cancel: true } });
  assert.deepEqual([cancelled.id, cancelled.error.message], [5, "cancelled"]);
  assert.deepEqual(h.after(from).map(({ name }) => name), ["programRun", "programCancel"]);
  // runtime.program.run {name: "probe-tool"} with the id 6 replies the host result, and no arguments are sent as an empty list
  const reply = await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 6, command: "runtime.program.run", params: { name: "probe-tool" } } });
  assert.deepEqual([reply.id, reply.result.code, reply.result.stdout], [6, 0, "ok"]);
  wire.release();
  await h.close();
});

// contract: files.watch.view-call-passes-to-the-host, files.watch.view-call-refuses-its-form
test("a file watch passes to filesWatch with the generation of the call, an unwatch to filesUnwatch, and a call of another form runs nothing", { timeout: 5000 }, async () => {
  const h = await mountView("files-watch");
  const from = wire.calls.length;
  const call = (id, command, params) => h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id, command, params } });
  assert.deepEqual((await call(5, "runtime.files.watch", { paths: ["/notes"], recursive: true })).result, { watch: 1 });
  // A watch without recursive watches the paths alone.
  assert.deepEqual((await call(6, "runtime.files.watch", { paths: ["/notes/a.md"] })).result, { watch: 2 });
  assert.deepEqual(wire.calls.slice(from).filter(({ name }) => name === "filesWatch").map(({ payload }) => payload), [
    { generation: 1, paths: ["/notes"], recursive: true, surface: "probe-surface" },
    { generation: 1, paths: ["/notes/a.md"], recursive: false, surface: "probe-surface" },
  ]);
  const watches = wire.calls.length;
  assert.equal((await call(7, "runtime.files.watch", { paths: [] })).error.message, "view call runtime.files.watch requires paths as a non-empty array of texts");
  assert.equal((await call(8, "runtime.files.watch", { paths: ["/notes"], recursive: "yes" })).error.message, "view call runtime.files.watch requires recursive as a boolean");
  assert.deepEqual(wire.calls.slice(watches).map(({ name }) => name), ["viewReply", "viewReply"]);
  assert.equal((await call(9, "runtime.files.unwatch", { watch: 1 })).result, null);
  // The refusal of the host is the error of the call.
  assert.equal((await call(10, "runtime.files.unwatch", { watch: 1 })).error.message, "file watch: no watch 1");
  const unwatches = wire.calls.length;
  assert.equal((await call(11, "runtime.files.unwatch", { watch: 0 })).error.message, "view call runtime.files.unwatch requires watch as a positive integer");
  assert.deepEqual(wire.calls.slice(unwatches).map(({ name }) => name), ["viewReply"]);
  await h.close();
});

test("a cancel of a call that has no pending call ends nothing", { timeout: 5000 }, async () => {
  const h = await mountView("cancel-none");
  const from = wire.calls.length;
  // the cancel of the call 9, which is not pending
  assert.deepEqual(await h.deliver({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 9, cancel: true } }), []);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a call whose id is pending is refused", { timeout: 5000 }, async () => {
  const h = await mountView("pending-id-refused");
  // runtime.sidecar.send with the id 6, whose host reply is held
  assert.deepEqual(await h.deliver({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 6, command: "runtime.sidecar.send", params: { id: "probe-surface", sidecar: "fixture-sidecar", body: 1, cids: [] } } }), []);
  // runtime.links.open with the id 6
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 6, command: "runtime.links.open", params: "https://example.test" } })).error.message, /view call 6 is already pending/);
  // the cancel of the call 6 replies for the first call
  const [cancelled] = await h.deliver({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 6, cancel: true } });
  assert.deepEqual([cancelled.id, cancelled.error.message], [6, "cancelled"]);
  wire.release();
  await h.close();
});


test("runtime.status.watch subscribes a core status or a status of the plugin and runtime.status.unwatch ends it", async () => {
  const h = await mountView("status-watch-core");
  const from = wire.calls.length;
  const events = () => h.sent(from, ["viewEvent"]).map(([, payload]) => [payload.data.name, payload.data.value]);
  // runtime.status.watch {name: "core.grid"}, and of probe.count, which no surface registers and which the page answers with null; the value of core.grid changes; the unwatch of core.grid
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.status.watch", params: { name: "core.grid" } } })).result, null);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.status.watch", params: { name: "probe.count" } } })).result, null);
  // The change of core.grid that the case records before its push, applied through the grid of the window
  const change = playChange("status", { name: "core.grid", value: "a" });
  assert.equal(change.name, "core.grid");
  setGrid(change.value);
  await drained();
  assert.deepEqual(events(), [["core.grid", null], ["probe.count", null], ["core.grid", change.value]]);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.status.unwatch", params: { name: "core.grid" } } })).result, null);
  setGrid("b");
  await drained();
  assert.deepEqual(events(), [["core.grid", null], ["probe.count", null], ["core.grid", change.value]], "a value after the unwatch reached the view");
  assert.deepEqual(h.sent(from, ["exposureForward"]), []);
  setGrid(null);
  await h.close();
});

test("runtime.status.watch and runtime.status.unwatch refuse a status of another plugin and a name that is not text, and subscribe to nothing", async () => {
  const h = await mountView("status-watch-refused");
  const from = wire.calls.length;
  // watch other.count, unwatch other.count, watch with an empty name, watch grid, watch with params that are not an object
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.status.watch", params: { name: "other.count" } } })).error.message, /view call runtime\.status\.watch other\.count is neither a core status nor a status of probe/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.status.unwatch", params: { name: "other.count" } } })).error.message, /view call runtime\.status\.unwatch other\.count is neither a core status nor a status of probe/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.status.watch", params: { name: "" } } })).error.message, /requires a non-empty name/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "runtime.status.watch", params: { name: "grid" } } })).error.message, /view call runtime\.status\.watch grid is neither a core status nor a status of probe/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, command: "runtime.status.watch", params: "core.grid" } })).error.message, /requires an object/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a subscription call without its name or id is refused and subscribes to nothing", { timeout: 5000 }, async () => {
  const h = await mountView("subscription-refused");
  const from = wire.calls.length;
  // runtime.native.on {name: ""}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.on", params: { name: "" } } })).error.message, /requires a non-empty name/);
  // runtime.sidecar.on null
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.sidecar.on", params: null } })).error.message, /requires an object/);
  // runtime.sidecar.onFailure {id: 7}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.sidecar.onFailure", params: { id: 7 } } })).error.message, /requires a non-empty id/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("runtime.theme is refused as a call, because the theme reaches a view as a host message", { timeout: 5000 }, async () => {
  const h = await mountView("theme-refused");
  // runtime.theme null
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.theme", params: null } })).error.message, /view call runtime.theme is not served/);
  await h.close();
});

test("a registration call of the view declares its command on the page and replies null", async () => {
  const h = await mountView("command-register");
  const from = wire.calls.length;
  // runtime.command.register {name: "probe.run"}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.command.register", params: { name: "probe.run" } } })).result, null);
  assert.deepEqual(registry.registrants("command", "probe.run"), ["probe-surface"]);
  // The command is registered on the page; the host is told nothing, because it forwards no request of this command to the main page.
  assert.deepEqual(h.after(from), []);
  await h.close();
  assert.deepEqual(registry.registrants("command", "probe.run"), []);
});

test("a registration call without a name is refused and declares nothing", async () => {
  const h = await mountView("command-register-refused");
  const from = wire.calls.length;
  // runtime.command.register {name: ""} and runtime.command.register "probe.run"
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.command.register", params: { name: "" } } })).error.message, /requires a non-empty name/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.command.register", params: "probe.run" } })).error.message, /requires an object/);
  assert.deepEqual(registry.registrants("command", "probe.run"), []);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a registered call of the view records the status or element of its surface", async () => {
  const h = await mountView("registered");
  const from = wire.calls.length;
  // runtime.native.call registered {kind: "status", name: "probe.state"} and {kind: "element", name: "probe.view"}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.call", params: { name: "registered", payload: { kind: "status", name: "probe.state" } } } })).result, null);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.native.call", params: { name: "registered", payload: { kind: "element", name: "probe.view" } } } })).result, null);
  assert.deepEqual([registry.registrants("status", "probe.state"), registry.registrants("element", "probe.view")], [["probe-surface"], ["probe-surface"]]);
  assert.deepEqual(h.sent(from, ["exposureRegister"]), [
    ["exposureRegister", { kind: "status", name: "probe.state", surface: "probe-surface" }],
    ["exposureRegister", { kind: "element", name: "probe.view", surface: "probe-surface" }],
  ]);
  assert.deepEqual(h.after(from).filter(({ name }) => name === "registered"), [], "the registration was forwarded to the host call route");
  await h.close();
});

test("a registered call without its kind or name is refused and records nothing", async () => {
  const h = await mountView("registered-refused");
  const from = wire.calls.length;
  // runtime.native.call registered with the payload "probe.state", with an empty kind and without a name
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.call", params: { name: "registered", payload: "probe.state" } } })).error.message, /requires an object/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.native.call", params: { name: "registered", payload: { kind: "", name: "probe.state" } } } })).error.message, /requires a non-empty kind/);
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.native.call", params: { name: "registered", payload: { kind: "status" } } } })).error.message, /requires a non-empty name/);
  assert.deepEqual(registry.registrants("status", "probe.state"), []);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a changed call of the view gives the value of its watched status to the page and replies null", async () => {
  // The document watches the status probe.state of the surface of the view, as the core watches a status of a surface.
  const seen = [];
  const stop = registry.observe("probe.state", "probe-surface", (value, from) => seen.push([value, from]), { exact: true });
  const h = await mountView("changed");
  const from = wire.calls.length;
  // runtime.native.call registered {kind: "status", name: "probe.state"}, changed with the value 3 and the version 1, and changed with null and the version 2
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.call", params: { name: "registered", payload: { kind: "status", name: "probe.state" } } } })).result, null);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.native.call", params: { name: "changed", payload: { name: "probe.state", value: 3, version: 1 } } } })).result, null);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.native.call", params: { name: "changed", payload: { name: "probe.state", value: null, version: 2 } } } })).result, null);
  assert.deepEqual(seen, [[null, null], [3, "probe-surface"], [null, "probe-surface"]]);
  assert.deepEqual(h.after(from).filter(({ name }) => name === "changed"), [], "the change was forwarded to the host call route");
  stop();
  await h.close();
});

test("a changed call without its name, value or a positive integer version is refused and delivers nothing", async () => {
  const notices1107 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.call", params: { name: "changed", payload: { value: 1, version: 1 } } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.native.call", params: { name: "changed", payload: { name: "probe.state", version: 1 } } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.native.call", params: { name: "changed", payload: { name: "probe.state", value: 1, version: 0 } } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "runtime.native.call", params: { name: "changed", payload: { name: "probe.state", value: 1, version: 1.5 } } } }];
  let next1107 = 0;
  const seen = [];
  const stop = registry.observe("probe.state", "probe-surface", (value, from) => seen.push([value, from]), { exact: true });
  const h = await mountView("changed-refused");
  const refused = /view call changed requires a non-empty name, a value and a positive integer version/;
  // runtime.native.call changed without a name, without a value, with the version 0 and with the version 1.5
  for (let n = 0; n < 4; n += 1) assert.match((await h.call(notices1107[next1107++])).error.message, refused);
  assert.deepEqual(seen, [[null, null]]);
  stop();
  await h.close();
});

test("a registered call of a plugin command is refused, because a view registers its commands with runtime.command.register", async () => {
  const h = await mountView("registered-command");
  const from = wire.calls.length;
  // runtime.native.call registered {kind: "command", name: "probe.run"} and {kind: "command", name: "core.surface.hit"}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.call", params: { name: "registered", payload: { kind: "command", name: "probe.run" } } } })).error.message, /view call registered: command probe\.run is registered through runtime\.command\.register/);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.native.call", params: { name: "registered", payload: { kind: "command", name: "core.surface.hit" } } } })).result, null);
  assert.deepEqual(registry.registrants("command", "core.surface.hit"), ["probe-surface"]);
  assert.deepEqual(registry.registrants("command", "probe.run"), []);
  assert.deepEqual(h.sent(from, ["exposureRegister"]), [["exposureRegister", { kind: "command", name: "core.surface.hit", surface: "probe-surface" }]]);
  await h.close();
});

// contract: view.restart.limit-shows-error
test("a view-stopped event becomes the error state of its surface with its reason", () => {
  const state = viewStopState({ surface: "probe-surface", plugin: "probe", reason: "the view failed 4 times within 300 seconds" });
  assert.equal(state.phase, "error");
  assert.equal(state.error.message, "the view failed 4 times within 300 seconds");
});

// contract: view.restart.limit-shows-error
test("a view-stopped event without a reason is refused", () => {
  assert.throws(() => viewStopState({ surface: "probe-surface", plugin: "probe" }), /has no reason/);
});

// contract: view.restart.restores-state
// The workbench keys the tab state by surface, so a view that is created again on the same surface reads the state that was saved before
// the restart. The restarted view has a new pending map, and the tab state of the surface is the same object.
test("a restarted view reads the tab state of its surface as it was saved before the restart", async () => {
  const h = await mountView("restart-tab-state", { id: "tab-view", plugin: "fixture-unload", unload: UNLOAD });
  // tab.state.write {page: 3}, the restart of the view on the same surface, and tab.state.read of the restarted view
  assert.equal((await h.call({ event: "view-call", payload: { surface: "tab-view", plugin: "fixture-unload", generation: 1, id: 1, command: "tab.state.write", params: { page: 3 } } })).result, null);
  assert.deepEqual(h.store.entry("tab-view").state, { format: 2, value: { page: 3 } });
  await h.restart();
  assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "tab-view", plugin: "fixture-unload", generation: 1, id: 2, command: "tab.state.read", params: null } })).result, { page: 3 });
  await h.close();
});

test("the composition and region calls of a view run the page operations of its surface with their named fields", async () => {
  const notices1156 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "composition.declaration", params: null } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "composition.place", params: { regions: [{ name: "doc", left: 1, top: 2, right: 3, bottom: 4, visible: true }], overlays: [], surface: "other" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "composition.report", params: "surface composition failed: probe" } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "document.attach", params: { name: "doc", surface: "other" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, command: "document.load", params: { name: "doc", url: "https://example.test/" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 6, command: "document.zoom", params: { name: "doc", zoom: 1.5 } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 7, command: "document.go", params: { name: "doc", action: "back" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 8, command: "document.go", params: { name: "doc", action: "entry", offset: -2 } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 9, command: "document.post", params: { name: "doc", message: { a: 1 } } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 10, command: "document.subscribe", params: { name: "doc", stream: "elements" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 11, command: "document.unsubscribe", params: { name: "doc", handle: 3 } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 12, command: "document.detach", params: { name: "doc" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 13, command: "image.attach", params: { name: "picture", sidecar: "@probe/sidecar" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 14, command: "image.focus", params: { name: "picture" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 15, command: "image.caret", params: { name: "picture", x: 1, y: 2, width: 3, height: 4 } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 16, command: "image.text", params: { name: "picture", text: "probe" } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 17, command: "image.detach", params: { name: "picture" } } }];
  let next1156 = 0;
  const h = await mountView("composition-calls", { regions: REGIONS, store: true });
  // The document go answers true for each of its two calls, and the document subscription answers the handle 3 (the shared case view-calls-composition-calls).
  wire.declareReply("documentGo", { result: true });
  wire.declareReply("documentSubscribe", { result: { handle: 3 } });
  const from = wire.calls.length;
  // composition.declaration, composition.place, composition.report, the document calls attach, load, zoom, go (twice), post, subscribe,
  // unsubscribe and detach of the region doc, and the image calls attach, focus, caret, text and detach of the region picture
  const replies = [];
  for (let n = 0; n < 17; n += 1) replies.push(await h.call(notices1156[next1156++]));
  assert.deepEqual(replies.map((reply) => reply.error?.message).filter(Boolean), []);
  assert.deepEqual(replies[0].result, { kind: "view", regions: REGIONS, overlays: [] });
  assert.deepEqual(h.sent(from, REGION_HOST_NAMES), EXPECTED_REGION_CALLS);
  // composition.report writes the failure text of the view to the application log.
  await flushEvents();
  assert.deepEqual(wire.calls.slice(from).filter(({ name, payload }) => name === "log" && payload.action === "batch").flatMap(({ payload }) => payload.events)
    .filter(({ level }) => level === "error").map(({ event, fields }) => [event, fields]),
  [["workbench.record.error", { where: "surface composition failed", text: "probe" }]]);
  await h.close();
});

test("document.subscribe of a view replies the handle number of the host reply and refuses a reply without one", async () => {
  // The hosts reply {handle} (docs/spec/native-surfaces.md#document-regions); the view call replies the handle number, the form of
  // the published case view.composition.stream-subscribe-and-close that the region record of the view keys its stream by.
  const h = await mountView("document-subscribe", { regions: REGIONS, store: true });
  wire.declareReply("documentSubscribe", [{ result: { handle: 7 } }, { result: {} }]);
  // document.subscribe {name: "doc", stream: "elements"}, answered with {handle: 7}, and again, answered with {}
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "document.subscribe", params: { name: "doc", stream: "elements" } } })).result, 7);
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "document.subscribe", params: { name: "doc", stream: "elements" } } })).error.message, "document.subscribe doc elements: the host reply has no handle: {}");
  await h.close();
});

test("a region call without a region name or with params that are not its fields is refused and runs nothing", { timeout: 5000 }, async () => {
  const h = await mountView("region-refused");
  const from = wire.calls.length;
  // document.attach {name: ""}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "document.attach", params: { name: "" } } })).error.message, /document.attach requires a non-empty region name/);
  // image.focus "picture"
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "image.focus", params: "picture" } })).error.message, /image.focus requires an object/);
  // composition.place {regions: {}, overlays: []}
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "composition.place", params: { regions: {}, overlays: [] } } })).error.message, /composition.place requires the arrays regions and overlays/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("runtime.native.call of a composition or region host call is refused and runs nothing", { timeout: 5000 }, async () => {
  const notices1196 = [{ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "runtime.native.call", params: { name: "compositionDeclare", payload: {} } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 2, command: "runtime.native.call", params: { name: "compositionPlace", payload: {} } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "runtime.native.call", params: { name: "documentAttach", payload: {} } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "runtime.native.call", params: { name: "documentLoad", payload: {} } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 5, command: "runtime.native.call", params: { name: "imageAttach", payload: {} } } }, { event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 6, command: "runtime.native.call", params: { name: "documentQuery", payload: {} } } }];
  let next1196 = 0;
  const h = await mountView("native-call-region-refused");
  const from = wire.calls.length;
  // runtime.native.call with the names compositionDeclare, compositionPlace, documentAttach, documentLoad, imageAttach and documentQuery
  for (const name of ["compositionDeclare", "compositionPlace", "documentAttach", "documentLoad", "imageAttach", "documentQuery"]) {
    assert.equal((await h.call(notices1196[next1196++])).error.message, `view call runtime.native.call ${name} is not served: a view operates its regions through its composition`);
  }
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a call that carries the cids of its cause hands them to the command of its plugin", async () => {
  const end = holdSurfaces(["probe-surface", "command", "probe.run"]);
  const h = await mountView("command-owned-cids");
  const from = wire.calls.length;
  try {
    // probe.run null, with the cids ["p1700000000000.4"]
    assert.deepEqual((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "probe.run", params: null, cids: ["p1700000000000.4"] } })).result, { owned: true });
    assert.deepEqual(h.sent(from, ["exposureForward"]).map(([, forward]) => [forward.method, forward.params.name, forward.params.cids]),
      [["command.run", "probe.run", ["p1700000000000.4"]]]);
  } finally {
    end();
    await h.close();
  }
});

test("a call without cids hands no cids to the command of its plugin", async () => {
  const end = holdSurfaces(["probe-surface", "command", "probe.run"]);
  const h = await mountView("command-owned-no-cids");
  const from = wire.calls.length;
  try {
    // probe.run null, without cids
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "probe.run", params: null } })).result, null);
    assert.deepEqual(h.sent(from, ["exposureForward"]).map(([, forward]) => Object.hasOwn(forward.params, "cids")), [false]);
  } finally {
    end();
    await h.close();
  }
});

test("a call whose cids a line cannot hold is refused and runs nothing", { timeout: 5000 }, async () => {
  const h = await mountView("cids-refused");
  const from = wire.calls.length;
  // probe.run null, with the cids ['p1.7"x']
  assert.match((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "probe.run", params: null, cids: ["p1.7\"x"] } })).error.message, /cids must be an array of non-empty strings/);
  assert.deepEqual(h.after(from), []);
  await h.close();
});

test("a core command call that carries the cids of its cause hands them to runCore", async () => {
  const h = await mountView("command-core-cids");
  const before = ran.core.length;
  // core.tab.select {tab: "current"}, with the cids ["p1700000000000.5"]
  assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "core.tab.select", params: { tab: "current" }, cids: ["p1700000000000.5"] } })).result, null);
  assert.deepEqual(ran.core.slice(before), [{ name: "core.tab.select", params: { tab: "current" }, cids: ["p1700000000000.5"] }]);
  await h.close();
});

test("surface.menu runs core.surface.menu at the window point of a right click in the view", async () => {
  frames.set("probe-surface", { x: 100, y: 40, w: 400, h: 300 });
  const h = await mountView("surface-menu");
  await h.mount("probe-bare-surface", "probe-bare");
  frames.set("probe-bare-surface", { x: 100, y: 40, w: 400, h: 300 });
  const before = ran.core.length;
  try {
    // surface.menu {x: 12, y: 8.5} of the view of the plugin probe, which declares surface.menu
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 1, command: "surface.menu", params: { x: 12, y: 8.5 } } })).result, true);
    assert.deepEqual(ran.core.slice(before), [{ name: "core.surface.menu", params: { surface: "probe-surface", x: 112, y: 48.5 }, cids: undefined }]);
    // surface.menu of the view of the plugin probe-bare, which declares none
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-bare-surface", plugin: "probe-bare", generation: 1, id: 2, command: "surface.menu", params: { x: 1, y: 1 } } })).result, false, "a surface whose plugin declares no menu opens none");
    assert.equal(ran.core.length, before + 1);
    // The applied frame of probe-surface ends and is applied again, as the case records between the calls; the frames are the table
    // that the registry reads for the frame of a surface.
    const applyFrame = ({ view, value }) => { if (value === null) frames.delete(view); else frames.set(view, value); };
    applyFrame(playChange("frame", { view: "probe-surface", value: null }));
    // surface.menu of the view probe-surface after its frame ended
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 3, command: "surface.menu", params: { x: 1, y: 1 } } })).error.message, "view call surface.menu surface probe-surface has no applied frame");
    applyFrame(playChange("frame", { view: "probe-surface", value: {"x":0,"y":0,"w":400,"h":300} }));
    // surface.menu of the view probe-surface with x as text and y as infinity
    assert.equal((await h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id: 4, command: "surface.menu", params: { x: "1", y: "Infinity" } } })).error.message, "view call surface.menu requires x and y as finite numbers");
    assert.equal(ran.core.length, before + 1);
  } finally {
    frames.clear();
    await h.close();
  }
});

// The tab files of a view (docs/spec/native-surfaces.md#data-files, F2043): a view of a plugin that declares surface.unload names a tab file of
// its surface with tab true, which the page passes to the host; a tab that is not a boolean is refused before any host call.
test("a view of a plugin that declares surface.unload reaches its tab files with tab true", { timeout: 5000 }, async () => {
  const h = await mountView("data-file-tab", { id: "tab-view", plugin: "fixture-unload", unload: UNLOAD });
  const from = wire.calls.length;
  const call = (id, command, params) => h.call({ event: "view-call", payload: { surface: "tab-view", plugin: "fixture-unload", generation: 1, id, command, params } });
  assert.deepEqual((await call(5, "runtime.dataFile.append", { name: "room.jsonl", text: ROOM_LINE, tab: true })).result, { offset: 0, size: 36 });
  assert.deepEqual((await call(6, "runtime.dataFile.read", { name: "room.jsonl", from: 0, to: 36, tab: true })).result, { text: ROOM_LINE, size: 36 });
  assert.equal((await call(7, "runtime.dataFile.remove", { name: "room.jsonl", tab: true })).result, null);
  assert.equal((await call(8, "runtime.dataFile.append", { name: "room.jsonl", text: ROOM_LINE, tab: "yes" })).error.message,
    "view call runtime.dataFile.append requires tab as a boolean");
  assert.deepEqual(h.sent(from, ["dataFileAppend", "dataFileRead", "dataFileRemove"]), [
    ["dataFileAppend", { surface: "tab-view", name: "room.jsonl", text: ROOM_LINE, tab: true }],
    ["dataFileRead", { surface: "tab-view", name: "room.jsonl", from: 0, to: 36, tab: true }],
    ["dataFileRemove", { surface: "tab-view", name: "room.jsonl", tab: true }],
  ]);
  await h.close();
});

// The tab files of a spec surface are served to its service (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface, F2175): the
// call names the mounted spec tab with surface and tab true, and the host command carries that spec tab as its surface, because the host
// keeps the tab files by the surface that the command names and refuses those of a service, which keeps no tab state.
test("a service names the tab files of its spec tab, which the host command carries as its surface", { timeout: 5000 }, async () => {
  const service = "service/main/fixture-unload";
  const h = await mountView("data-file-spec-tab", { id: service, plugin: "fixture-unload", unload: UNLOAD });
  // The spec tab tab-spec1 of the plugin is mounted in the same window: the spec host draws its tree, and its spec is read from its release.
  const SPEC = { kind: "statusBar", children: [] };
  globalThis.requestAnimationFrame = () => 1;
  globalThis.fetch = async () => ({ ok: true, json: async () => SPEC });
  reports.recordOrigin("tab-spec1", null, "test fixture");
  const spec = { module: null, surfaceId: "tab-spec1", pluginId: "fixture-unload", declarations, sidecars: [], unload: UNLOAD, params: null,
    composition: { kind: "spec", ui: "room" }, spec: (ui) => ({ address: `soksak://fixture-unload/ui/${ui}.json`, maxBytes: 1 << 20 }) };
  await h.modules.mountSurface(document.querySelector("#slot"), spec);
  try {
    const from = wire.calls.length;
    const reply = await h.call({ event: "view-call", payload: { surface: service, plugin: "fixture-unload", generation: 1, id: 5,
      command: "runtime.dataFile.append", params: { name: "room.jsonl", text: ROOM_LINE, tab: true, surface: "tab-spec1" } } });
    assert.deepEqual(reply.result, { offset: 0, size: 36 }, `the append was refused: ${reply.error?.message}`);
    assert.deepEqual(h.sent(from, ["dataFileAppend"]), [["dataFileAppend", { surface: "tab-spec1", name: "room.jsonl", text: ROOM_LINE, tab: true }]]);
  } finally {
    await h.modules.disposeSurface("tab-spec1");
    await h.close();
  }
});

// The shared cases of the tab error and the tab notices that a service gives a mounted spec surface of its plugin
// (docs/spec/cases/service-tab-reports.json, docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface): tab.error and tab.notify
// of the service do for the spec tab what the calls of a view do for its own tab, which core.grid and the notice center report.
// contract: service.serves-its-spec-surfaces
test("the service tab report cases", { timeout: 5000 }, async () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/service-tab-reports.json", import.meta.url), "utf8"));
  assert.deepEqual(Object.keys(cases).sort(), ["cases", "description"]);
  const service = "service/main/fixture-unload";
  const h = await mountView("service-tab-reports", { id: service, plugin: "fixture-unload", unload: UNLOAD });
  const SPEC = { kind: "statusBar", children: [] };
  globalThis.requestAnimationFrame = () => 1;
  globalThis.fetch = async () => ({ ok: true, json: async () => SPEC });
  reports.recordOrigin("tab-spec2", null, "test fixture");
  const spec = { module: null, surfaceId: "tab-spec2", pluginId: "fixture-unload", declarations, sidecars: [], unload: UNLOAD, params: null,
    composition: { kind: "spec", ui: "room" }, spec: (ui) => ({ address: `soksak://fixture-unload/ui/${ui}.json`, maxBytes: 1 << 20 }) };
  await h.modules.mountSurface(document.querySelector("#slot"), spec);
  let id = 100;
  try {
    for (const { name, steps, tabError, notice, ...rest } of cases.cases) {
      assert.deepEqual(Object.keys(rest), [], `${name}: unknown members`);
      let last = null;
      for (const step of steps) {
        const params = JSON.parse(JSON.stringify(step.params).replaceAll('"$spec"', '"tab-spec2"'));
        const reply = await h.call({ event: "view-call", payload: { surface: service, plugin: "fixture-unload", generation: 1, id: id++,
          command: step.call, params } });
        if (step.error !== undefined) assert.equal(reply.error?.message, step.error.replaceAll("<plugin>", "fixture-unload"), `${name}: ${step.call}`);
        else if (step.refused === true) assert.ok(reply.error, `${name}: ${step.call} replied ${JSON.stringify(reply)}, want a refusal`);
        else if (step.result === "$id") {
          assert.equal(reply.error, undefined, `${name}: ${step.call} refused: ${reply.error?.message}`);
          assert.ok(typeof reply.result === "string" && reply.result !== "", `${name}: ${step.call} replied ${reply.result}`);
          last = reply.result;
        } else assert.deepEqual([reply.error?.message, reply.result], [undefined, step.result], `${name}: ${step.call}`);
      }
      assert.equal(reports.tabError("tab-spec2"), tabError, `${name}: the error of the spec tab`);
      if (notice === null) continue;
      const entry = reports.notificationStore().notice(last);
      assert.deepEqual(entry && { kind: entry.kind, title: entry.base, tab: entry.source?.tab },
        { kind: notice.kind, title: notice.title, tab: "tab-spec2" }, `${name}: the notice of the spec tab`);
    }
  } finally {
    await h.modules.disposeSurface("tab-spec2");
    await h.close();
  }
});

test("a view of a plugin that declares no surface.unload keeps no tab files", { timeout: 5000 }, async () => {
  const h = await mountView("data-file-tab-refused");
  const from = wire.calls.length;
  const call = (id, params) => h.call({ event: "view-call", payload: { surface: "probe-surface", plugin: "probe", generation: 1, id, command: "runtime.dataFile.append", params } });
  assert.equal((await call(5, { name: "room.jsonl", text: ROOM_LINE, tab: true })).error.message,
    "view call runtime.dataFile.append: plugin probe declares no surface.unload, so its view keeps no tab files");
  assert.deepEqual((await call(6, { name: "room.jsonl", text: ROOM_LINE })).result, { offset: 0, size: 36 });
  assert.deepEqual(h.sent(from, ["dataFileAppend"]), [["dataFileAppend", { surface: "probe-surface", name: "room.jsonl", text: ROOM_LINE }]]);
  await h.close();
});
