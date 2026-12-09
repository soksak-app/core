import assert from "node:assert/strict";
import test from "node:test";
import { host, selectPageWire } from "@soksak/runtime";

// The host calls of the tab sessions (documentInteractionState, workspace tabSession, tabSessionPut, tabSessions) and the log batches
// of the page are answered by the page-wire case of each test (docs/spec/cases/page-wire/README.md). A case is selected before the
// modules are imported, because the page reads the host when it imports them. The import sends no call, so its case is finished here
// and each test then selects and finishes its own case.
const importing = selectPageWire("tab-session-import");
const { createDocumentRegions } = await import("../document-regions.js");
const { HostWorkspaceStore } = await import("../host-store.js");
const { createTabSessions, decodedBytes, SESSION_LIMIT, tabSessionCore } = await import("../tab-session.js");
const { flushEvents } = await import("../page-log.js");
await importing.finish();

// The kind of each surface that the window of a test holds, as mountedSurfaceKind of surface-modules.js answers it: null for a surface
// that the window does not hold.
const kindOf = (kinds) => (surface) => kinds[surface] ?? null;

// One start of the page: the document regions and the tab sessions over the host store; kinds is the kind of each held surface.
function start(failures = [], stored = [], kinds = {}) {
  const regions = createDocumentRegions();
  const store = new HostWorkspaceStore(host);
  const sessions = createTabSessions({ store, failed: (source, error) => failures.push(error.message), stored: (source) => stored.push(source),
    interaction: (tab) => regions.interaction(tab), tabs: () => regions.tabs(), surfaceKind: kindOf(kinds) });
  regions.useSessions((tab) => sessions.read(tab));
  return { regions, sessions, store };
}

// The lines that the page wrote to the application log, from the records of the log batches that it sent.
const reportedLines = (wire) => wire.calls
  .filter(({ name, payload }) => name === "log" && payload.action === "batch")
  .flatMap(({ payload }) => payload.events)
  .filter(({ event }) => event === "workbench.record.error")
  .map(({ fields }) => `${fields.where}: ${fields.text}`);

// The workspace calls of the tab sessions, as the store kinds that the page sent.
const workspaceCalls = (wire, kind) => wire.calls
  .filter(({ name, payload }) => name === "workspace" && payload.kind === kind)
  .map(({ payload }) => payload);

const at = (index, ...urls) => ({ index, entries: urls.map((url) => ({ url, title: url })) });

test("a session stored before a restart is passed to the first attach after it and to the attach after a restore", async () => {
  const wire = selectPageWire("tab-session-restart");
  // The sessions of the regions at the three reads of the test, the writes of the tab, and the stored session that the restart reads.
  const stored = (session) => ({ result: { format: 1, regions: { page: { session } } } });
  wire.declareReply("documentInteractionState", [{ result: "AAAA" }, { result: "" }, { result: "BBBB" }]);
  wire.declareReply("workspace:tabSessionPut", [{ result: "$bytes" }, { result: "$bytes" }]);
  wire.declareReply("workspace:tabSession", [stored("AAAA"), { result: null }, stored("BBBB")]);
  const first = start();
  first.regions.attached("tab-a", "page");
  first.regions.attached("tab-a", "side");
  await first.sessions.capture("tab-a", "unload");
  assert.deepEqual(workspaceCalls(wire, "tabSessionPut").at(-1), { kind: "tabSessionPut", tab: "tab-a", regions: { page: { session: "AAAA" } } });
  // The restart: a new page over the same host state.
  const second = start();
  assert.deepEqual(await second.regions.attachRequest("tab-a", "page"), { document: "page", interactionState: "AAAA" });
  assert.deepEqual(await second.regions.attachRequest("tab-a", "page"), { document: "page" }, "a session is restored once");
  assert.deepEqual(await second.regions.attachRequest("tab-a", "side"), { document: "side" });
  assert.deepEqual(await second.regions.attachRequest("tab-b", "page"), { document: "page" }, "a tab without a file");
  assert.deepEqual(await second.regions.attach("tab-a", "fixture", "page", async () => null), { history: false });
  // An unload stores the session; the restore reads it for the attach of the restored surface.
  await second.sessions.capture("tab-a", "unload");
  second.regions.released("tab-a");
  second.regions.restore("tab-a");
  assert.deepEqual(await second.regions.attach("tab-a", "fixture", "page", async () => null), { history: true });
  assert.equal(await second.regions.restoredHistory("tab-a"), true);
  assert.equal(workspaceCalls(wire, "tabStatePut").length, 0, "a session write leaves tab-state.json unchanged");
  await wire.finish();
});

