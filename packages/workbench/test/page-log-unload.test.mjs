// A page that unloads sends the events and the counts it holds: the batch of pagehide carries the counts of the closed gate, which
// otherwise leave only in the next batch or at a flush (docs/spec/logging.md#writers). The page-wire case answers no call of this
// test, so the test reads the calls that the page makes.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";

const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://soksak.test/index.html" });

// The turn of the host calls is one macrotask, so the batch that the unload sends has been called once it has passed.
const turn = () => new Promise((resolve) => setTimeout(resolve, 0));

test("pagehide sends the counts that the closed gate holds in a batch of the page", async () => {
  const wire = selectPageWire("page-log-unload");
  const { emitEvent, flushOnUnload } = await import("../page-log.js");
  flushOnUnload(dom.window);
  // The trace event is refused by the gate of its class while the trace is off, so only its count is held.
  emitEvent("info", "workbench.trace.picker.close", { reason: "dismiss" });
  await turn();
  assert.equal(wire.calls.filter((call) => call.name === "log" && call.payload?.action === "batch").length, 0,
    "the held counts left before the unload, so the unload test does not observe them");
  dom.window.dispatchEvent(new dom.window.Event("pagehide"));
  await turn();
  const events = wire.calls.filter((call) => call.name === "log" && call.payload?.action === "batch").flatMap((call) => call.payload.events);
  assert.ok(events.some((event) => event.event === "workbench.log.gated"),
    `the unload sent no count of the closed gate; the batches hold ${JSON.stringify(events.map((event) => event.event))}`);
});

test("visibilitychange sends the counts that the closed gate holds in a batch of the page", async () => {
  const wire = selectPageWire("page-log-unload");
  const { emitEvent, flushOnUnload } = await import("../page-log.js");
  flushOnUnload(dom.window);
  emitEvent("info", "workbench.trace.picker.close", { reason: "dismiss" });
  await turn();
  dom.window.document.dispatchEvent(new dom.window.Event("visibilitychange", { bubbles: true }));
  await turn();
  const events = wire.calls.filter((call) => call.name === "log" && call.payload?.action === "batch").flatMap((call) => call.payload.events);
  assert.ok(events.some((event) => event.event === "workbench.log.gated"),
    `the visibility change sent no count of the closed gate; the batches hold ${JSON.stringify(events.map((event) => event.event))}`);
});
