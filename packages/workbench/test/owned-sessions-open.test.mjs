// The owned session messages of the main page against the page-wire case owned-sessions-open: the restart listing, and open, resize,
// input, send, sendnow, read, a read of retained rows, program and end through the owner surface (docs/spec/plugins.md#owned-sessions, docs/spec/persistent-services.md#owned-session-messages).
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
const wire = selectPageWire("owned-sessions-open");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
// The cells of the rows "$ ls" and "README.md" of a screen reply of the sidecar, in the form of the rows of screen.rows: the dim text of the
// second row is a suggestion that the program draws.
const readCell = (ch, dim) => ({ ...(ch === "" ? {} : { ch }), width: 1, bold: false, italic: false, underline: false, inverse: false, dim });
const READ_CELLS = [[..."$ ls"].map((ch) => readCell(ch === " " ? "" : ch, false)), [..."README.md"].map((ch) => readCell(ch, true))];
// The sidecar replies of the case, one per sidecarSend call in the order of the calls. The open reply echoes the creation identifier that
// the page generates for the call, which the recording binds to the page variable creation-1.
wire.declareReply("sidecarSessions", { result: { sessions: [] } });
wire.declareReply("viewSidecarSend", { result: { session: "ses-1", size: { width: 900, height: 500, scale: 2 } } });
wire.declareReply("sidecarSend", [
  { result: { session: "ses-1", creation: "$creation-1" } },
  { result: { session: "ses-1", size: { width: 1000, height: 600, scale: 2 } } },
  { result: { session: "ses-1" } },
  { result: { session: "ses-1" } },
  { result: { session: "ses-1" } },
  { result: { session: "ses-1" } },
  { result: { session: "ses-1" } },
  { result: { from: 40, rows: ["$ ls", "README.md"], cells: READ_CELLS, cursor: { row: 1, column: 0 } } },
  { result: { rows: ["$ ls"], cursor: { row: 0, column: 4 } } },
  { result: { from: -1, rows: ["$ ls"], cursor: { row: 0, column: 4 } } },
  { result: { from: 0, rows: ["$ ls"], cursor: { row: 0, column: 4 } } },
  { result: { from: 0, rows: ["$ ls"], cells: "cells", cursor: { row: 0, column: 4 } } },
  { result: { from: 0, rows: ["$ ls"], cells: [], cursor: { row: 0, column: 4 } } },
  { result: { from: 0, rows: ["$ ls", ""], cells: [[], "row"], cursor: { row: 0, column: 4 } } },
  { result: { from: 120, count: 2, rows: ["$ ls", "README.md"] } },
  { result: { session: "ses-1", ended: true } },
]);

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
const { installCoreExposure } = await import("../core-exposure.js");
const { endOwnedSession, inputOwnedSession, ownedReplyFailure, openOwnedSession, ownedSessionsState, readOwnedSession, resizeOwnedSession, sendNowOwnedSession, sendOwnedSession, startOwnedSessions } = await import("../owned-sessions.js");
const { flushEvents } = await import("../page-log.js");
const { endSourceOrigin, registerSourceOrigin } = await import("../source-origins.js");
// The stored policy of the settings, which the page applies at its start, stores the lifecycle events at info (the case records them).
const { logGate, logPolicyOf } = await import("../log-gate.js");
logGate.set(logPolicyOf({ lifecycle: "info" }));
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow("main");
begin({ common: { "diagnostics.log": { lifecycle: "info" } }, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
    root: { card: "main", data: { tabs: [{ id: OWNER, plugin: SESSION, title: SESSION, origin: { directory: null }, role: null }], activeId: OWNER } } } } },
], activeSpaceId: "spc-aaaaaa", named: 2 }] });

// The commands are called as their module functions here: a command run also records its own debug event, which the policy of this case
// does not store, so the case would depend on when the page reports the counts of the events that it gated.
test("core.session.open refuses a size whose width, height or scale is not positive before any sidecar request", async () => {
  await assert.rejects(openOwnedSession({ plugin: SESSION, params: {}, size: { width: 0, height: 384, scale: 2 } }, OWNER),
    /size width, height and scale must be positive numbers/);
});

test("core.session.open refuses an input that is not {steer, sendNow?} with non-empty texts before any sidecar request", async () => {
  for (const input of [null, "\r", [], {}, { steer: "" }, { steer: 13 }, { steer: "\r", sendNow: "" }, { steer: "\r", sendNow: null }, { steer: "\r", queue: "\t" }]) {
    await assert.rejects(openOwnedSession({ plugin: SESSION, params: {}, size: { width: 640, height: 384, scale: 2 }, input }, OWNER),
      { message: "core.session.open input must be {steer, sendNow?} with non-empty texts" }, JSON.stringify(input));
  }
});

test("a refusal of the sidecar that states its rule and reason keeps them in the failure text", () => {
  assert.equal(ownedReplyFailure("core.session.input", { error: "guardRefused", rule: "untracked", reason: "the line is not followed" }).message,
    "core.session.input: guardRefused: untracked: the line is not followed");
  assert.equal(ownedReplyFailure("core.session.read", { error: "unknownSession" }).message, "core.session.read: unknownSession");
  assert.equal(ownedReplyFailure("core.session.read", { rows: [] }), null);
});