test("a restore states whether its stored session holds a session history before a region of the tab attaches", async () => {
  const wire = selectPageWire("tab-session-restored-history");
  // The first read of the tab session finds the stored session of the page region, and the second read finds none.
  wire.declareReply("workspace:tabSession", [{ result: { format: 1, regions: { page: { session: "AAAA" } } } }, { result: null }]);
  const { regions } = start();
  // A view attaches its regions after its mount ends, so the end of the restore reads the stored session, not the attaches.
  regions.restore("tab-a");
  assert.equal(await regions.restoredHistory("tab-a"), true, "the restore of a stored session history");
  regions.restore("tab-b");
  assert.equal(await regions.restoredHistory("tab-b"), false, "the restore of a tab without a stored session");
  await assert.rejects(regions.restoredHistory("tab-c"), { message: "tab tab-c has no read of its stored session" });
  await wire.finish();
});

test("a session that the store refuses to read is logged and the region attaches without it", async () => {
  const wire = selectPageWire("tab-session-read-refused");
  // The host refuses the read of the stored session because its format is not the current one.
  wire.declareReply("workspace:tabSession", { error: "tab-sessions/tab-a.json: tab session format 2 is not 1" });
  const { regions } = start();
  assert.deepEqual(await regions.attachRequest("tab-a", "page"), { document: "page" });
  // The record leaves in the batch of the page log, which the flush waits for.
  await flushEvents();
  assert.deepEqual(reportedLines(wire), ["memory saver: tab tab-a: session read failed: tab-sessions/tab-a.json: tab session format 2 is not 1"]);
  await wire.finish();
});

test("navigation commits of a tab are coalesced to one write per second; a title change is no commit", async () => {
  // The deadline and the due reads are the decisions of the core: a navigation of a tab is read one second after its first.
  const core = tabSessionCore({ surfaceKind: kindOf({}) });
  core.navigated("tab-a", "page", at(0, "https://a.test/"), 0);
  core.navigated("tab-a", "page", at(1, "https://a.test/", "https://a.test/2"), 0);
  core.navigated("tab-b", "page", at(0, "https://b.test/"), 0);
  assert.equal(core.deadline(), 1000, "one read per tab, one second after its first navigation");
  assert.deepEqual(core.due(999), []);
  assert.deepEqual(core.due(1000), [{ type: "read", tab: "tab-a", cause: "navigation" }, { type: "read", tab: "tab-b", cause: "navigation" }]);
  core.read("tab-a", "navigation");
  core.read("tab-b", "navigation");
  assert.equal(core.deadline(), null);
  core.navigated("tab-a", "page", { index: 1, entries: [{ url: "https://a.test/", title: "A" }, { url: "https://a.test/2", title: "renamed" }] }, 1000);
  assert.equal(core.deadline(), null, "a title change alone starts no read");

  // The shell: navigations queue no write, and the window save of a quit writes every tab with attached regions.
  const wire = selectPageWire("tab-session-coalesce");
  // The sessions of the two tabs at each of the two captures, and the write that each capture sends.
  wire.declareReply("documentInteractionState", [{ result: "S-tab-a" }, { result: "S-tab-b" }, { result: "S-tab-a" }, { result: "S-tab-b" }]);
  wire.declareReply("workspace:tabSessionPut", [{ result: "$bytes" }, { result: "$bytes" }, { result: "$bytes" }, { result: "$bytes" }]);
  const { regions, sessions } = start();
  regions.attached("tab-a", "page");
  regions.attached("tab-b", "page");
  sessions.navigated("tab-a", "page", at(0, "https://a.test/"));
  sessions.navigated("tab-a", "page", at(1, "https://a.test/", "https://a.test/2"));
  sessions.navigated("tab-b", "page", at(0, "https://b.test/"));
  await sessions.idle();
  assert.deepEqual(workspaceCalls(wire, "tabSessionPut"), [], "no write before the flush or the deadline");
  await sessions.flush();
  assert.deepEqual(workspaceCalls(wire, "tabSessionPut").map((put) => put.tab), ["tab-a", "tab-b"]);
  const writes = wire.calls.length;
  sessions.navigated("tab-a", "page", { index: 1, entries: [{ url: "https://a.test/", title: "A" }, { url: "https://a.test/2", title: "renamed" }] });
  await sessions.idle();
  assert.deepEqual(wire.calls.slice(writes).filter(({ name }) => name === "workspace"), [], "a title change writes nothing");
  await sessions.flush();
  assert.deepEqual(workspaceCalls(wire, "tabSessionPut").map((put) => put.tab), ["tab-a", "tab-b", "tab-a", "tab-b"]);
  await wire.finish();
});

