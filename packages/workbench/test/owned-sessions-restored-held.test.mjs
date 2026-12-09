// The restart of the main page against the page-wire case owned-sessions-restored-held: a deferred session that the sidecar holds unstarted is
// adopted as held, and its start is sent once; the second start is refused (docs/spec/persistent-services.md#owned-sessions).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const SESSION = "fixture-session";
const SIDECAR = "@scope/fixture-sidecar";
const OWNER = "tab-aaaaa1";
// The page-wire case answers every call of the page in order; it is selected before the modules that read the host are imported.
const wire = selectPageWire("owned-sessions-restored-held");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
// The restart listing of the sidecar: the held session is deferred and not started, so the page starts it.
wire.declareReply("sidecarSessions", { result: { sessions: [{ session: "ses-held", surface: "tab-aaaaa1", root: "/work/project", creation: "c-held",
  size: { width: 640, height: 384, scale: 2 }, plugin: "fixture-session", program: null, params: { name: "agent" }, deferred: true, started: false }] } });
wire.declareReply("sidecarSend", { result: { session: "ses-held" } });
// The stored workspace that the page starts from: one project whose space holds the restored tab of its owner.
wire.declareReply("workspace:snapshot", { result: { common: {}, pluginData: {}, open: [], projects: [{ id: "prj-aaaaaa", title: "project", root: "/work/project",
  identity: "id", color: "#fff", named: 2, activeSpaceId: "spc-aaaaaa", settings: {}, spaces: [{ id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main",
  named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: { root: { card: "main", data: { tabs: [{ id: "tab-aaaaa1", plugin: "fixture-session",
  title: "fixture-session", params: {}, origin: { directory: null }, role: null }], activeId: "tab-aaaaa1" } } } } }] }] } });

const markup = pageMarkup();
const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document, location: dom.window.location,
  getComputedStyle: dom.window.getComputedStyle.bind(dom.window), CSS: dom.window.CSS, PointerEvent: dom.window.PointerEvent,
  MouseEvent: dom.window.MouseEvent, ErrorEvent: dom.window.ErrorEvent,
  addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
  devicePixelRatio: dom.window.devicePixelRatio })) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
Object.defineProperty(document.getElementById("plane"), "clientWidth", { value: 1600 });
Object.defineProperty(document.getElementById("plane"), "clientHeight", { value: 1200 });
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

const manifest = {
  id: SESSION, name: SESSION, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
  dependencies: { [SIDECAR]: "1.0.0" },
  sessions: true,
};
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: SESSION, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [{ id: SESSION, package: "@fixture/session", version: "0.0.1", folder: "/installed/plugin", manifest }] }), [], "the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const plane = await import("../plane.js");
// The stored layout is read before the page start: the restart reconciliation reads the restored tabs when the start is done.
const { installCoreExposure } = await import("../core-exposure.js");
const { ownedSessionsState, startOwnedSession, startOwnedSessions } = await import("../owned-sessions.js");
const { flushEvents } = await import("../page-log.js");
// The stored policy of the settings, which the page applies at its start, stores the lifecycle events at info (the case records them).
const { logGate, logPolicyOf } = await import("../log-gate.js");
logGate.set(logPolicyOf({ lifecycle: "info" }));
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
const projects = await import("../projects.js");
const { startPageStores } = await import("../page-start.js");
const { HostWorkspaceStore } = await import("../host-store.js");
const { host } = await import("@soksak/runtime");
plane.nameWindow("main");
await startPageStores(new HostWorkspaceStore(host), projects);

test("a restored held session stays held until its start, which the owner sends once", async () => {
  await startOwnedSessions();
  assert.deepEqual(ownedSessionsState(), [{ session: "ses-held", plugin: SESSION, owner: OWNER, shownBy: null, program: null, params: { name: "agent" }, input: { steer: "\r" } }]);
  await startOwnedSession({ session: "ses-held" }, OWNER);
  await assert.rejects(startOwnedSession({ session: "ses-held" }, OWNER), /session already started/);
  await flushEvents();
  await wire.finish();
});
