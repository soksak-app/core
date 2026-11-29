// Set editing and layout value settings in the settings tab (docs/spec/settings.md).
import test from "node:test";
import { connectSettingsWithAppearance } from "./support/settings-connect.mjs";
import assert from "node:assert/strict";
import { changeRow, chooseLink, createSet, deleteSet, resolveSidebar, updateSet } from "../sidebar-sets.js";
import { matchPlugins } from "../plugin-search.js";
import { selectPageWire } from "@soksak/runtime";
import { LAYOUT_RANGES, defaults, set, setPluginSettings, setSidebarDefaults, THEMES } from "../settings.js";

const sets = [
  { id: "set-1", title: "탐색기", sections: ["alpha.one"], layout: "list" },
  { id: "set-3", title: "셸", sections: ["beta.one"], layout: "tabs" },
];
const links = [
  { place: "left", plugin: null, set: "set-1" },
  { place: "card-left", plugin: "beta", set: "set-3" },
];

function relativeLuminance(hex) {
  const channels = [1, 3, 5].map((offset) => Number.parseInt(hex.slice(offset, offset + 2), 16) / 255)
    .map((value) => value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
  return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
}

test("every theme rail has measurable selection contrast against its card", () => {
  for (const theme of THEMES) {
    for (const mode of ["dark", "light"]) {
      const colors = theme[mode];
      const card = relativeLuminance(colors.card);
      const rail = relativeLuminance(colors.rail);
      const ratio = (Math.max(card, rail) + 0.05) / (Math.min(card, rail) + 0.05);
      assert.ok(ratio >= 2.4, `${theme.name}/${mode} selection ratio ${ratio.toFixed(2)} is below 2.4`);
    }
  }
});

test("the compositing test values are not settings", () => {
  assert.equal(Object.hasOwn(defaults, "latency"), false);
  assert.equal(Object.hasOwn(defaults, "skew"), false);
});

test("the layout values are settings with the former constants as defaults", () => {
  assert.equal(defaults.sidebarMinWidth, 120);
  assert.equal(defaults.sidebarMaxWidth, 480);
  assert.equal(defaults.sidebarWidth, 190);
  assert.equal(Object.hasOwn(defaults, "railWidth"), false, "the rail starts at sidebarWidth");
  // Each value has the range of its own slider in the declared settings page (docs/spec/settings.md#layout-values).
  assert.deepEqual(LAYOUT_RANGES, { sidebarMinWidth: [80, 400], sidebarMaxWidth: [200, 800], sidebarWidth: [80, 800] });
});

test("a layout value outside its own range is rejected before anything changes", () => {
  assert.throws(() => set({ sidebarMinWidth: 8 }, "common", "test"), /sidebarMinWidth/);
  assert.throws(() => set({ sidebarWidth: 70 }, "common", "test"), /Invalid setting sidebarWidth: 70 is not an integer from 80 to 800/);
  assert.throws(() => set({ railWidth: 190 }, "common", "test"), /Unknown setting: railWidth/);
  assert.throws(() => set({ sidebarWidth: 1.5 }, "common", "test"), /sidebarWidth/);
});

test("a relation between valid layout values is accepted, so the group can show its line", async (t) => {
  // The change applies the value to the document root and the store, which this test provides (see the menu-language test).
  const realDocument = globalThis.document;
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } } };
  const memory = { common: {}, projects: [] };
  try {
    const { connectSettings, set: change, value } = await import("../settings.js?test=layout-relation");
    await connectSettingsWithAppearance(t, connectSettings, {
      snapshot: async () => structuredClone(memory),
      settings: async (id, values) => {
        assert.equal(id, null, "common settings carry no project id");
        memory.common = { ...memory.common, ...values };
      },
      onChange: () => () => {},
    });
    await change({ sidebarMinWidth: 200 }, "common", "test");
    assert.equal(value("sidebarMinWidth"), 200);
  } finally {
    globalThis.document = realDocument;
  }
});

