// Checks that replacing the shown project in replace mode asks about its modified tabs, releases it, keeps it in the registry, and opens
// the other project in this window (docs/spec/projects.md#settings).
// case of the setup is selected before the modules are imported, because the page reads the host when it imports them. Each test starts
// the page over its own case: it connects the settings and starts the project list to the store of that case, and the state of the
// project list that the earlier tests left stands as the case of the test records it.
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { host, selectPageWire, startPage } from "@soksak/runtime";
import { drained } from "./support/drained.mjs";

const PROJECT = {
  id: "prj-one", root: "/work/one", identity: "1:1", title: "one", color: "#fff", named: 1,
  activeSpaceId: "spc-one", spaces: [{ id: "spc-one", title: "SPACE1", layout: { state: { root: { card: "main" }, name: "one" } } }], settings: {},
};
// The stored settings store the operations of the page (the class call) and the start of the document (the class lifecycle).
const COMMON = { "diagnostics.log": { lifecycle: "info", call: "info" }, projectOpening: "replace" };
const POLICY = { lifecycle: "info", input: "error", call: "info", io: "error", frame: "error" };

let wire = selectPageWire("projects-close-window-start");

// The window of the page: its address, its history and the error event that the page reports failures through.
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://soksak.test/index.html" });
globalThis.document = dom.window.document;
globalThis.location = dom.window.location;
globalThis.history = dom.window.history;
globalThis.dispatchEvent = dom.window.dispatchEvent.bind(dom.window);
globalThis.ErrorEvent = dom.window.ErrorEvent;
// The failures reported through the window error event.
const reported = [];
dom.window.addEventListener("error", (event) => reported.push(event.message));

const projects = await import("../projects.js");
const { orderedCallsAnswered } = await import("../host.js");
const { HostWorkspaceStore } = await import("../host-store.js");
const { set } = await import("../settings.js");
const { logGate } = await import("../log-gate.js");
const { flushEvents, recordWorkbenchStart } = await import("../page-log.js");

/* Whether the person keeps a modified tab; the question is recorded in `order` and `asks`. */
let kept = false;
/* When set, the answer about the modified tabs waits for this promise. */
let held = null;
/* The questions and the emptied planes in the order of the callbacks, and the number of host calls at each question. */
const order = [];
const asks = [];
projects.onSwitch({
  check: () => {}, save: () => PROJECT.spaces[0].layout, load: () => {}, update: () => {}, retain: async () => {},
  presented: async () => {}, empty: async () => { order.push("empty"); },
  settleTabs: async () => { order.push("ask"); asks.push(wire.calls.length); if (held) await held; return !kept; },
});

// The start of the page: the first screen is the project home, and the start of the document is the first event that leaves the log.
projects.begin({ common: structuredClone(COMMON), projects: [], open: [] });
await orderedCallsAnswered();
logGate.set(POLICY);
recordWorkbenchStart(location, performance.timeOrigin);
await flushEvents();
await wire.finish();

/**
 * Starts the page over the case of a test: the settings and the project list connect to the store of that case, so no call of the page
 * reaches the case of an earlier test. The address of the start names the project `project`, or no project, so no test starts at the
 * address that an earlier test left.
 */
async function start(name, { project = null } = {}) {
  wire = selectPageWire(name);
  // A recording answers from the stored workspace of the two projects, and the host opens each project in this window.
  wire.seedWorkspace({ settings: { format: 1, ...COMMON }, projects: { format: 4, projects: [PROJECT, OTHER] }, open: [] });
  wire.declareReply("projectOpen", { result: { local: true } });
  history.replaceState(null, "", project === null ? location.pathname : `${location.pathname}?project=${project}`);
  order.length = 0;
  asks.length = 0;
  const store = new HostWorkspaceStore(host);
  await startPage(wire, store, projects, {});
}

/** The names of the host calls of the page from the call at index `from` on. */
const namesFrom = (from) => wire.calls.slice(from).map(({ name }) => name);
/** The calls of the page from index `from` on that carry the host call name. */
const callsFrom = (from, name) => wire.calls.slice(from).filter((call) => call.name === name);
const isRemove = ({ name, payload }) => name === "workspace" && payload.kind === "remove";
/** The events of the log batches that the page sent from index `from` on. */
const eventsFrom = (from) => callsFrom(from, "log").filter(({ payload }) => payload.action === "batch").flatMap(({ payload }) => payload.events);


// On a first run the starter install emits a plugin change before the page initialises its projects (F199.4).
test("flushing the projects before initialise fails with an explicit error", async () => {
  await assert.rejects(projects.flush(), { message: "projects.flush: the projects are not initialised" });
});

const OTHER = {
  id: "prj-two", root: "/work/two", identity: "2:2", title: "two", color: "#fff", named: 1,
  activeSpaceId: "spc-two", spaces: [{ id: "spc-two", title: "SPACE1", layout: { state: { root: { card: "main" }, name: "two" } } }], settings: {},
};

test("a kept modified tab of the shown project keeps the project and opens nothing", async () => {
  await start("projects-replace-kept");
  await projects.activate(PROJECT.id);
  kept = true;
  const from = wire.calls.length;
  await projects.activate(OTHER.id);
  await drained();
  assert.deepEqual(order, ["ask"]);
  assert.deepEqual(namesFrom(from), [], "a kept modified tab sent a host call");
  await wire.finish();
});

test("replacing the shown project asks first, releases the project, and opens the other project in this window", async () => {
  await start("projects-replace-shown");
  await projects.activate(PROJECT.id);
  kept = false;
  const from = wire.calls.length;
  await projects.activate(OTHER.id);
  await drained();
  assert.deepEqual(order, ["ask"]);
  assert.equal(asks[0], from, `the window opened or released before the question: ${namesFrom(from)}`);
  const opened = callsFrom(from, "projectOpen");
  assert.equal(opened.length, 1, `the other project opened ${opened.length} times`);
  assert.deepEqual(opened[0].payload, { id: OTHER.id, root: OTHER.root, separate: false, geometry: null }, "replace opened the project in another window");
  const released = callsFrom(from, "projectRelease");
  assert.deepEqual(released.map(({ payload }) => payload), [PROJECT.id], "the shown project was not released");
  assert.ok(wire.calls.indexOf(released[0]) > wire.calls.indexOf(opened[0]), "the shown project was released before the other project opened");
  assert.deepEqual(reported, []);
  await wire.finish();
});
