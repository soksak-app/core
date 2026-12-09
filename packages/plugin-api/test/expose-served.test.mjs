// Checks that createExpose of a service registers a status on each spec surface of its plugin and answers the requests that the
// workbench forwards with `served` from the registration of that surface (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface).
import assert from "node:assert/strict";
import test from "node:test";
import { EXPOSURE_ERRORS, createExpose } from "../index.js";

const exposes = () => ({ status: [{ name: "room.view", description: "View.", schema: { type: "object" } }] });

// contract: service.records-spec-statuses-with-the-service
test("a service registers a status per spec surface and answers a request with served from that surface", async () => {
  const registered = [];
  const replies = [];
  const changes = [];
  let request = null;
  const port = {
    caller: { kind: "surface", surface: "service/main/room" },
    register: async (kind, name, options) => { registered.push([kind, name, options ?? null]); },
    onRequest: async (fn) => { request = fn; },
    reply: (id, payload) => { replies.push([id, payload]); },
    changed: async (name, value, version, served) => { changes.push([name, value, version, served ?? null]); },
    report: async (message) => { throw new Error(`unexpected report: ${message}`); },
  };
  const expose = createExpose(port, async () => exposes());
  const values = { "tab-a": { n: 1 }, "tab-b": { n: 2 } };
  const listeners = new Map();
  for (const surface of ["tab-a", "tab-b"]) {
    await expose.status("room.view", () => values[surface], (fn) => { listeners.set(surface, fn); return () => listeners.delete(surface); }, { surface });
  }
  await expose.status("room.view", () => values["tab-a"], () => () => {}, { surface: "tab-a" });
  assert.deepEqual(registered, [["status", "room.view", { surface: "tab-a" }], ["status", "room.view", { surface: "tab-b" }]],
    "a served status registers once per surface");
  request({ id: 1, method: "status.get", params: { name: "room.view" }, served: "tab-b" });
  request({ id: 2, method: "status.get", params: { name: "room.view" }, served: "tab-a" });
  request({ id: 3, method: "status.get", params: { name: "room.view" }, served: "tab-c" });
  request({ id: 4, method: "status.watch", params: { name: "room.view" }, served: "tab-b" });
  await new Promise((resolve) => setImmediate(resolve));
  values["tab-b"] = { n: 3 };
  listeners.get("tab-b")(values["tab-b"]);
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(replies.sort((a, b) => a[0] - b[0]).slice(0, 3), [
    [1, { result: { n: 2 } }],
    [2, { result: { n: 1 } }],
    [3, { error: { code: EXPOSURE_ERRORS.unregistered, message: "status room.view is not registered on tab-c" } }],
  ]);
  assert.deepEqual(changes.at(-1), ["room.view", { n: 3 }, changes.at(-1)[2], "tab-b"], "a watched value carries its surface");
  assert.ok(changes.every((change) => change[3] === "tab-b"));
});
