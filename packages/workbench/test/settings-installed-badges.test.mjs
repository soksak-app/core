// A plugin row of Installed shows the badge of its state: No plugin required for requires, Applies on window reload for reload, Not loaded
// for refused, and Development build for an installed version newer than the newest published one (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

await startSettingsTab(null, { connect: false });
const { pluginRow } = await import("../settings-plugins.js");
// The commands of the declared InstalledList item of workbench.json, by position: install, update, enable, disable and open.
const ROW_COMMANDS = ["core.plugins.install", "core.plugins.update", "core.plugins.enable", "core.plugins.disable", "core.settings-tab.plugin"];

const row = (state, installed = "1.2.0", latest = "1.2.0") => ({
  id: "tty", name: "터미널", package: "@x/tty", description: "터미널 표면.", state, maker: "soksak", categories: [], updated: "2026-11-01",
  installed: { version: installed, enabled: true }, latest, incompatible: false, sidecars: [], dependencies: [],
});
const texts = (el) => [...el.querySelectorAll(".c-badge, .set-badge, [class*='badge']")].map((badge) => badge.textContent.trim());

for (const [state, text] of [["requires", "필요한 플러그인 없음"], ["reload", "창을 다시 불러오면 적용"], ["refused", "불러오지 못함"]]) {
  test(`a plugin row in the state ${state} shows the badge ${text}`, () => {
    const shown = texts(pluginRow(row(state), ROW_COMMANDS));
    assert.ok(shown.includes(text), `the row in the state ${state} shows the badges ${JSON.stringify(shown)}`);
  });
}

test("a loaded plugin row shows none of the state badges", () => {
  const shown = texts(pluginRow(row("loaded"), ROW_COMMANDS));
  for (const text of ["필요한 플러그인 없음", "창을 다시 불러오면 적용", "불러오지 못함", "개발 빌드"]) assert.ok(!shown.includes(text), `the loaded row shows ${text}`);
});

test("a plugin row whose installed version is newer than the published one shows the badge 개발 빌드", () => {
  const shown = texts(pluginRow(row("loaded", "1.3.0", "1.2.0"), ROW_COMMANDS));
  assert.ok(shown.includes("개발 빌드"), `the row shows the badges ${JSON.stringify(shown)}`);
});
