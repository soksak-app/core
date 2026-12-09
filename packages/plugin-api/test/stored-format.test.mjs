// Checks the older stored formats in the SDK and in its test host (docs/spec/plugins.md#older-stored-formats): the test host replays
// docs/spec/cases/stored-format/entries.json as the workbenches do, and a read that the plugin hands a migration passes an entry of a
// lower format to it and stores the migrated value before it answers it, or fails with the reason and leaves the entry unchanged.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { readMigrated } from "../stored-format.js";
import { createSurfaceContext } from "../surface.js";
import { openView, overlayStart } from "../testing.js";

const CASE = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/stored-format/entries.json", import.meta.url), "utf8"));
const PROJECT = { id: "p1", root: "/projects/p1" };
const START = { surface: "probe-surface", params: null, origin: { directory: null }, project: PROJECT, section: null };
const OVERLAY = overlayStart("probe", "aged", "a1", { project: PROJECT });

/** The fixtures of the view of plugin probe, with the key note of the case declared in the declared format of the case. */
const fixtures = (extra = {}) => ({
  declarations: { status: [], commands: [], element: [] },
  contributions: [],
  project: PROJECT,
  data: { note: { schema: CASE.schema, default: "default", format: CASE.declared } },
  ...extra,
});

/** The outcome of a call: {answer} when it answered, {error} with the message when it failed, so a row fails by its assertion. */
const outcome = (call) => Promise.resolve().then(call).then((answer) => ({ answer }), (error) => ({ error: error.message }));

/** The outcome that a read row wants, with the refusal of its subject for a refused format. */
const wanted = (row, refusal) => ("refused" in row ? { error: refusal(row.refused) } : { answer: row.answer });

/** The view of plugin probe on start, whose stored state is the entry stored and whose key note stores the entry stored. */
const viewOf = (start, stored, extra = {}) => openView("probe", {
  start,
  host: fixtures({
    state: { format: CASE.declared, entry: stored },
    ...(stored === null ? {} : { entries: { note: stored } }),
    ...extra,
  }),
});

test("the test host answers each read row of the case on a tab state, an overlay state and a project key", { timeout: 20000 }, async () => {
  for (const [index, row] of CASE.reads.entries()) {
    const params = row.entry ? { entry: true } : null;
    const tab = await viewOf(START, row.stored);
    assert.deepEqual(await outcome(() => tab.bridge.calls.request("tab.state.read", params)),
      wanted(row, (found) => `tab probe-surface state format ${found} is not ${CASE.declared}`), `tab row ${index}`);
    assert.deepEqual(await outcome(() => tab.bridge.calls.request("runtime.data.get", { key: "note", ...params })),
      wanted(row, (found) => `project p1 plugin probe data note: stored format ${found} is not declared format ${CASE.declared}`),
      `note row ${index}`);
    await tab.settled();
    await tab.close();
    const overlay = await viewOf(OVERLAY, row.stored);
    assert.deepEqual(await outcome(() => overlay.bridge.calls.request("overlay.state.read", params)),
      wanted(row, (found) => `tab overlay ${OVERLAY.surface} state format ${found} is not ${CASE.declared}`), `overlay row ${index}`);
    await overlay.settled();
    await overlay.close();
  }
});

test("the test host answers each migration row of the case on a project key", { timeout: 20000 }, async () => {
  for (const [index, row] of CASE.migrations.entries()) {
    const view = await viewOf(START, row.standing);
    const params = { key: "note", from: row.from, value: row.value, ...("base" in row ? { base: row.base } : {}) };
    const error = "error" in row ? row.error.replaceAll("<plugin>", "probe").replaceAll("<key>", "note") : undefined;
    assert.deepEqual(await outcome(() => view.bridge.calls.request("runtime.data.migrate", params)),
      error === undefined ? { answer: row.answer } : { error }, `migration row ${index}`);
    assert.deepEqual(await outcome(() => view.bridge.calls.request("runtime.data.get", { key: "note", entry: true })),
      { answer: row.stored === null ? null : { ...row.stored, declared: CASE.declared } }, `stored row ${index}`);
    await view.settled();
    await view.close();
  }
});

test("a tab state read with migrate stores the migrated value before it answers it", { timeout: 5000 }, async () => {
  const view = await viewOf(START, { format: 2, value: "old" });
  const passed = [];
  const read = await view.bridge.runtime.tabState.read({ migrate: async (entry) => { passed.push(entry); return `${entry.value} at 3`; } });
  assert.deepEqual({ read, passed, stored: view.observed.state }, {
    read: "old at 3", passed: [{ format: 2, value: "old" }], stored: [{ format: 3, value: "old at 3" }],
  });
  assert.equal(await view.bridge.runtime.tabState.read(), "old at 3");
  await view.settled();
  await view.close();
});

test("a state read with migrate answers the declared format and nothing stored without calling migrate", { timeout: 5000 }, async () => {
  const calls = [];
  const migrate = (entry) => { calls.push(entry); return "never"; };
  const declared = await viewOf(START, { format: 3, value: "now" });
  const read = await declared.bridge.runtime.tabState.read({ migrate });
  await declared.settled();
  await declared.close();
  const none = await viewOf(OVERLAY, null);
  assert.deepEqual({ read, none: await none.bridge.runtime.overlayState.read({ migrate }), calls }, { read: "now", none: null, calls: [] });
  await none.settled();
  await none.close();
});

