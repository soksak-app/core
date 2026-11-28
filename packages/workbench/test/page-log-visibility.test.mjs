// A page that changes its visibility sends the events and the counts it holds, as the unload does (docs/spec/logging.md#writers). The test
// runs in its own file, because the page log keeps one clock anchor for each module instance, and a file runs one page.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";

const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://soksak.test/index.html" });

// The turn of the host calls is one macrotask, so the batch that the change sends has been called once it has passed.
const turn = () => new Promise((resolve) => setTimeout(resolve, 0));

test("visibilitychange sends the counts that the closed gate holds in a batch of the page", async () => {
  const wire = selectPageWire("page-log-visibility");
  const { emitEvent, flushOnUnload } = await import("../page-log.js");
  flushOnUnload(dom.window);
  emitEvent("info", "workbench.trace.picker.close", { reason: "dismiss" });
  await turn();
  dom.window.document.dispatchEvent(new dom.window.Event("visibilitychange", { bubbles: true }));
  await turn();
  const events = wire.calls.filter((call) => call.name === "log" && call.payload?.action === "batch").flatMap((call) => call.payload.events);
  assert.ok(events.some((event) => event.event === "workbench.log.gated"),
    `the visibility change sent no count of the closed gate; the batches hold ${JSON.stringify(events.map((event) => event.event))}`);
  await wire.finish();
});
