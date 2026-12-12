// Checks that a status that a service registers on a spec surface of its plugin is held on that surface by the registry of the main page,
// also when the host announces it again to a reloaded page, that it ends with the service, that a request naming the spec surface is
// forwarded to the service with served, and that a value of the service for the spec surface reaches the watch of that surface
// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { answerViewCall } from "@soksak/plugin-api/view-answer";
import { selectPageWire } from "@soksak/runtime";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
// The trace module reads the wire when it is imported, so the registry is imported while a case without calls is selected.
const imports = selectPageWire("service-spec-statuses-imports");
const { createRegistry } = await import("../exposure.js");
await imports.finish();

const SERVICE = "service/main/fieldprobe";
const SPEC = "tab-spec1";

/** A registry of the plugin fieldprobe whose window holds SERVICE and the spec tab SPEC, and the host calls that it made. */
function specRegistry() {
  const calls = [];
  const made = createRegistry({
    call: async (name, arg) => {
      calls.push([name, arg]);
      return { result: null };
    },
    report: (error) => { throw error; },
  });
  made.declare("fieldprobe", {
    status: [{ name: "fieldprobe.rows", description: "Rows.", schema: { type: "array" } }], commands: [], element: [],
  });
  made.configure({
    surfacePlugin: (surface) => (surface === SERVICE || surface === SPEC ? "fieldprobe" : null),
    surfaceKind: (surface) => (surface === SERVICE ? "service" : surface === SPEC ? "tab" : null),
  });
  return { made, calls };
}

// contract: service.records-spec-statuses-with-the-service
test("an announced status of a service with served is held on the spec surface and ends with the service", () => {
  const { made } = specRegistry();
  made.registered({ surface: SERVICE, kind: "status", name: "fieldprobe.rows", served: SPEC });
  assert.deepEqual(made.registrants("status", "fieldprobe.rows"), [SPEC]);
  // The host announces it again to a reloaded page in the same form, and the registry still holds it on the spec surface only.
  made.registered({ surface: SERVICE, kind: "status", name: "fieldprobe.rows", served: SPEC });
  assert.deepEqual(made.registrants("status", "fieldprobe.rows"), [SPEC]);
  made.registered({ surface: SERVICE, closed: true });
  assert.deepEqual(made.registrants("status", "fieldprobe.rows"), []);
});

test("served from a surface that is not a service or with a kind other than status is refused", () => {
  const { made } = specRegistry();
  assert.throws(() => made.registered({ surface: SPEC, kind: "status", name: "fieldprobe.rows", served: SPEC }),
    { message: "only a service registers a status on a served surface" });
  assert.throws(() => made.registered({ surface: SERVICE, kind: "command", name: "fieldprobe.rows", served: SPEC }),
    { message: "only a service registers a status on a served surface" });
  assert.deepEqual(made.registrants("status", "fieldprobe.rows"), []);
});

test("a watch of the spec surface is forwarded to the service with served and takes the values of the service for that surface", async () => {
  const { made, calls } = specRegistry();
  made.registered({ surface: SERVICE, kind: "status", name: "fieldprobe.rows", served: SPEC });
  const seen = [];
  made.configure({ onStoredChange: null });
  await made.handle({ method: "status.watch", params: { name: "fieldprobe.rows", surface: SPEC } });
  const forwarded = calls.filter(([name]) => name === "exposureForward").map(([, arg]) => arg);
  assert.equal(forwarded.length, 1);
  assert.equal(forwarded[0].surface, SERVICE);
  assert.equal(forwarded[0].served, SPEC);
  assert.equal(forwarded[0].method, "status.watch");
  made.changed({ surface: SPEC, name: "fieldprobe.rows", value: [1], version: 1 });
  for (const [name, arg] of calls) if (name === "exposureChanged") seen.push(arg);
  assert.deepEqual(seen, [{ name: "fieldprobe.rows", surface: SPEC, value: [1] }]);
});

/** The options of answerViewCall for the service, whose runtime records the registrations and the values that reach it. */
function serviceOptions(calls) {
  const record = (name) => (...args) => { calls.push([name, ...args]); return null; };
  return {
    plugin: "fieldprobe", surface: SERVICE, pending: new Map(), emitEvent() {},
    tab: {}, runtime: { exposure: { registered: record("registered"), changed: record("changed") } },
    specTab: (surface) => (surface === SPEC ? { replaceParams() {} } : null),
  };
}

test("a service sends a value of a status of a spec surface of its plugin with surface, and another surface is refused", async () => {
  const calls = [];
  const options = serviceOptions(calls);
  await answerViewCall({ id: 1, command: "runtime.native.call",
    params: { name: "changed", payload: { name: "fieldprobe.rows", surface: SPEC, value: [1], version: 1 } } }, options);
  await assert.rejects(answerViewCall({ id: 2, command: "runtime.native.call",
    params: { name: "changed", payload: { name: "fieldprobe.rows", surface: "tab-view1", value: [1], version: 1 } } }, options),
  { message: "view call changed status fieldprobe.rows surface tab-view1 is not a spec surface of fieldprobe" });
  assert.deepEqual(calls, [["changed", { name: "fieldprobe.rows", surface: SPEC, value: [1], version: 1 }]]);
});

// contract: service.records-spec-statuses-with-the-service
test("a window snapshot asks no document of a spec surface that holds only statuses of its service", async () => {
  const { made, calls } = specRegistry();
  made.configure({
    snapshotParts: () => ({ layout: null, plugins: [], surfaces: [
      { surface: SPEC, plugin: "fieldprobe", kind: "tab", state: "loaded", visible: true },
    ] }),
  });
  made.registered({ surface: SERVICE, kind: "status", name: "fieldprobe.rows", served: SPEC });
  const { result: snapshot, error } = await made.handle({ method: "exposure.snapshot", params: {} });
  assert.equal(error, undefined);
  assert.deepEqual(calls.filter(([name, arg]) => name === "exposureForward" && arg.method === "exposure.snapshot"), []);
  const group = snapshot.groups.find((entry) => entry.surface === SPEC);
  assert.deepEqual([group.status, group.commands, group.element], [[], [], []]);
});