// The read of the sessions names what asked for it: a navigation commit, the save of a window, or the unload of a tab.
test("each read of the sessions of a tab records its cause", async () => {
  const wire = selectPageWire("tab-session-cause");
  const core = tabSessionCore({ surfaceKind: kindOf({}) });
  core.navigated("tab-a", "page", { index: 0, entries: [{ url: "https://a.test/", title: "" }] }, 0);
  assert.deepEqual(core.due(1000), [{ type: "read", tab: "tab-a", cause: "navigation" }]);
  const reads = [...core.read("tab-a", "navigation"), ...core.read("tab-a", "flush"), ...core.read("tab-a", "unload")];
  assert.deepEqual(reads.filter((action) => action.type === "interaction").length, 3);
  assert.deepEqual(reads.filter((action) => action.type === "event").map((action) => [action.level, action.event, action.fields]), [
    ["debug", "workbench.tab.session.read", { tab: "tab-a", cause: "navigation" }],
    ["debug", "workbench.tab.session.read", { tab: "tab-a", cause: "flush" }],
    ["debug", "workbench.tab.session.read", { tab: "tab-a", cause: "unload" }],
  ]);
  assert.deepEqual(core.written("tab-a", 50, { page: { session: "AAAA" } }), [
    { type: "event", level: "debug", event: "workbench.tab.session.stored", fields: { tab: "tab-a", bytes: 50 } },
  ]);
  assert.throws(() => core.read("tab-a"), /cause/);
  const { sessions } = start();
  await assert.rejects(sessions.capture("tab-a"), /cause/);
  assert.deepEqual(wire.calls, [], "a read that names no cause sent a host call");
  await wire.finish();
});

test("a region session over 1 MiB decoded is dropped with a warn event and the others are stored", async () => {
  const wire = selectPageWire("tab-session-large-region");
  // The page region of tab-a is over the limit, and the side region is the small session of the test.
  const LARGE = { result: "A".repeat(Math.ceil(SESSION_LIMIT / 3) * 4) };
  wire.declareReply("documentInteractionState", [LARGE, { result: "AAAA" }, LARGE, LARGE]);
  wire.declareReply("workspace:tabSessionPut", [{ result: "$bytes" }, { result: null }]);
  const { regions, sessions } = start();
  const large = "A".repeat(Math.ceil(SESSION_LIMIT / 3) * 4);
  assert.equal(decodedBytes(large), SESSION_LIMIT + 2);
  assert.equal(decodedBytes("QQ=="), 1);
  // The decision of the core: the large region is dropped with its warn event, and the others are written.
  assert.deepEqual(tabSessionCore({ surfaceKind: kindOf({}) }).regions("tab-a", { page: large, side: "AAAA" }), [
    { type: "event", level: "warn", event: "workbench.tab.session.dropped", fields: { tab: "tab-a", region: "page", bytes: SESSION_LIMIT + 2 } },
    { type: "write", tab: "tab-a", regions: { side: { session: "AAAA" } } },
  ]);
  regions.attached("tab-a", "page");
  regions.attached("tab-a", "side");
  await sessions.capture("tab-a", "unload");
  assert.deepEqual(workspaceCalls(wire, "tabSessionPut").at(-1), { kind: "tabSessionPut", tab: "tab-a", regions: { side: { session: "AAAA" } } });
  // A tab whose every region is over the limit keeps no file.
  await sessions.capture("tab-a", "unload");
  assert.deepEqual(workspaceCalls(wire, "tabSessionPut").at(-1), { kind: "tabSessionPut", tab: "tab-a", regions: null });
  await wire.finish();
});

