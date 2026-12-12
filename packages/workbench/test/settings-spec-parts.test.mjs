// The parts of the settings tab that docs/spec/components/settings.json draws on the page: each is the generated block of its component
// in settings.css and settings-components.js, the page draws it through that block, and no hand function or hand rule draws it any more
// (docs/spec/settings.md). scripts/test/settings-spec-parts.test.mjs checks the other hosts.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const parts = await import("../settings-components.js");
const read = (path) => readFileSync(new URL(`../../../${path}`, import.meta.url), "utf8");
const CSS = read("packages/workbench/settings.css");

/** The generated block name of text, or "" when text has none. */
function blockOf(text, name) {
  const start = text.indexOf(`generated:begin ${name} `);
  // The end of the block follows its begin, and a longer name that starts with name ends another block.
  const end = start < 0 ? -1 : text.slice(start).search(new RegExp(`generated:end ${name}\\b`));
  return start < 0 || end < 0 ? "" : text.slice(start, start + end);
}

/** The text outside every generated block of text. */
const handOf = (text) => text.replace(/generated:begin (\w+) [\s\S]*?generated:end \1/g, "");

/** Asserts that name has its generated block in settings.css and that the class selector has no hand rule. */
function generated(name, selector) {
  assert.notEqual(blockOf(CSS, name), "", `settings.css has no block ${name}`);
  assert.ok(blockOf(CSS, name).includes(`${selector}{`), `the block ${name} holds the rule ${selector}`);
  assert.ok(!new RegExp(`^${selector.replace(/[.]/g, "\\.")}\\s*\\{`, "m").test(handOf(CSS)), `a hand rule draws ${selector}`);
}

