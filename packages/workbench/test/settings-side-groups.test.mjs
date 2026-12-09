// The window sidebar and card sidebar groups of a plugin page: each group holds one card with the four rows of its list, and the focus note of a window side that is hidden in the workspace
// (docs/spec/settings.md#plugin-page).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";
import { CHROME } from "../chrome-metrics.js";

const ctx = await startSettingsTab(null, {
  wireCase: "settings-side-groups",
  setup: async (settings) => {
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

const WINDOW_DESCRIPTION = "이 플러그인의 탭이 포커스 카드의 활성 탭인 동안 쓰는 창 사이드바. 세트를 고른 변만 바뀌고, 위에 있는 줄부터 자리를 잡는다.";
const CARD_DESCRIPTION = "카드 안쪽 네 변. 세트를 고른 변만 보이고, 위에 있는 줄부터 자리를 잡는다. 순서는 이 플러그인의 카드에만 적용된다.";

const groupNamed = (name) => [...document.querySelectorAll("section")].find((section) => section.querySelector(":scope > .set-group__name")?.textContent === name);

// The rule block of a selector in the stylesheet, as its declarations without spaces.
const ruleOf = (selector) => {
  const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  const match = new RegExp(`(?:^|\\})\\s*${selector.replace(/[.]/g, "\\.")}\\s*\\{([^}]*)\\}`, "m").exec(css);
  return match === null ? null : match[1].replace(/\s+/g, "");
};

test("each sidebar group of a plugin page holds the four rows of the side list directly in its card, with no box of their own", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  const windows = groupNamed("창 사이드바");
  const cards = groupNamed("카드 사이드바");
  assert.ok(windows && cards, "the page shows the window group and the card group");
  for (const group of [windows, cards]) {
    const list = group.querySelector(":scope > .set-box > ol.set-side-list");
    assert.ok(list, "the side list is the child of the card of the group");
    assert.equal(group.querySelector(".set-order"), null, "the group draws no order box inside the card");
    const rows = [...list.children];
    assert.deepEqual(rows.map((row) => row.className), ["set-side-row", "set-side-row", "set-side-row", "set-side-row"]);
    assert.deepEqual(rows.map((row) => row.querySelector(".set-side__name").textContent), ["왼쪽", "오른쪽", "위", "아래"]);
    assert.equal(rows[0].querySelector(".set-side__n").textContent, "1");
    assert.ok(rows[0].querySelector(":scope > .set-select-w"), "the set select is a cell of the row");
    assert.equal(rows[0].querySelectorAll(":scope > .set-side__buttons > button").length, 2);
  }
});

test("a side list row has the grid, height, padding, separator and text of the design's .sl-r", () => {
  assert.equal(ruleOf(".set-side-list"), "display:flex;flex-direction:column;margin:0;padding:0;list-style:none;width:var(--fill)");
  assert.equal(ruleOf(".set-side-row"), "display:grid;grid-template-columns:var(--set-side-n)var(--set-side-name-w)minmax(0,1fr)var(--set-order-select-w);"
    + "grid-auto-flow:column;grid-auto-columns:auto;column-gap:var(--u-4);align-items:center;box-sizing:border-box;min-height:var(--set-side-row-min-h);"
    + "padding:var(--set-side-pad-y)var(--set-side-pad-end)var(--set-side-pad-y)var(--set-side-pad-start);border-top:var(--bw)solidvar(--rule);");
  assert.equal(ruleOf(".set-side-row:first-child"), "border-top:0;");
  assert.equal(ruleOf(".set-side__n"), "color:var(--muted);font-family:var(--ui-mono-font);font-size:var(--set-text-xs);font-weight:600;");
  assert.equal(ruleOf(".set-side__name"), "font-size:var(--set-text);font-weight:600;");
  assert.deepEqual(["set-side-n", "set-side-name-w", "set-side-row-min-h", "set-side-pad-y", "set-side-pad-end", "set-side-pad-start", "set-order-select-w"].map((name) => CHROME[name]),
    ["18px", "56px", "44px", "6px", "8px", "14px", "200px"]);
});

test("a window side that the workspace hides shows the focus note in its row while the plugin links it", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings.link", { place: "window-right", plugin: "alpha", set: "set-1", scope: "common" });
  await ctx.run("core.settings.change", { key: "right", value: false, scope: "common" });
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  const windows = groupNamed("창 사이드바");
  const note = (side) => windows.querySelector(`.set-side-row[data-key$=":${side}"] .set-side__note`)?.textContent ?? null;
  assert.equal(note("right"), "포커스 동안만 보임", "the hidden side with a linked set shows the note");
  assert.equal(note("left"), null, "a side that the workspace shows has no note");
  await ctx.run("core.settings.link", { place: "window-right", plugin: "alpha", set: "off", scope: "common" });
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  assert.equal(groupNamed("창 사이드바").querySelector('.set-side-row[data-key$=":right"] .set-side__note'), null, "a side the plugin does not link has no note");
});

test("the workspace sidebar group draws its side list in its card, four rows with the set select and the switch of each side", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const workspace = groupNamed("사이드바");
  assert.ok(workspace, "the workspace page shows the sidebar group");
  const card = workspace.querySelector(":scope > .set-box > .set-side-list");
  assert.ok(card, "the sidebar group holds the side list in its card");
  const rows = [...card.querySelectorAll(".set-side-row")];
  assert.deepEqual(rows.map((row) => row.querySelector(".set-side__name").textContent), ["왼쪽", "오른쪽", "위", "아래"]);
  for (const row of rows) {
    assert.equal(row.querySelectorAll('[data-expose="core.settings-tab.link"]').length, 1, "each row has its set select");
    assert.equal(row.querySelectorAll('[data-expose="core.settings-tab.side"]').length, 1, "each row has its switch");
  }
  assert.equal(workspace.querySelector(":scope > .set-box + .set-keys")?.children.length, 4, "the four shortcuts stand under the box");
});

test("a set option of a side select shows the set title as its text and its layout and section count as its hint", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const box = groupNamed("사이드바").querySelector('.set-side-row [data-expose="core.settings-tab.link"]');
  box.click();
  const option = [...box.parentElement.querySelectorAll(".set-opt")].find((item) => item.querySelector(".set-opt__hint"));
  assert.ok(option, "a set option carries a hint");
  assert.equal(option.querySelector(".set-opt__hint").textContent, "목록 · 0");
  assert.equal(option.textContent, "탐색기목록 · 0", "the text is the title alone, the hint stands apart");
  box.click();
});
