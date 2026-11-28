// The window sidebar and card sidebar groups of a plugin page: each group holds one card with the four rows of its list, and the focus note of a window side that is hidden in the workspace
// (docs/spec/settings.md#plugin-page).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { startSettingsTab, openSettingsTab } from "./support/settings-tab-window.mjs";
import { CHROME } from "../chrome-metrics.js";

const ctx = await startSettingsTab(null, {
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

test("each sidebar group of a plugin page holds one card of the four rows", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  const windows = groupNamed("창 사이드바");
  const cards = groupNamed("카드 사이드바");
  assert.ok(windows && cards, "the page shows the window group and the card group");
  for (const group of [windows, cards]) {
    const card = group.querySelector(":scope > .set-box > .set-order-block > .set-order");
    assert.ok(card, "the rows sit in one card of the group");
    assert.equal(card.querySelectorAll(".set-order-row").length, 4, "the card holds the four rows of the list");
    assert.equal(card.querySelector(".set-row"), null, "the card holds no inner title row");
  }
});

test("the order select is set-order-select-w wide and the order card has the card border and background of the design", () => {
  assert.match(ruleOf(".set-order-row .select-field"), /width:var\(--set-order-select-w\)/);
  assert.equal(CHROME["set-order-select-w"], "200px");
  assert.match(ruleOf(".set-order"), /border:var\(--bw\)solidvar\(--rule\)/);
  assert.match(ruleOf(".set-order"), /background:var\(--card\)/);
});

test("a window side that the workspace hides shows the focus note in its row while the plugin links it", async () => {
  await ctx.run("core.settings.link", { place: "window-right", plugin: "alpha", set: "set-1", scope: "common" });
  await ctx.run("core.settings.change", { key: "right", value: false, scope: "common" });
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  const windows = groupNamed("창 사이드바");
  const note = (side) => windows.querySelector(`.set-order-row[data-key$=":${side}"] .set-order__note`)?.textContent ?? null;
  assert.equal(note("right"), "포커스 동안만 보임", "the hidden side with a linked set shows the note");
  assert.equal(note("left"), null, "a side that the workspace shows has no note");
  await ctx.run("core.settings.link", { place: "window-right", plugin: "alpha", set: "off", scope: "common" });
  await ctx.run("core.settings-tab.plugin", { plugin: "alpha" });
  assert.equal(groupNamed("창 사이드바").querySelector('.set-order-row[data-key$=":right"] .set-order__note'), null, "a side the plugin does not link has no note");
});

test("the workspace sidebar group draws its order as one card of four rows with the set select and the switch of each side", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.nav", { page: "workspace" });
  const workspace = groupNamed("사이드바");
  assert.ok(workspace, "the workspace page shows the sidebar group");
  const card = workspace.querySelector(":scope > .set-box > .set-order-block > .set-order");
  assert.ok(card, "the sidebar group holds the order as one card");
  const rows = [...card.querySelectorAll(".set-order-row")];
  assert.deepEqual(rows.map((row) => row.querySelector(".set-order__l").textContent), ["왼쪽", "오른쪽", "위", "아래"]);
  for (const row of rows) {
    assert.equal(row.querySelectorAll('[data-expose="core.settings-tab.link"]').length, 1, "each row has its set select");
    assert.equal(row.querySelectorAll('[data-expose="core.settings-tab.side"]').length, 1, "each row has its switch");
  }
  assert.equal([...workspace.querySelectorAll(":scope > .set-caption")].at(-1)?.textContent, "⌘B 왼쪽 · ⌥⌘B 오른쪽 · ⇧⌘J 위 · ⌘J 아래", "the shortcuts stand under the card");
});