test("closing a tab removes its file after the layout write, and the reconcile removes the files of tabs in no layout", async () => {
  const wire = selectPageWire("tab-session-remove");
  // The sessions of the three tabs with their writes, then the tab sessions that the store lists after the removal of tab-a.
  wire.declareReply("documentInteractionState", [{ result: "AAAA" }, { result: "AAAA" }, { result: "AAAA" }]);
  wire.declareReply("workspace:tabSessionPut", [{ result: "$bytes" }, { result: "$bytes" }, { result: "$bytes" }, { result: null }, { result: null }]);
  wire.declareReply("workspace:tabSessions", { result: ["tab-b", "tab-c"] });
  const { regions, sessions } = start();
  for (const tab of ["tab-a", "tab-b", "tab-c"]) {
    regions.attached(tab, "page");
    await sessions.capture(tab, "unload");
  }
  await assert.rejects(sessions.removeAfter(Promise.reject(new Error("layout refused")), ["tab-a"]), /layout refused/);
  assert.equal(workspaceCalls(wire, "tabSessionPut").at(-1).regions !== null, true, "a refused layout write removes no file");
  await sessions.removeAfter(Promise.resolve(), ["tab-a"]);
  assert.deepEqual(workspaceCalls(wire, "tabSessionPut").at(-1), { kind: "tabSessionPut", tab: "tab-a", regions: null });
  // A later state of the closing region writes nothing.
  sessions.navigated("tab-a", "page", { index: 0, entries: [{ url: "https://a.test/", title: "" }] });
  const calls = wire.calls.length;
  await sessions.capture("tab-a", "unload");
  assert.equal(wire.calls.length, calls, "a later state of a closing region called the host");
  // The reconcile decision: each listed tab that no layout keeps is an orphan event and a removal.
  assert.deepEqual(tabSessionCore({ surfaceKind: kindOf({}) }).reconcile(["tab-b", "tab-c"], (tab) => tab === "tab-b"), [
    { type: "event", level: "info", event: "workbench.tab.session.orphan", fields: { tab: "tab-c" } },
    { type: "write", tab: "tab-c", regions: null },
  ]);
  await sessions.reconcile((tab) => tab === "tab-b");
  assert.deepEqual(workspaceCalls(wire, "tabSessionPut").at(-1), { kind: "tabSessionPut", tab: "tab-c", regions: null });
  await wire.finish();
});

test("a failed coalesced write is shown through the error display", async () => {
  const wire = selectPageWire("tab-session-write-failed");
  // The host refuses the write of the session because the disk is full.
  wire.declareReply("documentInteractionState", [{ result: "AAAA" }]);
  wire.declareReply("workspace:tabSessionPut", [{ error: "disk full" }]);
  const failures = [];
  const { regions, sessions } = start(failures);
  regions.attached("tab-a", "page");
  sessions.navigated("tab-a", "page", { index: 0, entries: [{ url: "https://a.test/", title: "" }] });
  // The flush of the quit runs the read of the navigation now, and its write fails.
  await sessions.flush();
  await sessions.idle();
  assert.deepEqual(failures, ["tab session of tab-a: disk full"]);
  await wire.finish();
});

