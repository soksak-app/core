// The page of an installed plugin follows the plugin page of the settings design (pluginInfoC, docs/spec/settings.md#plugin-page): the page
// head holds the back link, the name and the description once; the box below it holds the row enable with the meta line and the switch,
// and the row remove with its description and a small danger button. The plugin name and description are not drawn again in the box.
import assert from "node:assert/strict";
import test from "node:test";
import { openSettingsTab, startSettingsTab } from "./support/settings-tab-window.mjs";

const FIXTURE = {
  id: "fixture", name: "Fixture", description: "Fixture card.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/page.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
  settings: [{ id: "main", label: "Main", description: "Sample page.", sections: [{ id: "s", label: "S", items: [
    { component: "Segmented", label: "모양", key: "shape", values: [{ value: "block", label: "block" }, { value: "underline", label: "underline" }, { value: "beam", label: "beam" }], default: "block" },
    { component: "Number", label: "열", key: "columns", min: 20, max: 400, default: 80 },
    { component: "Text", label: "글꼴", key: "family", kind: "text", maxLength: 40, default: "Menlo" },
    { component: "Text", label: "홈 주소", key: "home", kind: "address", default: "" },
  ] }] }],
};

const ctx = await startSettingsTab(null, {
  wireCase: "settings-plugin-page-head",
  setup: async (settings) => {
    const { installEnvironment } = await import("../environment.js");
    const surface = FIXTURE.surface;
    const result = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "fixture", title: "Fixture" }] } } },
      sidebars: { sets: [{ id: "set-1", title: "탐색기", sections: [], layout: "list" }], links: [] },
    }, { plugins: [{ id: "fixture", package: "@fixture/fixture", version: "1.0.0", folder: "/installed/plugin", manifest: { ...FIXTURE, surface } }] });
    if (result.length > 0) throw new Error(`fixture refused: ${result.join(", ")}`);
  },
});


await openSettingsTab(ctx);

test("the plugin page draws the name and the description once, in its head", async () => {
  await ctx.run("core.settings-tab.plugin", { plugin: "fixture" });
  const tab = document.getElementById("settingsTab");
  // The menu names each installed plugin too, outside the page (docs/spec/settings.md#menu).
  const inPage = (el) => el.closest('[data-expose="core.settings-tab.plugin-item"]') === null;
  const count = (text) => [...tab.querySelectorAll("*")].filter((el) => el.children.length === 0 && el.textContent === text && inPage(el)).length;
  // Before installation the card row also names the plugin, as the design's pluginPreviewC draws it (docs/spec/settings.md#plugin-page).
  const preview = tab.querySelector('.set-plugin-preview[data-row="install"] .set-row__name')?.textContent === "Fixture" ? 1 : 0;
  assert.equal(count("Fixture"), 1 + preview, "the plugin name is drawn more than once outside the card row");
  assert.equal(count("Fixture card."), 1, "the plugin description is drawn more than once");
  assert.equal(tab.querySelector('[data-expose="core.settings-tab.plugins.about"]')?.closest(".set-head")?.tagName, "HEADER");
});

test("the info card of an installed plugin holds the rows 사용 and 제거 in one box", async () => {
  const { infoCard } = await import("../settings-plugins.js");
  const item = { id: "fixture", name: "Fixture", description: "Fixture card.", state: "loaded", installed: { version: "1.0.0", enabled: true },
    latest: "1.0.0", incompatible: false, composition: null, sidecars: [] };
  const card = infoCard(item, null);
  const box = card.querySelector(":scope > .set-box");
  assert.ok(box, "the info rows stand in no box");
  const rows = [...box.querySelectorAll(":scope > .set-row")];
  assert.deepEqual(rows.map((el) => el.querySelector(".set-row__name")?.textContent), ["사용", "제거"]);
  assert.equal(card.textContent.includes("Fixture card."), false, "the card draws the description again");
  const [, removal] = rows;
  assert.equal(removal.querySelector(".set-row__desc")?.textContent, "설정 값은 남겨 두고, 다시 설치하면 이어서 쓴다.");
  const remove = removal.querySelector('[data-expose="core.settings-tab.delete"]');
  assert.ok(remove, "the row 제거 has no button");
  assert.equal(remove.textContent, "제거…");
  assert.equal(remove.dataset.variant, "danger");
  // The generated button (controlsButton) states its small size as data-size sm.
  assert.equal(remove.dataset.size, "sm", "the button 제거… is not the small button of the design");
  assert.ok(remove.closest(".set-row__control"), "the button 제거… is not in the control column");
});

test("every switch of the settings tab is the one Toggle of the component set", async () => {
  const { infoCard } = await import("../settings-plugins.js");
  const item = { id: "fixture", name: "Fixture", description: "Fixture card.", state: "loaded", installed: { version: "1.0.0", enabled: true },
    latest: "1.0.0", incompatible: false, composition: null, sidecars: [] };
  const use = infoCard(item, null).querySelector('[data-expose="core.settings-tab.plugins.switch"]');
  assert.ok(use, "the row 사용 has no switch");
  // The design draws one switch, .c-toggle, in the accent; the plugin switch is that switch, the same as a declared Toggle.
  assert.deepEqual([use.tagName, use.className, use.getAttribute("role"), use.getAttribute("aria-checked")], ["BUTTON", "set-toggle", "switch", "true"]);
  for (const page of ["look", "workspace", "behavior", "diag"]) {
    await ctx.run("core.settings-tab.nav", { page });
    const old = document.querySelectorAll("#settingsTab .set-switch, #settingsTab input[type=checkbox]");
    assert.equal(old.length, 0, `the page ${page} draws ${old.length} switches that are not the Toggle of the component set`);
  }
});

// The back link is the design link .vs-link.bl-back: the icon settings-left and the text, in the accent color (the declared rail) at set-text-sm, with
// set-back-pad-y above and below, the step u-4 between the icon and the text and set-back-space below it, and no border or fill
// (docs/design/settings-projects-plugins.html; docs/spec/settings.md#plugin-page).
test("the back link is the design link with the left icon in the accent color", async () => {
  await ctx.run("core.settings-tab.plugin", { plugin: "fixture" });
  const back = document.querySelector('#settingsTab [data-expose="core.settings-tab.back"]');
  assert.ok(back, "the plugin page draws the back link");
  assert.ok(back.classList.contains("set-back"), `the back link has the classes ${back.className}`);
  assert.equal(back.querySelector("svg path")?.getAttribute("d"), "M10 4l-4 4 4 4", "the back link draws the icon settings-left");
  assert.equal(back.textContent, "설치된 플러그인");
  const { readFileSync } = await import("node:fs");
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  // The rules are the generated block of settingsBackLink, whose gap is the step u-4 of the scale.
  const rule = css.match(/\nbutton\.set-back\{([^}]*)\}/)?.[1] ?? "";
  for (const declaration of ["color:var(--rail)", "padding:var(--set-back-pad-y) 0", "gap:var(--u-4)", "margin:0 0 var(--set-back-space)", "border:0",
    "background:none"]) {
    assert.ok(rule.includes(declaration), `.set-back declares ${declaration}`);
  }
  assert.match(css, /\n\.set-back__label\{font-family:var\(--ui-font\);font-size:var\(--set-text-sm\)/);
});