test("the meta line of a plugin row is the paragraph settingsPluginMeta on the page", () => {
  generated("settingsPluginMeta", ".set-plugin-meta");
  const meta = parts.settingsPluginMetaElement(document, { text: "터미널 · alpha · v1.0.0" });
  assert.equal(meta.outerHTML, '<p class="set-plugin-meta">터미널 · alpha · v1.0.0</p>');
  assert.match(blockOf(CSS, "settingsPluginMeta"), /font-family:var\(--ui-mono-font\);font-size:var\(--set-text-xs\)/);
  assert.match(blockOf(CSS, "settingsPluginMeta"), /padding:var\(--set-plugin-meta-gap\) 0 0 0/);
  assert.ok(!read("packages/workbench/components-plugins.js").includes("function plugMeta("), "the page keeps plugMeta");
  assert.equal(read("packages/workbench/settings-plugins.js").match(/settingsPluginMetaElement\(document, \{ text: /g)?.length, 4);
});

test("the list of plugin rows is the column settingsPluginList on the page", () => {
  generated("settingsPluginList", ".set-plugin-list");
  assert.equal(parts.settingsPluginListElement(document).outerHTML, '<div class="set-plugin-list"></div>');
  assert.ok(!read("packages/workbench/settings-components.js").includes("export function pluginList("), "the page keeps pluginList");
  assert.match(read("packages/workbench/settings-search.js"), /settingsPluginListElement\(document\)/);
});

test("the list of account rows is the column settingsAccountList on the page", () => {
  generated("settingsAccountList", ".set-accounts-list");
  assert.equal(parts.settingsAccountListElement(document).outerHTML, '<div class="set-accounts-list"></div>');
  assert.ok(!read("packages/workbench/settings-components.js").includes("export function accountsList("), "the page keeps accountsList");
  assert.match(read("packages/workbench/settings-declared.js"), /set\.settingsAccountListElement\(document\)/);
});

test("the actions of a plugin row are the line settingsPluginActions on the page, set-control-w wide", () => {
  generated("settingsPluginActions", ".set-plugin-row__actions");
  assert.match(blockOf(CSS, "settingsPluginActions"), /gap:var\(--u-4\);flex:0 0 auto;width:var\(--set-control-w\)/);
  assert.ok(!read("packages/workbench/components-plugins.js").includes("function plugActions("), "the page keeps plugActions");
  assert.match(read("packages/workbench/settings-plugins.js"), /settingsPluginActionsElement\(document\)/);
});

test("the sets of a page stand in the column settingsSetList, and the button New set in its line settingsSetNew", () => {
  generated("settingsSetList", ".sets");
  generated("settingsSetNew", ".sets__new");
  assert.match(blockOf(CSS, "settingsSetList"), /\.sets\{display:flex;flex-direction:column;gap:var\(--u-4\);width:var\(--fill\)\}/);
  const page = read("packages/workbench/settings-components.js");
  assert.match(page, /const list = settingsSetListElement\(document\);/);
  assert.match(page, /const line = settingsSetNewElement\(document\);/);
});

test("the row 필요 of a plugin page before installation is the line settingsPluginNeeds of settingsPluginNeed on the page", () => {
  generated("settingsPluginNeeds", ".set-needs");
  generated("settingsPluginNeed", ".set-need");
  generated("settingsPluginNeedName", ".set-need__name");
  assert.match(blockOf(CSS, "settingsPluginNeeds"), /\.set-needs\{display:flex;align-items:center;gap:var\(--u-4\);flex-wrap:wrap\}/);
  assert.match(blockOf(CSS, "settingsPluginNeed"), /\.set-need\{display:flex;align-items:center;gap:var\(--u-2\)\}/);
  assert.match(blockOf(CSS, "settingsPluginNeedName"), /font-size:var\(--set-text-sm\);font-weight:var\(--weight-regular\);line-height:var\(--line-height\);letter-spacing:var\(--letter-spacing\);margin:0;color:var\(--fg2\)/);
  const plugins = read("packages/workbench/components-plugins.js");
  assert.ok(!plugins.includes("function plugNeeds(") && !plugins.includes("function plugNeed("), "the page keeps plugNeeds or plugNeed");
  const page = read("packages/workbench/settings-plugins.js");
  assert.match(page, /settingsPluginNeedsElement\(document\)/);
  assert.match(page, /settingsPluginNeedElement\(document\)/);
  assert.match(page, /settingsPluginNeedNameElement\(document, \{ text: "없음" \}\)/);
});

test("the removal control of a plugin page is the line settingsPluginRemoval on the page", () => {
  generated("settingsPluginRemoval", ".set-removal");
  assert.match(blockOf(CSS, "settingsPluginRemoval"), /\.set-removal\{display:flex;align-items:center;gap:var\(--u-4\)\}/);
  assert.ok(!read("packages/workbench/components-plugins.js").includes("function plugRemoval("), "the page keeps plugRemoval");
  assert.equal(read("packages/workbench/settings-plugins.js").match(/settingsPluginRemovalElement\(document\)/g)?.length, 1);
});

test("the group name above a row of a search result is the line settingsSearchCrumb on the page", () => {
  generated("settingsSearchCrumb", ".set-search__crumb");
  const crumb = parts.settingsSearchCrumbElement(document, { text: "모양 · 글자" });
  assert.equal(crumb.outerHTML, '<p class="set-search__crumb">모양 · 글자</p>');
  assert.match(blockOf(CSS, "settingsSearchCrumb"), /font-size:var\(--set-text-help\)/);
  assert.match(blockOf(CSS, "settingsSearchCrumb"), /color:var\(--muted\)/);
  const search = read("packages/workbench/settings-search.js");
  assert.equal(search.match(/settingsSearchCrumbElement\(document, \{ text: /g)?.length, 2);
  assert.ok(!search.includes("set-search__group"), "the page keeps the caption set-search__group");
});

test("the side of the page head is the column settingsHeadScope on the page", () => {
  generated("settingsHeadScope", ".set-head__scope");
  assert.equal(parts.settingsHeadScopeElement(document).className, "set-head__scope");
  assert.match(blockOf(CSS, "settingsHeadScope"), /\.set-head__scope\{display:flex;flex-direction:column;align-items:flex-start;min-width:0\}/);
  const components = read("packages/workbench/settings-components.js");
  assert.match(handOf(components), /const side = settingsHeadScopeElement\(document\);/);
  assert.ok(!handOf(components).includes('element("div", "set-head__scope")'), "the page keeps a hand side of the head");
});

test("the head of Browse is settingsBrowseHead with its lines and cells on the page", () => {
  for (const [name, selector] of [["settingsBrowseHead", ".set-browse-head"], ["settingsBrowseTop", ".set-browse-top"], ["settingsBrowseSearch", ".set-browse-search"],
    ["settingsBrowseSort", ".set-browse-sort"], ["settingsBrowseSub", ".set-browse-sub"], ["settingsBrowseCount", ".set-browse-count"]]) generated(name, selector);
  assert.match(blockOf(CSS, "settingsBrowseSearch"), /flex:1 1 var\(--set-browse-search-min\);min-width:0/);
  assert.match(blockOf(CSS, "settingsBrowseSort"), /width:var\(--set-browse-sort-w\)/);
  assert.match(blockOf(CSS, "settingsBrowseCount"), /margin-inline-start:auto/);
  assert.ok(!/\.set-browse-(top|sub) > /.test(handOf(CSS)), "a hand rule lays out an item of a line of Browse");
  const plugins = read("packages/workbench/settings-plugins.js");
  for (const name of ["Head", "Top", "Search", "Sort", "Sub", "Count"]) assert.match(plugins, new RegExp(`settingsBrowse${name}Element\\(document\\)`));
  assert.ok(!plugins.includes("controlLine(") && !plugins.includes("plugBrowseHead("), "the page keeps a hand line of Browse");
});

test("the folder caption of the project scope is the paragraph settingsHeadFolder, and no hand function or rule draws it", () => {
  generated("settingsHeadFolder", ".set-head__folder");
  const caption = parts.settingsHeadFolderElement(document, { name: "core.settings-tab.folder", text: "a/b-c d" });
  assert.equal(caption.textContent, "a/b-c d");
  assert.equal(caption.querySelectorAll("wbr").length, 3);
  assert.doesNotMatch(read("packages/workbench/settings-components.js"), /function folderCaption\b/);
});

test("the count at the end of a menu item is the span settingsMenuCount on the page, and no hand function draws it", () => {
  generated("settingsMenuCount", ".set-count");
  const count = parts.settingsMenuCountElement(document, { text: "3" });
  assert.equal(count.tagName, "SPAN");
  assert.equal(count.className, "set-count");
  assert.equal(count.textContent, "3");
  assert.doesNotMatch(read("packages/workbench/settings-components.js"), /export function menuCount\b/);
  assert.doesNotMatch(read("packages/workbench/settings-ui.js"), /\bmenuCount\(/);
});

test("the chips of Browse are the radios settingsBrowseCategory on the page, each with its count and disabled on its own", () => {
  generated("settingsBrowseCategory", ".set-cats");
  const components = read("packages/workbench/settings-components.js");
  assert.ok(!/^\.set-cat(__n)?\b/m.test(handOf(CSS)), "a hand rule draws a category chip");
  assert.ok(!handOf(components).includes("function categoryChips("), "the page keeps a hand chip row");
  const { box, segments } = parts.settingsBrowseCategoryElement(document, { name: "core.settings-tab.browse-categories", choice: "core.settings-tab.browse-category",
    label: "분류", options: [{ value: "all", text: "전체", count: 3 }, { value: "git", text: "Git", count: 0, disabled: true }], now: "all", report: () => {} });
  assert.equal(box.getAttribute("role"), "radiogroup");
  assert.equal(segments[0].el.getAttribute("aria-checked"), "true");
  assert.equal(segments[0].el.querySelector(".set-cats__n").textContent, "3");
  assert.equal(segments[1].el.disabled, true);
  assert.match(read("packages/workbench/settings-plugins.js"), /settingsBrowseCategoryElement\(document, \{/);
});

test("the side list of a sidebar group is the list settingsSideList on the page, named by its label, with no border but the rule between two rows", () => {
  generated("settingsSideList", ".set-side-list");
  const list = parts.settingsSideListElement(document, { label: "사이드바" });
  assert.equal(list.getAttribute("role"), "list");
  assert.equal(list.getAttribute("aria-label"), "사이드바");
  assert.equal(list.className, "set-side-list");
  assert.ok(!/border/.test(blockOf(CSS, "settingsSideList").replace(".set-side-list>*+*{border-top:var(--bw) solid var(--rule)}", "")),
    "the side list draws no border but the rule between two rows");
  assert.match(read("packages/workbench/settings-components.js"), /settingsSideListElement\(document, \{ label \}\)/);
});

// A row of chips and badges in one line is settingsChips of the spec (F1987-45.47): a span, u-2 apart, centered across, wrapping.
test("a row of chips is the line settingsChips on the page, and chipRow draws it", async () => {
  generated("settingsChips", ".set-chips");
  assert.equal(parts.settingsChipsElement(document).outerHTML, '<span class="set-chips"></span>');
  assert.match(blockOf(CSS, "settingsChips"), /\.set-chips\{display:flex;align-items:center;gap:var\(--u-2\);flex-wrap:wrap\}/);
  const { chipRow } = await import("../settings-components.js");
  const row = chipRow([document.createElement("i")]);
  assert.equal(row.outerHTML, '<span class="set-chips"><i></i></span>');
  assert.match(read("packages/workbench/settings-components.js"), /settingsChipsElement\(document\)/);
});
