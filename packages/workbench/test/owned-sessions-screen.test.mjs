// The screen watches of the owners of owned sessions against the page-wire case owned-sessions-screen: a watch of an unknown session and
// of a session of another owner is refused before any sidecar request, the first watch of a session registers the screen notifications at
// the sidecar and the last stop releases them, each session.screen of the owner notifies the watches, an invalid, unknown or foreign event
// is reported and notifies nothing, the connection notice registers again, and the end of the session ends its watches without a request
// (docs/spec/persistent-services.md#owned-session-messages, docs/spec/plugins.md#owned-sessions).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

const SESSION = "fixture-session";
const SIDECAR = "@scope/fixture-sidecar";
const OWNER = "tab-aaaaa1";
const OTHER = "tab-bbbbb1";
// The page-wire case answers every call of the page in order; it is selected before the modules that read the host are imported.
const wire = selectPageWire("owned-sessions-screen");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
wire.declareReply("sidecarSessions", { result: { sessions: [
  { session: "ses-keep", surface: "tab-aaaaa1", root: "/work/project", creation: "c-keep", size: { width: 640, height: 384, scale: 2 }, plugin: "fixture-session", program: null, params: null },
  { session: "ses-other", surface: "tab-bbbbb1", root: "/work/project", creation: "c-other", size: { width: 640, height: 384, scale: 2 }, plugin: "fixture-session", program: null, params: null },
] } });
// The recording answers each watch request with its value, except the watch of ses-other, which the sidecar refuses.
wire.declareReply("sidecarSend", ({ payload: { body } }) => (body.session === "ses-other"
  ? { result: { error: "watch requires boolean enabled" } }
  : { result: { session: body.session, watching: body.enabled } }));
/** The bodies of the sidecar requests that the page sent, in order. */
const sent = () => wire.calls.filter(({ name }) => name === "sidecarSend").map(({ payload }) => payload.body);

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
const { begin } = await import("../projects.js");
const plane = await import("../plane.js");
// The stored layout is read before the page start: the restart reconciliation reads the restored tabs when the start is done.
begin({ common: { "diagnostics.log": { lifecycle: "info" } }, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
    root: { card: "main", data: { tabs: [
      { id: OWNER, plugin: SESSION, title: SESSION, origin: { directory: null }, role: null },
      { id: OTHER, plugin: SESSION, title: SESSION, origin: { directory: null }, role: null },
    ], activeId: OWNER } } } } },
], activeSpaceId: "spc-aaaaaa", named: 2 }] });
const { installCoreExposure } = await import("../core-exposure.js");
const { ownedSessionsState, startOwnedSessions } = await import("../owned-sessions.js");
const { flushEvents } = await import("../page-log.js");
// The stored policy of the settings, which the page applies at its start, stores the lifecycle events at info (the case records them).
const { logGate, logPolicyOf } = await import("../log-gate.js");
logGate.set(logPolicyOf({ lifecycle: "info" }));
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow("main");

const { watchOwnedScreen } = await import("../owned-sessions.js");

/** A watch of the owner: the count of its notifications and whether its session ended. */
function watcher() {
  const seen = { notified: 0, ended: 0 };
  return { seen, notify: () => { seen.notified += 1; }, ended: () => { seen.ended += 1; } };
}

test("a screen watch registers once at the sidecar, notifies each watch, registers again after a reconnection and ends with the session", async () => {
  await startOwnedSessions();
  assert.equal(ownedSessionsState().length, 2);
  // Refusals before any sidecar request.
  await assert.rejects(watchOwnedScreen("ses-9", OWNER, () => {}, () => {}), { message: "session ses-9 is not open" });
  await assert.rejects(watchOwnedScreen("ses-other", OWNER, () => {}, () => {}), { message: "session ses-other is owned by tab-bbbbb1" });
  assert.deepEqual(sent(), []);
  // The first watch registers; the second watch of the same session sends nothing.
  const a = watcher();
  const b = watcher();
  const offA = await watchOwnedScreen("ses-keep", OWNER, a.notify, a.ended);
  const offB = await watchOwnedScreen("ses-keep", OWNER, b.notify, b.ended);
  const watch = (enabled) => ({ operation: "watch", session: "ses-keep", enabled });
  assert.deepEqual(sent(), [watch(true)]);
  // An invalid body, an unknown session and an event of another owner notify nothing; the event of the owner notifies each watch.
  const screen = (surface, session) => wire.deliverNotice({ event: "sidecar-message", payload: { sidecar: SIDECAR, surface, body: { event: "session.screen", session } } });
  screen(OWNER, "");
  screen(OWNER, "ses-9");
  screen(OTHER, "ses-keep");
  assert.deepEqual([a.seen.notified, b.seen.notified], [0, 0]);
  screen(OWNER, "ses-keep");
  assert.deepEqual([a.seen.notified, b.seen.notified], [1, 1]);
  // The new connection holds no registration, so the watched session registers again; the last stop releases the registration, and a
  // new watch registers once more. The requests of a session go one after another, so a stop resolves after the request before it.
  wire.deliverNotice({ event: "sidecar-message", payload: { sidecar: SIDECAR, surface: OWNER, body: { event: "connection", connected: true } } });
  await offA();
  assert.deepEqual(sent(), [watch(true), watch(true)]);
  await offB();
  const c = watcher();
  await watchOwnedScreen("ses-keep", OWNER, c.notify, c.ended);
  assert.deepEqual(sent(), [watch(true), watch(true), watch(false), watch(true)]);
  screen(OWNER, "ses-keep");
  assert.deepEqual([a.seen.notified, b.seen.notified, c.seen.notified], [1, 1, 1]);
  // An error reply of the sidecar rejects the watch, which is then not held.
  await assert.rejects(watchOwnedScreen("ses-other", OTHER, () => {}, () => {}), { message: "runtime.session.watch: watch requires boolean enabled" });
  assert.equal(sent().length, 5);
  // The end of the session ends its watch without a watch request, and a later event of it is reported and notifies nothing.
  wire.deliverNotice({ event: "sidecar-message", payload: { sidecar: SIDECAR, surface: OWNER, body: { event: "session.ended", session: "ses-keep", reason: "ended" } } });
  assert.deepEqual(c.seen, { notified: 1, ended: 1 });
  screen(OWNER, "ses-keep");
  assert.deepEqual(c.seen, { notified: 1, ended: 1 });
  assert.equal(sent().length, 5);
  await flushEvents();
  await wire.finish();
});
