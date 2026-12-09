// The segment core.settings-tab.browse-maker of Browse filters the catalog by maker: all shows every plugin, official the plugins whose maker is soksak and
// community the others (docs/spec/settings.md#plugins). The catalog of the fixture holds only soksak plugins, so community shows the empty line.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { pluginsStateBrowse } from "./support/plugin-catalog.mjs";
let startSettingsTab, openSettingsTab;

const wire = selectPageWire("settings-browse-preview-settings-browse-maker-segment");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs"));
wire.declareReply("pluginsState", pluginsStateBrowse);
const { pluginOperations } = await import("../installed-plugins.js");
await pluginOperations.refresh();
const ctx = await startSettingsTab(null, { connect: false });
await openSettingsTab(ctx);
await ctx.run("core.settings-tab.nav", { page: "browse" });

const pane = () => document.querySelector('#settingsTab [data-expose="core.settings-tab.pane"]')?.textContent ?? "";

test("the segment 만든 이 has the choices 모두, 공식 and 커뮤니티", () => {
  const buttons = [...document.querySelectorAll('#settingsTab [data-expose="core.settings-tab.browse-maker"]')];
  assert.ok(buttons.length > 0, "Browse has no segment 만든 이");
  const choices = buttons.map((b) => b.textContent);
  assert.deepEqual(choices, ["모두", "공식", "커뮤니티"], `the choices are ${choices}`);
});

test("커뮤니티 shows the empty line when the catalog holds only soksak plugins", async () => {
  await ctx.run("core.settings-tab.browse", { maker: "community" });
  assert.match(pane(), /맞는 플러그인이 없다\./, "커뮤니티 does not filter the catalog by maker");
  assert.doesNotMatch(pane(), /패드/, "커뮤니티 still shows 패드, whose maker is soksak");
});

test("공식 shows the plugin 패드 whose maker is soksak", async () => {
  await ctx.run("core.settings-tab.browse", { maker: "official" });
  assert.match(pane(), /패드/, "공식 does not show 패드, whose maker is soksak");
});