// F1194-1 (docs/spec/exposure.md#error-presentation): the next write of the session of a tab that succeeds withdraws the error of its
// failed write.
test("a succeeding write withdraws the error of the failed session write of its tab", async () => {
  const wire = selectPageWire("tab-session-write-recovered");
  // The first write is refused because the disk is full, and the second write of the same tab is accepted.
  wire.declareReply("documentInteractionState", [{ result: "AAAA" }, { result: "AAAA" }]);
  wire.declareReply("workspace:tabSessionPut", [{ error: "disk full" }, { result: "$bytes" }]);
  const failures = [];
  const stored = [];
  const { regions, sessions } = start(failures, stored);
  regions.attached("tab-a", "page");
  sessions.navigated("tab-a", "page", { index: 0, entries: [{ url: "https://a.test/", title: "" }] });
  await sessions.flush();
  await sessions.idle();
  assert.deepEqual({ failures, stored }, { failures: ["tab session of tab-a: disk full"], stored: [] });
  await sessions.flush();
  await sessions.idle();
  assert.deepEqual(stored, ["tab session tab-a"]);
  await wire.finish();
});

// A dialog surface ends with its close and no layout reopens it, so the session of its regions is neither read nor written; the kind of
// the surface that the window holds decides it, not the form of its id (docs/spec/projects.md#persistence).
// contract: tab-session.kept-by-the-kind-of-the-surface
test("the regions of a dialog surface keep no tab session", async () => {
  const kinds = { "dialog/main/card/edit": "dialog", "tab-7": "dialog", "dialog/main/card/@modal-1": "modal" };
  const core = tabSessionCore({ surfaceKind: kindOf(kinds) });
  for (const dialog of Object.keys(kinds)) core.navigated(dialog, "page", at(0, "https://a.test/"), 0);
  assert.equal(core.deadline(), null, "a navigation of a dialog region starts no read");

  const wire = selectPageWire("tab-session-import-the-regions-of-a-dialog-surface");
  const { regions, sessions } = start([], [], kinds);
  for (const dialog of Object.keys(kinds)) {
    regions.attached(dialog, "page");
    assert.equal(await sessions.read(dialog), undefined);
    sessions.navigated(dialog, "page", at(0, "https://a.test/"));
  }
  await sessions.flush();
  assert.deepEqual(wire.calls.filter(({ name }) => name === "workspace"), [], "no session of the dialog is read or written");
});

// A surface id is opaque (docs/spec/exposure.md#surface-ids): a tab whose id starts with dialog/ keeps its session as every tab does,
// so an attach reads it and the save of the window writes it.
// contract: tab-session.kept-by-the-kind-of-the-surface
test("a tab whose id has the form of a dialog id keeps its tab session", async () => {
  const tab = "dialog/x/y/z";
  const core = tabSessionCore({ surfaceKind: kindOf({ [tab]: "tab" }) });
  core.navigated(tab, "page", at(0, "https://a.test/"), 0);
  assert.equal(core.deadline(), 1000, "a navigation of the tab is read one second after it");

  const wire = selectPageWire("tab-session-kept-by-the-kind-of-the-surface");
  wire.declareReply("workspace:tabSession", { result: { format: 1, regions: { page: { session: "S-d" } } } });
  wire.declareReply("documentInteractionState", [{ result: "S-d" }]);
  wire.declareReply("workspace:tabSessionPut", [{ result: "$bytes" }]);
  const { regions, sessions } = start([], [], { [tab]: "tab" });
  assert.deepEqual(await sessions.read(tab), { page: "S-d" });
  regions.attached(tab, "page");
  sessions.navigated(tab, "page", at(0, "https://a.test/"));
  await sessions.flush();
  await sessions.idle();
  assert.deepEqual(workspaceCalls(wire, "tabSessionPut"), [{ kind: "tabSessionPut", tab, regions: { page: { session: "S-d" } } }]);
  await wire.finish();
});
