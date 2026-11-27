// The mode system takes the appearance that the host reports, and follows each appearance that the host publishes
// (docs/spec/settings.md#pages, docs/spec/exposure.md#workbench-statuses). The host calls are answered by the page-wire case
// settings-system-mode (docs/spec/cases/page-wire/README.md).
import test from "node:test";
import assert from "node:assert/strict";
import { JSDOM } from "jsdom";
import { host, selectPageWire } from "@soksak/runtime";

const wire = selectPageWire("settings-system-mode");
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
const { HostWorkspaceStore } = await import("../host-store.js");
const { connectSettings, effectiveMode, flushSettings, set, value } = await import("../settings.js");

test("the system mode shows the appearance that the host reports and follows each published appearance", async () => {
  await connectSettings(new HostWorkspaceStore(host));
  set({ mode: "system" }, "common", "test-system-mode");
  await flushSettings();
  assert.equal(value("mode"), "system");
  assert.equal(effectiveMode(), "light", "the system mode did not take the reported light appearance");
  wire.deliverNotice();
  assert.equal(effectiveMode(), "dark", "the published dark appearance did not reach the system mode");
  set({ mode: "dark" }, "common", "test-system-mode");
  await flushSettings();
  assert.equal(effectiveMode(), "dark");
  wire.deliverNotice();
  assert.equal(effectiveMode(), "dark", "a published appearance changed a stored dark mode");
  wire.finish();
});
