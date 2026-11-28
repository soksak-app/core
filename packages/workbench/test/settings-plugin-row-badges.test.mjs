// The badges of a plugin row of the installed page follow its state: a row in the state reload shows the badge Applies on window reload,
// and a row whose installed version is newer than the published one shows the badge Development build (docs/spec/settings.md#plugins).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

await startSettingsTab(null, { connect: false });
const { pluginRow } = await import("../settings-plugins.js");

const row = (overrides) => ({
  id: "cue", name: "큐", description: "소리 큐.", state: "loaded", installed: { version: "1.0.0", enabled: true },
  latest: null, incompatible: false, composition: null, sidecars: [], ...overrides,
});
// The declared commands of the InstalledList item, by position (workbench.json): install, update, enable, disable, open, browse.
const commands = ["core.plugins.install", "core.plugins.update", "core.plugins.enable", "core.plugins.disable", "core.settings-tab.plugin", "core.settings-tab.nav"];
const badgesOf = (el) => [...el.querySelectorAll(".set-badge")].map((badge) => badge.textContent);

test("a row in the state reload shows the badge 창을 다시 불러오면 적용 and not the badge 필요한 플러그인 없음", () => {
  const badges = badgesOf(pluginRow(row({ state: "reload" }), commands));
  assert.ok(badges.includes("창을 다시 불러오면 적용"), `the badges are ${JSON.stringify(badges)}`);
  assert.ok(!badges.includes("필요한 플러그인 없음"), "a reload row shows the requires badge");
});

test("a row in the state requires shows the badge 필요한 플러그인 없음 and not the badge 창을 다시 불러오면 적용", () => {
  const badges = badgesOf(pluginRow(row({ state: "requires" }), commands));
  assert.ok(badges.includes("필요한 플러그인 없음"), `the badges are ${JSON.stringify(badges)}`);
  assert.ok(!badges.includes("창을 다시 불러오면 적용"), "a requires row shows the reload badge");
});

test("a row whose installed version is newer than the published one shows the badge 개발 빌드", () => {
  const badges = badgesOf(pluginRow(row({ installed: { version: "2.0.0", enabled: true }, latest: "1.0.0" }), commands));
  assert.ok(badges.includes("개발 빌드"), `the badges are ${JSON.stringify(badges)}`);
});
