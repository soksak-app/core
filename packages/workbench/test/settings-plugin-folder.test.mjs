// A Folder of a plugin page shows the stored path of its key and the button Browse, which runs the item command with the stored key and
// the scope; the store keeps an absolute path or a path that starts with ~/ (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-folder",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "probe", title: "시험" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [
      { id: "probe", package: "@fixture/probe", version: "1.0.0", folder: "/installed/plugin", manifest: {
        id: "probe", name: "시험", description: "폴더 시험.", maker: "soksak fixtures", mark: "p", icon: "<path/>", surface: SURFACE,
        exposes: { status: [], element: [], commands: [{ name: "probe.choose", description: "Chooses a folder.",
          params: { type: "object", properties: { key: { type: "string" }, scope: { type: "string" } } }, result: { type: "null" } }] },
        settings: [{ id: "main", label: "기본", description: "시험 페이지.", sections: [{ id: "data", label: "폴더", items: [
          { component: "Folder", label: "작업 폴더", key: "work", default: "~/Work", command: "probe.choose" },
        ] }] }],
      } },
    ] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});

// The state module of the plugin runs probe.choose and keeps the params of each run.
const runs = [];
ctx.registry.plugin("probe").command("probe.choose", (params) => { runs.push(params); return null; });
const folderRow = () => document.querySelector('.set-row[data-component="Folder"]');

test("a Folder of a plugin page shows its stored path and its button runs its command with the stored key and the scope", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "probe" });
  assert.ok(folderRow(), "the plugin page has no Folder row");
  assert.equal(folderRow().querySelector(".set-path")?.textContent, "~/Work");
  const choose = folderRow().querySelector('[data-expose="core.settings-tab.choose-folder"]');
  assert.equal(choose?.dataset.key, "probe.work");
  choose.click();
  await ctx.registry.idle();
  assert.deepEqual(runs, [{ key: "probe.work", scope: "common" }]);
  // A stored folder, as the dialog of the command stores it, is the shown path.
  await ctx.run("core.settings.change", { key: "probe.work", value: "/chosen", scope: "common" });
  assert.equal(folderRow().querySelector(".set-path")?.textContent, "/chosen");
});

test("a Folder of a plugin page refuses a value outside its form", async () => {
  for (const value of ["relative/path", "", 7, `/${"a".repeat(2048)}`]) {
    await assert.rejects(ctx.run("core.settings.change", { key: "probe.work", value, scope: "common" }),
      /Invalid setting probe\.work: folder value must be an absolute path or a path that starts with ~\//, `the folder ${JSON.stringify(value).slice(0, 20)}`);
  }
  await ctx.run("core.settings.change", { key: "probe.work", value: "~/Other", scope: "common" });
});
