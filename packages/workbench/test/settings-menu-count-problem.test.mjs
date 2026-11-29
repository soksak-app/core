// The count of the menu item nav:installed follows the rule of the settings design (settings-36, the installed item of the menu): a warn badge
// with the problem title when a plugin has a problem, else an acc badge with the update title when a plugin has an update, else the plain count
// (docs/spec/settings.md#menu). The host calls are answered by the page-wire case library-plugins-dependency: the registry version of db names lone,
// which is available and not installed, so db has a missing dependency.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
import { appUpdateState, installDb, needingLone, pluginsStateSequence, sidecarsOutdated } from "./support/plugin-catalog.mjs";

const wire = selectPageWire("library-plugins-dependency");
// The install and the plugin states of the catalog module, whose registry version of db names lone (support/plugin-catalog.mjs).
wire.declareReply("pluginsRun:install", installDb);
wire.declareReply("pluginsState", pluginsStateSequence.map(needingLone));
wire.declareReply("sidecarsOutdated", sidecarsOutdated);
wire.declareReply("appUpdateState", appUpdateState);
const { startSettingsTab, openSettingsTab } = await import("./support/settings-tab-window.mjs");
// The loaded plugin db requires lone, which the state lists as available and not installed: a missing dependency.
const ctx = await startSettingsTab(null, {
  connect: false,
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const surface = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "db", title: "디비" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [{ id: "db", package: "@fixture/db", version: "2.0.0", folder: "/installed/plugin", manifest: {
      id: "db", name: "디비", description: "디비 표면.", maker: "soksak fixtures", mark: "d", icon: "<path/>", surface } }] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});
const { pluginOperations, appUpdate } = await import("../installed-plugins.js");
const installing = pluginOperations.run("install", "db");
wire.release();
await installing;
await pluginOperations.refreshOutdated();
await appUpdate.refresh();
await pluginOperations.refresh();

test("the item 설치됨 shows the warn badge 문제 <n> while a plugin has a missing dependency, before the updates", async () => {
  await openSettingsTab(ctx);
  const item = document.querySelector('#settingsTab [data-key="nav:installed"]');
  const count = item.querySelector(".set-badge, .set-count");
  assert.deepEqual([count?.className, count?.dataset.tone, count?.textContent, count?.title], ["set-badge", "warn", "1", "문제 1"]);
});