test("the menu language follows the setting, the supported system tag, or the default", async (t) => {
  // Applying a set writes the value to the document root and to the store. The test context has no document and no store, so
  // the test provides a minimal root and a memory store. With a query string, only this test uses its own copy of the module,
  // so it does not contaminate the module state of other tests (whether the store is connected).
  const realDocument = globalThis.document;
  globalThis.document = { documentElement: { dataset: {}, style: { setProperty() {} } } };
  const memory = { common: {}, projects: [] };
  try {
    const { MENU_LANGUAGES, connectSettings, menuLanguage, set: change, value } = await import("../settings.js?test=menu-language");
    await connectSettingsWithAppearance(t, connectSettings, {
      snapshot: async () => structuredClone(memory),
      settings: async (id, values) => {
        assert.equal(id, null, "common settings carry no project id");
        memory.common = { ...memory.common, ...values };
      },
      onChange: () => () => {},
    });
    assert.equal(value("language"), "auto");
    assert.deepEqual(MENU_LANGUAGES.map(({ id }) => id), ["ko", "en", "ja"]);
    // auto looks up the primary tag of the system language in the table. Regardless of the system language of the test context,
    // a tag in the table is kept as it is, and a tag not in the table falls back to the default language.
    assert.ok(["ko", "en", "ja"].includes(menuLanguage()), `auto resolves to a declared language: ${menuLanguage()}`);
    await change({ language: "ko" }, "common", "test");
    assert.equal(menuLanguage(), "ko");
    await change({ language: "en" }, "common", "test");
    assert.equal(menuLanguage(), "en");
    // A choice of the declaration is a menu language, so the menu follows it (the menu of ja is the Japanese column of the table).
    await change({ language: "ja" }, "common", "test");
    assert.equal(menuLanguage(), "ja");
    assert.throws(() => change({ language: "fr" }, "common", "test"), /Invalid setting language/);
    await change({ language: "auto" }, "common", "test");
    assert.equal(memory.common.language, "auto");
  } finally {
    globalThis.document = realDocument;
  }
});

test("a created set takes the smallest unused number, the list layout, and no sections", () => {
  const next = createSet(sets);
  assert.deepEqual(next.at(-1), { id: "set-2", title: "새 세트", sections: [], layout: "list" });
  assert.deepEqual(next.slice(0, 2), sets);
});

test("an update changes the title or the layout only", () => {
  let next = updateSet(sets, "set-1", { title: "파일" });
  assert.equal(next[0].title, "파일");
  next = updateSet(next, "set-1", { layout: "tabs" });
  assert.equal(next[0].layout, "tabs");
  assert.deepEqual(sets[0], { id: "set-1", title: "탐색기", sections: ["alpha.one"], layout: "list" }, "the update must not change the given list");
  assert.throws(() => updateSet(sets, "set-1", { layout: "grid" }), /layout/);
  assert.throws(() => updateSet(sets, "set-1", { title: "" }), /title/);
  assert.throws(() => updateSet(sets, "set-1", { title: "가".repeat(41) }), /title/);
  assert.throws(() => updateSet(sets, "set-9", { title: "x" }), /set-9/);
  assert.throws(() => updateSet(sets, "set-1", { sections: ["alpha.two"] }), /unknown field sections/);
});

test("section rows add the named section and remove one, without repeating a section", () => {
  const registered = ["alpha.one", "alpha.two", "beta.one"];
  const start = [{ id: "set-1", title: "묶음", sections: ["alpha.one", "beta.one"], layout: "list" }];
  const rows = (list) => list[0].sections;
  assert.deepEqual(rows(changeRow(start, "set-1", { action: "remove", index: 0 }, registered)), ["beta.one"]);
  assert.deepEqual(rows(changeRow(start, "set-1", { action: "add", section: "alpha.two" }, registered)), ["alpha.one", "beta.one", "alpha.two"]);
  assert.deepEqual(rows(start), ["alpha.one", "beta.one"], "a row change must not change the given list");
  assert.throws(() => changeRow(start, "set-1", { action: "add", section: "beta.one" }, registered), /section beta.one is already in set set-1/);
  assert.throws(() => changeRow(start, "set-1", { action: "add", section: "gamma.one" }, registered), /unknown section gamma.one/);
  assert.throws(() => changeRow(start, "set-1", { action: "remove", index: 5 }, registered), /set set-1 has no row 5/);
  for (const action of ["choose", "up", "down", "jump"]) {
    assert.throws(() => changeRow(start, "set-1", { action, index: 0, section: "alpha.two" }, registered), new RegExp(`unknown row action ${action}`));
  }
});

