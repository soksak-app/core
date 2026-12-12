// The restart of the main page against the page-wire case owned-sessions-restart: the owned sessions that the sidecar holds are adopted
// when their owner surface is in the restored layout or is the service of a loaded plugin in this window, a session of the service of
// another window is left to the retain of the host, and the others are ended with reason owner-absent
// (docs/spec/persistent-services.md#owned-sessions).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const SESSION = "fixture-session";
const SIDECAR = "@scope/fixture-sidecar";
const OWNER = "tab-aaaaa1";
// A restored tab whose params name a session that the service no longer holds.
const STALE = "tab-aaaaa2";
// A restored tab of a plugin that declares no sessions and no sidecar, which owns a session that the plugin SESSION opened.
const ROOM = "tab-aaaaa3";
const ROOM_PLUGIN = "fixture-room";
// The page-wire case answers every call of the page in order; it is selected before the modules that read the host are imported.
const wire = selectPageWire("owned-sessions-restart");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
// The sessions that the sidecar keeps after the restart: the owner of ses-gone is absent, ses-orphan belongs to a removed plugin, the
// service of the plugin in this window owns ses-service and the service of another window owns ses-elsewhere.
// The service lists the input of a session whose open declared it, as it lists its params; ses-room lists none and keeps the default input.
const session = (name, surface, creation, plugin, params = null, program = null, input = undefined) => ({ session: name, surface, root: "/work/project", creation,
  size: { width: 640, height: 384, scale: 2 }, plugin, program, params, ...(input === undefined ? {} : { input }) });
wire.declareReply("sidecarSessions", { result: { sessions: [
  session("ses-keep", "tab-aaaaa1", "c-keep", "fixture-session", { program: "claude", role: "manager-lead" }, "idle", { steer: "\r", sendNow: "\x18\x13" }),
  session("ses-room", "tab-aaaaa3", "c-room", "fixture-session"),
  // The overlay that the owner tab stores owns ses-overlay, and ses-overlay-gone belongs to an overlay that the tab does not store (F1798-455).
  session("ses-overlay", "overlay/tab-aaaaa1/fixture-session.gui", "c-overlay", "fixture-session"),
  session("ses-overlay-gone", "overlay/tab-aaaaa1/fixture-session.other", "c-overlay-gone", "fixture-session"),
  session("ses-gone", "tab-zzzzzz", "c-gone", "fixture-session"),
  session("ses-orphan", "tab-aaaaa1", "c-orphan", "fixture-removed"),
  session("ses-service", "service/main/fixture-session", "c-service", "fixture-session"),
  session("ses-elsewhere", "service/project-window-2/fixture-session", "c-elsewhere", "fixture-session"),
] } });
wire.declareReply("sidecarSend", [{ result: { session: "ses-overlay-gone", ended: true } }, { result: { session: "ses-gone", ended: true } },
  { result: { session: "ses-orphan", ended: true } }]);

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
  service: { page: "ui/service.html" },
};
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: SESSION, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [{ id: SESSION, package: "@fixture/session", version: "0.0.1", folder: "/installed/plugin", manifest },
  { id: ROOM_PLUGIN, package: "@fixture/room", version: "0.0.1", folder: "/installed/plugin", manifest: { id: ROOM_PLUGIN, name: ROOM_PLUGIN, description: "검사용 방.", maker: "soksak fixtures", mark: "r",
    icon: "<path/>", surface: manifest.surface } }] }), [], "the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const plane = await import("../plane.js");