test("a refused migration fails the read with its subject and reason and leaves the entry unchanged", { timeout: 5000 }, async () => {
  const refuse = () => { throw new Error("the form is unknown"); };
  const tab = await viewOf(START, { format: 2, value: "old" });
  const onTab = {
    tab: await outcome(() => tab.bridge.runtime.tabState.read({ migrate: refuse })),
    note: await outcome(() => tab.bridge.runtime.data.get("note", { migrate: refuse })),
    stored: [tab.observed.state, tab.observed.data],
    entry: await tab.bridge.calls.request("tab.state.read", { entry: true }),
  };
  await tab.settled();
  await tab.close();
  const overlay = await viewOf(OVERLAY, { format: 1, value: { first: [1, 2] } });
  assert.deepEqual({
    ...onTab,
    overlay: await outcome(() => overlay.bridge.runtime.overlayState.read({ migrate: async () => refuse() })),
    overlayStored: overlay.observed.state,
  }, {
    tab: { error: "tab probe-surface state format 2 was not migrated to 3: the form is unknown" },
    note: { error: "probe data note format 2 was not migrated to 3: the form is unknown" },
    stored: [[], []],
    entry: { format: 2, declared: 3, value: "old" },
    overlay: { error: `tab overlay ${OVERLAY.surface} state format 1 was not migrated to 3: the form is unknown` },
    overlayStored: [],
  });
  await overlay.settled();
  await overlay.close();
});

test("a data read with migrate stores the migrated value with runtime.data.migrate before it answers it", { timeout: 5000 }, async () => {
  const view = await viewOf(START, { format: 1, value: { first: [1, 2] } });
  const read = await view.bridge.runtime.data.get("note", { migrate: ({ value }) => value.first.join(",") });
  assert.deepEqual({ read, stored: view.observed.data, again: await view.bridge.runtime.data.get("note") },
    { read: "1,2", stored: [{ key: "note", value: "1,2" }], again: "1,2" });
  await view.settled();
  await view.close();
});

test("a data read with migrate answers the default of a key that stores nothing", { timeout: 5000 }, async () => {
  const view = await viewOf(START, null);
  assert.equal(await view.bridge.runtime.data.get("note", { migrate: () => "never" }), "default");
  await view.settled();
  await view.close();
});

test("a migrated data value that its schema refuses fails the read and stores nothing", { timeout: 5000 }, async () => {
  const view = await viewOf(START, { format: 2, value: "old" });
  assert.deepEqual({
    read: await outcome(() => view.bridge.runtime.data.get("note", { migrate: () => 5 })),
    entry: await view.bridge.calls.request("runtime.data.get", { key: "note", entry: true }),
    stored: view.observed.data,
  }, { read: { error: "probe data note does not match its schema" }, entry: { format: 2, declared: 3, value: "old" }, stored: [] });
  await view.settled();
  await view.close();
});

test("a data read whose migration another view came before answers the value that the other view stored", { timeout: 5000 }, async () => {
  const passed = [];
  const view = await viewOf(START, { format: 2, value: "old" }, {
    onDataRead: (key, reads, write) => { if (key === "note" && reads === 1) write("other"); },
  });
  const read = await view.bridge.runtime.data.get("note", { migrate: (entry) => { passed.push(entry); return "mine"; } });
  assert.deepEqual({ read, passed, stored: view.observed.data },
    { read: "other", passed: [{ format: 2, value: "old" }], stored: [{ key: "note", value: "other" }] });
  await view.settled();
  await view.close();
});

test("a read again that answers the entry that the store did not migrate fails instead of looping", async () => {
  const entry = { format: 2, declared: 3, value: "old" };
  let reads = 0;
  const read = readMigrated({
    subject: "probe data note",
    read: async () => { reads += 1; return structuredClone(entry); },
    migrate: () => "new",
    store: async () => false,
    absent: () => null,
  });
  assert.deepEqual({ read: await outcome(() => read), reads },
    { read: { error: "probe data note: the store refused the migration of the entry that it answered" }, reads: 2 });
});

test("the tab state of a surface context passes migrate the entry of a lower format and writes its value", async () => {
  const runtime = { exposure: { command() {} }, sidecar() {}, command() {}, emit() {}, native: {} };
  const TAB = { title() {}, footer() {}, directory() {}, notify() { return "notice-1"; }, progress() {}, done() {}, modified() {}, error() {}, keep() {} };
  let stored = { format: 2, value: "old" };
  const state = {
    read: ({ entry = false } = {}) => (entry ? { ...stored, declared: 3 } : stored.value),
    write: (value) => { stored = { format: 3, value }; },
  };
  const context = createSurfaceContext({
    page: { notify() { return "notice-1"; }, progress() {}, done() {} }, origin: { directory: null }, closing: new AbortController().signal,
    root: { appendChild() {} }, surfaceId: "tab-1", runtime, icon: (name) => name, tab: { ...TAB, state },
  });
  assert.deepEqual({
    read: await context.tab.state.read({ migrate: ({ value }) => `${value} at 3` }),
    stored,
    refused: await outcome(() => {
      stored = { format: 1, value: "first" };
      return context.tab.state.read({ migrate: () => { throw new Error("no form 1"); } });
    }),
  }, {
    read: "old at 3",
    stored: { format: 3, value: "old at 3" },
    refused: { error: "tab tab-1 state format 1 was not migrated to 3: no form 1" },
  });
});
