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
const { THEMES, connectSettings, currentGroupLook, effectiveMode, flushSettings, schemeOf, set, value } = await import("../settings.js");
const { groupLook } = await import("../group-look.js");
const { default: declaration } = await import("../workbench.json", { with: { type: "json" } });

test("the system mode shows the appearance that the host reports and follows each published appearance", async () => {
  await connectSettings(new HostWorkspaceStore(host));
  wire.markStart();
  set({ mode: "system" }, "common", "test-system-mode");
  await flushSettings();
  assert.equal(value("mode"), "system");
  assert.equal(effectiveMode(), "light", "the system mode did not take the reported light appearance");
  // The group look and the theme swatches read the palette of the reported appearance, because a theme has no palette system.
  assert.equal(schemeOf("system"), "light", "the choice system did not take the palette of the reported appearance");
  const theme = THEMES.find((item) => item.name === value("theme"));
  assert.deepEqual(currentGroupLook(1), groupLook(theme.light, 1, { seam: value("gap") === 0, fade: Number(declaration.chrome["group-fill-fade"]) }),
    "the group look of the mode system is not the look of the light palette");
  wire.deliverNotice({ event: "appearance", payload: { mode: "dark" } });
  assert.equal(effectiveMode(), "dark", "the system mode did not take the published dark appearance");
  set({ mode: "dark" }, "common", "test-system-mode");
  await flushSettings();
  assert.equal(effectiveMode(), "dark");
  wire.deliverNotice({ event: "appearance", payload: { mode: "light" } });
  assert.equal(effectiveMode(), "dark", "a published appearance changed a stored dark mode");
  await wire.finish();
});

test("the palette mode of a mode choice is the choice itself, and an unknown choice is refused with its name", () => {
  assert.equal(schemeOf("dark"), "dark");
  assert.equal(schemeOf("light"), "light");
  assert.throws(() => schemeOf("dim"), /unknown mode: dim/);
});
