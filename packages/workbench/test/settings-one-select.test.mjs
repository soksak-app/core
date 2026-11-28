// Every select of the settings tab is the Select of the component set, which the design draws as UI.select: a choice of four or
// more values, the set of a side link, the sort of Browse and the kind of a new account. No page draws a native select element
// (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, {
  wireCase: "settings-one-select",
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const surface = { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } };
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "alpha", title: "알파" }] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [{ id: "alpha", package: "@fixture/alpha", version: "1.0.0", folder: "/installed/plugin", manifest: { id: "alpha", name: "알파", description: "알파 표면.", maker: "soksak fixtures", mark: "a", icon: "<path/>", surface } }] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
    return { common: { top: true, mode: "dark", sets: [{ id: "set-1", title: "탐색기", sections: [], layout: "list" }] }, projects: [] };
  },
});
const { PAGES } = await import("../settings-rows.js");

const tab = () => document.querySelector("#settingsTab");
const designSelect = (expose) => {
  const boxes = [...tab().querySelectorAll(`[data-expose="${expose}"]`)];
  assert.ok(boxes.length > 0, `the page draws no ${expose}`);
  for (const box of boxes) assert.ok(box.matches("button.set-select"), `${expose} is not the Select of the component set: ${box.tagName}`);
  return boxes;
};

test("no core settings page draws a native select element", async () => {
  await openSettingsTab(ctx);
  for (const page of PAGES) {
    await ctx.run("core.settings-tab.nav", { page: page.id });
    assert.equal(tab().querySelector("select"), null, `the page ${page.id} draws a native select`);
  }
});

test("a choice of four or more values is the Select of the component set", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "behavior" });
  assert.equal(tab().querySelector("select"), null, "the page behavior draws a native select");
  // The segments of a choice of two or three values carry the same element name, so the box is found by its key.
  const box = tab().querySelector('[data-expose="core.settings-tab.choice"][data-set="language"]');
  assert.ok(box?.matches("button.set-select"), `the language choice is not the Select of the component set: ${box?.tagName}`);
  assert.deepEqual(JSON.parse(box.dataset.options), ["auto", "ko", "en", "ja"]);
});

test("the set select of a side link is the Select of the component set", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  assert.equal(tab().querySelector("select"), null, "the plugin page draws a native select");
  const boxes = designSelect("core.settings-tab.link");
  assert.deepEqual(JSON.parse(boxes[0].dataset.options), ["off", "set-1"]);
});

test("the sort of Browse is the Select of the component set", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "browse" });
  assert.equal(tab().querySelector("select"), null, "Browse draws a native select");
  const [box] = designSelect("core.settings-tab.browse-sort");
  assert.deepEqual(JSON.parse(box.dataset.options), ["installs", "updated", "name"]);
  assert.equal(box.value, "installs");
});
