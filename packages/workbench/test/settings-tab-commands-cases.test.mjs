// The shared cases of the commands of the settings tab and of the sidebar choices (docs/spec/cases/settings-tab-commands.json):
// core.settings-tab.browse and core.settings-tab.search keep the choices of the tab and refuse a request with the code and the text of
// docs/spec/settings.md#browse, core.settings.link stores the links of the scope and refuses with the texts of
// docs/spec/settings.md#sidebar-choices, and a change shows the undo toast only while the tab is open in front
// (docs/spec/settings.md#saving-and-undo), and the commands of the tab need the open tab (docs/spec/settings.md#opening-and-closing).
// The workbenches of the mygo and the gpuikit hosts run the same cases.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/settings-tab-commands.json", import.meta.url), "utf8"));

const SURFACE = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
const ctx = await startSettingsTab(null, {
  wireCase: "settings-tab-commands-cases",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "acme", title: "Acme" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [{ id: "acme", package: "@fixture/acme", version: "1.0.0", folder: "/installed/plugin", manifest: {
      id: "acme", name: "Acme", description: "Acme card.", maker: "soksak fixtures", mark: "a", icon: "<path/>", surface: SURFACE,
    } }] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
    return { common: { sets: structuredClone(cases.sets), links: [], dim: false } };
  },
});
// The window of the tab has no plane, so the switch of the projects shows the project home without a layout to keep: core.projects.browse
// then brings the home to the front, as the window does, and the settings tab stays open behind it. The address of the home is written
// to the history of the document of the window.
globalThis.history = window.history;
(await import("../projects.js")).onSwitch({
  check: () => {}, save: () => null, load: () => {}, update: () => {},
  retain: async () => {}, presented: async () => {}, empty: async () => {}, settleTabs: async () => true,
});

/** Runs name with params and returns null, or the code and the message of its refusal. */
async function refusal(name, params) {
  try {
    await ctx.run(name, params);
    return null;
  } catch (error) {
    return { code: error.code, message: error.message };
  }
}

/** The choices of Browse that the status core.settings-tab reports, without the count of the shown rows. */
async function choices() {
  const { shown: _shown, ...browse } = (await ctx.status("core.settings-tab")).browse;
  return browse;
}

// contract: settings-tab.browse.keeps-the-choices
test("each shared browse and search case keeps the choices of the tab or is refused with its code and text", async () => {
  await openSettingsTab(ctx);
  for (const item of cases.browse) {
    const before = await choices();
    assert.deepEqual(await refusal("core.settings-tab.browse", item.params), item.error, item.name);
    const status = await ctx.status("core.settings-tab");
    assert.equal(status.page, "browse", item.name);
    assert.deepEqual(await choices(), item.error === null ? item.browse : before, item.name);
  }
  for (const item of cases.search) {
    const before = (await ctx.status("core.settings-tab")).query;
    assert.deepEqual(await refusal("core.settings-tab.search", item.params), item.error, item.name);
    assert.equal((await ctx.status("core.settings-tab")).query, item.error === null ? item.query : before, item.name);
  }
});

// contract: settings.link.refusals
test("each shared link case stores the common links or is refused with its code and text", async () => {
  await openSettingsTab(ctx);
  for (const item of cases.link) {
    const before = (await ctx.status("core.settings")).common.links;
    assert.deepEqual(await refusal("core.settings.link", { ...item.params, scope: "common" }), item.error, item.name);
    assert.deepEqual((await ctx.status("core.settings")).common.links, item.error === null ? item.links : before, item.name);
  }
});

// contract: settings-tab.undo.only-in-front
test("each shared undo case shows the toast of a change only while the tab is open in front", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings.close");
  for (const item of cases.undo) {
    if (item.tab === "closed") await ctx.run("core.settings.close");
    if (item.tab !== "closed") await ctx.run("core.settings.open");
    if (item.tab === "behind") await ctx.run("core.projects.browse");
    await ctx.run("core.settings.change", { key: "dim", value: item.value, scope: "common" });
    await ctx.run("core.settings.open");
    assert.deepEqual((await ctx.status("core.settings-tab")).undo, item.undo, item.name);
  }
});

// contract: settings-tab.commands.need-the-tab
test("each shared closed case refuses the command of a closed settings tab and keeps the status null", async () => {
  await ctx.run("core.settings.close");
  for (const item of cases.closed) {
    assert.deepEqual(await refusal(item.command, item.params), item.error, item.name);
    assert.equal(await ctx.status("core.settings-tab"), null, item.name);
  }
});

// contract: settings-tab.status.reports-the-tab-behind
test("each shared behind case runs the command of the tab behind the project home and the status reports its result", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.projects.browse");
  for (const item of cases.behind) {
    await ctx.run(item.command, item.params);
    const status = await ctx.status("core.settings-tab");
    assert.notEqual(status, null, item.name);
    assert.deepEqual(status[item.member], item.value, item.name);
  }
});

// contract: settings-tab.undo.follows-the-shown-values
test("each shared toasts case shows the toast of a change by any command while the tab is in front", async () => {
  await ctx.run("core.settings.close");
  await ctx.run("core.settings.set", { patch: { dim: false, top: false }, scope: "common" });
  await openSettingsTab(ctx);
  for (const item of cases.toasts) {
    await ctx.run(item.command, item.params);
    assert.deepEqual((await ctx.status("core.settings-tab")).undo, item.undo, item.name);
  }
});
