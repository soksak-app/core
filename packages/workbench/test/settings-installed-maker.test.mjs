// The meta line of an installed plugin row ends with its maker when the maker is not soksak (docs/spec/settings.md#installed).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

await startSettingsTab(null, { start: "settings-start",  connect: false });
const { pluginRow } = await import("../settings-plugins.js");

const row = (maker) => ({
  id: "tty", name: "터미널", package: "@x/tty", description: "터미널 표면.", state: "loaded", maker, categories: [], updated: "2026-11-01",
  installed: { version: "1.2.0", enabled: true }, latest: "1.2.0", incompatible: false, sidecars: [], dependencies: [],
});

test("the meta line of an installed plugin ends with its maker when the maker is not soksak", () => {
  const meta = pluginRow(row("community")).querySelector(".set-plugin-meta")?.textContent;
  assert.equal(meta, "@x/tty · v1.2.0 · community", `the meta line is ${meta}`);
});

test("the meta line of an installed plugin of soksak shows no maker", () => {
  const meta = pluginRow(row("soksak")).querySelector(".set-plugin-meta")?.textContent;
  assert.equal(meta, "@x/tty · v1.2.0", `the meta line is ${meta}`);
});