test("the owned session messages open, resize and end a session through the owner surface", async () => {
  // The restart reconciliation reads the sessions of the sidecar, which the case answers with none.
  await startOwnedSessions();
  // The open declares the input that send and sendnow type after the paste; the open message carries it to the sidecar, which stores it.
  const opened = await openOwnedSession({ plugin: SESSION, params: { name: "agent" }, size: { width: 640, height: 384, scale: 2 },
    input: { steer: "\r", sendNow: "\x18\x13" } }, OWNER);
  assert.deepEqual(opened, { session: "ses-1" });
  assert.deepEqual(ownedSessionsState(), [{ session: "ses-1", plugin: SESSION, owner: OWNER, shownBy: null, program: null, params: { name: "agent" },
    input: { steer: "\r", sendNow: "\x18\x13" } }]);
  assert.deepEqual(await resizeOwnedSession({ session: "ses-1", size: { width: 1000, height: 600, scale: 2 } }, OWNER),
    { session: "ses-1", size: { width: 1000, height: 600, scale: 2 } });
  // While the host holds a view source of the owner, the request goes through that view with its source generation, because the host
  // refuses a window send for a mounted surface; the end of the source sends through the window again.
  assert.equal(registerSourceOrigin(SESSION, OWNER, 3), true);
  assert.deepEqual(await resizeOwnedSession({ session: "ses-1", size: { width: 900, height: 500, scale: 2 } }, OWNER),
    { session: "ses-1", size: { width: 900, height: 500, scale: 2 } });
  assert.equal(endSourceOrigin(SESSION, OWNER, 3), true);
  // Another surface is refused before any sidecar request, and a text that contains CR or LF is refused before the paste.
  await assert.rejects(inputOwnedSession({ session: "ses-1", text: "ls\r" }, "tab-other"), /^Error: session ses-1 is owned by tab-aaaaa1$/);
  await assert.rejects(readOwnedSession({ session: "ses-1" }, "tab-other"), /^Error: session ses-1 is owned by tab-aaaaa1$/);
  await assert.rejects(sendOwnedSession({ session: "ses-1", text: "ls\r" }, OWNER), /^Error: core.session.send text must not contain CR or LF$/);
  await assert.rejects(sendNowOwnedSession({ session: "ses-1", text: "ls\n" }, OWNER), /^Error: core.session.sendnow text must not contain CR or LF$/);
  await assert.rejects(sendNowOwnedSession({ session: "ses-1", text: "ls" }, "tab-other"), /^Error: session ses-1 is owned by tab-aaaaa1$/);
  // The owner types the text as given, sends a text as one paste and the steer input, sends one now as one paste and the sendNow input,
  // and reads the screen of the sidecar.
  assert.deepEqual(await inputOwnedSession({ session: "ses-1", text: "ls\r" }, OWNER), {});
  assert.deepEqual(await sendOwnedSession({ session: "ses-1", text: "ls" }, OWNER), {});
  assert.deepEqual(await sendNowOwnedSession({ session: "ses-1", text: "stop" }, OWNER), {});
  assert.deepEqual(await readOwnedSession({ session: "ses-1" }, OWNER),
    { from: 40, rows: ["$ ls", "README.md"], cells: READ_CELLS, cursor: { row: 1, column: 0 } });
  // A screen reply of the sidecar without a from of 0 or more is refused.
  for (let reply = 0; reply < 2; reply++) {
    await assert.rejects(readOwnedSession({ session: "ses-1" }, OWNER),
      { message: "core.session.read: the sidecar reply from must be an integer of 0 or more" });
  }
  // A screen reply of the sidecar without one array of cells for each row of rows is refused.
  for (let reply = 0; reply < 4; reply++) {
    await assert.rejects(readOwnedSession({ session: "ses-1" }, OWNER),
      { message: "core.session.read: the sidecar reply cells must hold an array of cells for each row of rows" });
  }
  // A read with from and count asks for those retained rows and returns the reply of the sidecar unchanged; invalid members are refused
  // before any sidecar request.
  for (const [params, refusal] of [
    [{ from: 0 }, "core.session.read from and count are required together"],
    [{ count: 1 }, "core.session.read from and count are required together"],
    [{ from: -1, count: 1 }, "core.session.read from must be an integer of 0 or more"],
    [{ from: 1.5, count: 1 }, "core.session.read from must be an integer of 0 or more"],
    [{ from: "0", count: 1 }, "core.session.read from must be an integer of 0 or more"],
    [{ from: null, count: 1 }, "core.session.read from must be an integer of 0 or more"],
    [{ from: 2 ** 53, count: 1 }, "core.session.read from must be an integer of 0 or more"],
    [{ from: 0, count: 0 }, "core.session.read count must be an integer from 1 to 200"],
    [{ from: 0, count: 201 }, "core.session.read count must be an integer from 1 to 200"],
    [{ from: 0, count: 2.5 }, "core.session.read count must be an integer from 1 to 200"],
  ]) {
    await assert.rejects(readOwnedSession({ session: "ses-1", ...params }, OWNER), { message: refusal });
  }
  assert.deepEqual(await readOwnedSession({ session: "ses-1", from: 120, count: 2 }, OWNER), { from: 120, count: 2, rows: ["$ ls", "README.md"] });
  // The sidecar reports the program state of the session to its owner; the status shows each state in turn.
  wire.deliverNotice({ event: "sidecar-message", payload: { sidecar: "@scope/fixture-sidecar", surface: "tab-aaaaa1", body: { event: "session.program", session: "ses-1", state: "working" } } });
  assert.deepEqual(ownedSessionsState()[0].program, { state: "working" });
  wire.deliverNotice({ event: "sidecar-message", payload: { sidecar: "@scope/fixture-sidecar", surface: "tab-aaaaa1", body: { event: "session.program", session: "ses-1", state: "idle" } } });
  assert.deepEqual(ownedSessionsState()[0].program, { state: "idle" });
  await endOwnedSession({ session: "ses-1" }, OWNER);
  assert.deepEqual(ownedSessionsState(), []);
  await flushEvents();
  await wire.finish();
});