// The stored layout is read before the page start: the restart reconciliation reads the restored tabs when the start is done. Its cards
// stand in the box of a group card, as the cards of a room do, so the restored tabs are the tabs of the cards inside the boxes too (F2003).
begin({ common: { "diagnostics.log": { lifecycle: "info" } }, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "card-2", lastCard: 4, state: {
    root: { cut: "x", kids: [
      { share: 0.75, node: { box: "card-2", data: { name: "Room", leader: "main" }, inner: { cut: "x", kids: [
        { share: 0.5, node: { card: "main", data: { tabs: [
          { id: OWNER, plugin: SESSION, title: SESSION, params: { session: "ses-keep" }, origin: { directory: null }, role: null, overlays: ["fixture-session.gui"] },
          { id: STALE, plugin: SESSION, title: SESSION, params: { session: "ses-missing" }, origin: { directory: null }, role: null },
        ], activeId: OWNER } } },
        { share: 0.5, node: { card: "card-3", data: { tabs: [
          { id: ROOM, plugin: ROOM_PLUGIN, title: ROOM_PLUGIN, params: {}, origin: { directory: null }, role: null },
        ], activeId: ROOM } } },
      ] } } },
      { share: 0.25, node: { card: "card-4", data: { tabs: [], activeId: null } } },
    ] } } } },
], activeSpaceId: "spc-aaaaaa", named: 2 }] });
const { installCoreExposure } = await import("../core-exposure.js");
const { ownedSessionsState, sendNowOwnedSession, startOwnedSessions } = await import("../owned-sessions.js");
const { flushEvents } = await import("../page-log.js");
// The stored policy of the settings, which the page applies at its start, stores the lifecycle events at info (the case records them).
const { logGate, logPolicyOf } = await import("../log-gate.js");
logGate.set(logPolicyOf({ lifecycle: "info" }));
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow("main");

// contract: service.keeps-its-sessions, tab-overlay.keeps-its-sessions
test("the restart adopts the session whose owner is in the restored layout, also in the box of a group card, or is the service of this window, ends the session whose owner is absent, leaves the session of the service of another window and states the session that did not return", async () => {
  await startOwnedSessions();
  // The restored tab that names the adopted session shows it, and the tab whose session did not return shows the error
  // restored tab <tab>: the session <id> of tab "<title>" ended before the restart (docs/spec/plugins.md#owned-sessions).
  // The session that the room owns belongs to the plugin that opened it, which its entry names (docs/spec/persistent-services.md#owned-sessions).
  // The adopted session keeps the program state that its entry lists, because a program reports its state only when it changes.
  // The adopted session keeps the input that its entry lists, and an entry without input has the default input {steer: "\r"}.
  assert.deepEqual(ownedSessionsState(), [{ session: "ses-keep", plugin: SESSION, owner: OWNER, shownBy: OWNER, program: { state: "idle" }, params: { program: "claude", role: "manager-lead" },
    input: { steer: "\r", sendNow: "\x18\x13" } },
    { session: "ses-room", plugin: SESSION, owner: ROOM, shownBy: null, program: null, params: null, input: { steer: "\r" } },
    { session: "ses-overlay", plugin: SESSION, owner: "overlay/tab-aaaaa1/fixture-session.gui", shownBy: null, program: null, params: null, input: { steer: "\r" } },
    { session: "ses-service", plugin: SESSION, owner: "service/main/fixture-session", shownBy: null, program: null, params: null, input: { steer: "\r" } }]);
  // A session without sendNow is refused before any sidecar request.
  await assert.rejects(sendNowOwnedSession({ session: "ses-room", text: "stop" }, ROOM), { message: "session ses-room declares no sendNow input" });
  // The error of the restored tab shows as a toast of the error display, and the close of that tab withdraws it, because the state
  // that it describes ended with the tab (docs/spec/exposure.md#error-presentation).
  const { errorToasts } = await import("../shown-errors.js");
  const { recordClosedTabs } = await import("../closed-tabs.js");
  assert.equal(errorToasts(document).text(`restored tab ${STALE}`), `the session ses-missing of tab "${SESSION}" ended before the restart`);
  recordClosedTabs([STALE]);
  assert.equal(errorToasts(document).text(`restored tab ${STALE}`), null);
  assert.equal(errorToasts(document).newest(), null);
  // The batch of the owner-absent end is sent after its microtasks, so the test waits for it before the case is judged.
  await flushEvents();
  await wire.finish();
});