test("the plugin search matches id, name, or description without letter case", () => {
  const units = [
    { id: "alpha", name: "셸", description: "명령을 실행하는 셸." },
    { id: "beta", name: "브라우저", description: "Web pages in a document region." },
  ];
  assert.deepEqual(matchPlugins(units, "").map((u) => u.id), ["alpha", "beta"]);
  assert.deepEqual(matchPlugins(units, "ALP").map((u) => u.id), ["alpha"]);
  assert.deepEqual(matchPlugins(units, "브라우").map((u) => u.id), ["beta"]);
  assert.deepEqual(matchPlugins(units, "web").map((u) => u.id), ["beta"]);
  assert.deepEqual(matchPlugins(units, "없음"), []);
});

test("deleting a set removes its links in the same change", () => {
  const next = deleteSet(sets, links, "set-3");
  assert.deepEqual(next.sets.map((s) => s.id), ["set-1"]);
  assert.deepEqual(next.links, [links[0]]);
  assert.throws(() => deleteSet(sets, links, "set-9"), /set-9/);
});

test("a stored set or link that breaks the sidebars rules is rejected before anything changes", () => {
  setPluginSettings([{ id: "alpha", surface: {}, sections: [{ id: "alpha.one", name: "하나", module: "ui/one.js" }] },
    { id: "gamma", sections: [{ id: "gamma.one", name: "감마", module: "ui/one.js" }] }]);
  setSidebarDefaults({ sets: [{ id: "set-1", title: "묶음", sections: ["alpha.one"], layout: "list" }], links: [] });
  const stored = (change) => { const value = structuredClone(defaults.sets); change(value); return value; };
  assert.throws(() => set({ sets: stored((v) => { v[0].sections = ["alpha.gone"]; }) }, "common", "test"),
    /settings: set set-1 names unknown section alpha.gone/);
  assert.throws(() => set({ sets: stored((v) => { v[0].layout = "grid"; }) }, "common", "test"), /layout must be list or tabs/);
  assert.throws(() => set({ sets: stored((v) => { v[0].title = ""; }) }, "common", "test"), /title must be 1 to 40/);
  assert.throws(() => set({ links: [{ place: "left", plugin: null, set: "set-9" }] }, "common", "test"), /known set/);
  // Rename (V5-116-1): the old rail place is rejected as an unknown place.
  assert.throws(() => set({ links: [{ place: "rail", plugin: "alpha", set: "set-1" }] }, "common", "test"), /requires a place/);
  assert.throws(() => set({ links: [{ place: "card-left", plugin: "gamma", set: "set-1" }] }, "common", "test"), /plugin gamma without a surface/);
});

test("window and card choices are independent without inherited focus selection", () => {
  const sets = [{ id: "set-a", title: "A", sections: [], layout: "list" }];
  let links = chooseLink([], "right", null, "set-a");
  links = chooseLink(links,"window-right","alpha","set-a");
  assert.equal(resolveSidebar(links,sets,"right",null).id,"set-a");
  assert.equal(resolveSidebar(links,sets,"window-right","alpha").id,"set-a");
  assert.equal(resolveSidebar(links,sets,"window-right","beta"),null);
  links = chooseLink(links,"window-right","alpha","off");
  assert.equal(resolveSidebar(links,sets,"right",null).id,"set-a");
  assert.equal(resolveSidebar(links,sets,"window-right","alpha"),null);
  assert.throws(()=>chooseLink(links,"right","alpha","set-a"),/invalid plugin/);
  assert.throws(()=>chooseLink(links,"window-right","alpha","inherit"),/inherit/);
  assert.deepEqual(chooseLink(chooseLink([],"card-left","alpha","set-a"),"card-left","alpha","off"),[]);
  // Every side of the window takes a general choice and a plugin window choice (docs/spec/external-sidebars.md).
  for (const side of ["top", "bottom"]) {
    assert.deepEqual(chooseLink([], side, null, "set-a"), [{ place: side, plugin: null, set: "set-a" }]);
    assert.deepEqual(chooseLink([], `window-${side}`, "alpha", "set-a"), [{ place: `window-${side}`, plugin: "alpha", set: "set-a" }]);
    assert.throws(() => chooseLink([], side, "alpha", "set-a"), /invalid plugin/);
  }
});

test("the obsolete sidebar positioning setting is absent and rejected",()=>{
  assert.equal(Object.hasOwn(defaults,"cardSidebar"),false);
  assert.throws(()=>set({cardSidebar:"inset"}, "common", "test"),/Unknown setting: cardSidebar/);
});
