// The look of a declared settings page against the CSS of the settings design (docs/spec/settings.md#pages): the tab draws its text in the
// UI font and keeps the mono font for code values; a section is the box .c-card of the design with a line between its rows; a row label
// is .c-lab. The stylesheets of index.html are applied in their order and the computed values are read.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { openSettingsTab, startSettingsTab } from "./support/settings-tab-window.mjs";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const ctx = await startSettingsTab(null, { wireCase: "settings-declared-look" });
await openSettingsTab(ctx);
for (const link of document.querySelectorAll('link[rel="stylesheet"]')) {
  const style = document.createElement("style");
  style.textContent = readFileSync(new URL(`../${link.getAttribute("href")}`, import.meta.url), "utf8");
  link.replaceWith(style);
}
const { declaredPage } = await import("../settings-declared.js");
const tab = document.getElementById("settingsTab");
const page = {
  id: "probe", label: "시험", description: "선언 시험.",
  sections: [{
    id: "work", label: "동작", description: "움직이는 값.",
    items: [
      { component: "Toggle", key: "dim", label: "포커스 밖 흐리게", description: "포커스 밖 카드를 흐리게 한다." },
      { component: "Text", key: "browser.home", kind: "address", label: "홈 주소" },
    ],
  }],
};
const [section] = declaredPage(page);
tab.replaceChildren(section);
const style = (el) => getComputedStyle(el);
// jsdom computes the width and the color of a border without var() support, so a border is read from the rule that the design names.
const declared = (selector, property) => {
  for (const sheet of document.styleSheets) {
    for (const rule of sheet.cssRules) {
      if (rule.selectorText === selector && rule.style.getPropertyValue(property) !== "") return rule.style.getPropertyValue(property);
    }
  }
  return null;
};
const sides = (s, name) => ["Top", "Right", "Bottom", "Left"].map((side) => s[`${name}${side}`]);

test("the settings tab draws its text in the UI font and an address in the mono font", () => {
  // The design sets body to var(--sans) and .mono to var(--mono); the chrome metrics ui-font and ui-mono-font hold the two stacks.
  assert.equal(style(tab).fontFamily, "var(--ui-font)");
  assert.equal(style(section.querySelector(".set-input")).fontFamily, "var(--ui-mono-font)");
  assert.match(chrome["ui-font"], /^-apple-system,/);
  assert.match(chrome["ui-mono-font"], /monospace$/);
});

test("a section is the bordered box of the design with a line between its rows", () => {
  const card = section.querySelector(":scope > .set-box");
  assert.ok(card, "the section draws no box");
  // Each row is settingsRow, which carries the padding of a row (.c-row, F1987-31.16).
  const lines = [...card.children];
  assert.equal(lines.length, 2);
  assert.ok(lines.every((el) => el.classList.contains("set-row")), "the box holds only the rows");
  // .c-card{border:1px solid var(--line);border-radius:10px;background:var(--bg2)}
  assert.equal(declared(".set-box", "border"), "var(--bw) solid var(--rule)");
  assert.deepEqual([declared(".set-box", "border-radius"), declared(".set-box", "background")], ["var(--set-box-r)", "var(--card)"]);
  assert.equal(chrome["set-box-r"], "10px");
  // .c-row{padding:10px 14px;gap:16px;border-top:1px solid var(--line)} and .c-row:first-child{border-top:0}: the box draws the line
  // between two of its items (controlsBox between).
  assert.equal(declared(".set-row", "padding"), "var(--set-row-pad-y) var(--set-row-pad-x)");
  assert.equal(style(lines[0]).gap, "var(--set-row-gap)");
  assert.ok(readFileSync(new URL("../settings.css", import.meta.url), "utf8").includes(".set-box>*+*{border-top:var(--bw) solid var(--rule)}"));
  assert.deepEqual(["set-row-pad-y", "set-row-pad-x", "set-row-gap"].map((name) => chrome[name]), ["10px", "14px", "16px"]);
  // .c-grp{margin-bottom:22px}, .c-grp-t{font-size:12px;font-weight:650;margin:0 0 2px 2px}, .c-grp-d{font-size:11.5px;margin:0 0 8px 2px}
  // The section is settingsSection of the spec, whose margin is one shorthand, which jsdom keeps only in the rule.
  assert.equal(declared(".set-group", "margin"), "0 0 var(--set-grp-gap) 0");
  const title = style(section.querySelector(".set-group__name"));
  // The title and the description are controlsSectionTitle and controlsSectionDescription of the spec, which draw the space of the
  // design's margins as their padding; jsdom drops a var() shorthand from the computed style, so the padding is read from the rule.
  assert.deepEqual([title.fontSize, title.fontWeight, title.color], ["var(--set-text-sm)", "var(--set-grp-t-weight)", "var(--fg)"]);
  assert.equal(chrome["set-grp-t-weight"], "650");
  assert.equal(declared(".set-group__name", "padding"), "0 0 var(--set-grp-t-gap) var(--set-grp-indent)");
  const caption = style(section.querySelector(":scope > .set-group__desc"));
  assert.deepEqual([caption.fontSize, caption.color], ["var(--set-text-help)", "var(--muted)"]);
  assert.equal(declared(".set-group__desc", "padding"), "0 0 var(--set-grp-d-gap) var(--set-grp-indent)");
  assert.deepEqual(["set-grp-gap", "set-grp-t-gap", "set-grp-d-gap", "set-grp-indent"].map((name) => chrome[name]), ["22px", "2px", "8px", "2px"]);
});

test("a row label has the weight and size of the design's row label", () => {
  // .c-lab{font-weight:550;font-size:12.5px}, in the text color; .c-desc{color:var(--fg3);font-size:11.5px}
  const name = style(section.querySelector(".set-row__name"));
  assert.deepEqual([name.fontSize, name.fontWeight, name.color], ["var(--set-text)", "var(--set-row-name-weight)", "var(--fg)"]);
  assert.equal(chrome["set-row-name-weight"], "550");
  assert.equal(chrome["set-text"], "12.5px");
});

test("the row of an item that depends on a switch is the sub row of the design with its branch line", () => {
  // .c-row.sub{padding-left:36px} and .c-row.sub::before{left:20px;top:-1px;height:calc(50% + 1px);width:9px;
  // border-left:1px solid var(--line2);border-bottom:1px solid var(--line2);border-bottom-left-radius:5px}
  const [subSection] = declaredPage({ id: "sub", label: "의존", description: "의존 항목.", sections: [{ id: "saver", label: "절약",
    items: [
      { component: "Toggle", key: "memorySaver", label: "메모리 절약" },
      { component: "Slider", key: "memorySaverDelay", label: "숨긴 뒤 내리기까지", min: 5, max: 480, step: 5, unit: "분", dependsOn: "memorySaver" },
    ] }] });
  tab.replaceChildren(subSection);
  const [parent, sub] = subSection.querySelector(":scope > .set-box").children;
  assert.ok(parent.classList.contains("set-row"), `the row is ${parent.className}`);
  // The sub row stands in the line settingsRowBranch of the spec, which draws its branch; the row starts set-row-sub-pad inside the box.
  assert.ok(sub.classList.contains("set-row-branch"), `the sub row stands in ${sub.className}`);
  assert.ok(sub.firstElementChild.classList.contains("set-row--sub"), "the sub row is no settingsRow sub");
  assert.equal(declared(".set-row-branch", "padding"), null, "the line of a sub row adds a padding of its own");
  assert.equal(declared(".set-row.set-row--sub", "padding-left"), "var(--set-row-sub-pad)");
  assert.equal(style(sub).position, "relative");
  const branch = ".set-row-branch::before";
  assert.deepEqual(["left", "top", "height", "width", "border-left", "border-bottom", "border-bottom-left-radius"].map((name) => declared(branch, name)), [
    "var(--set-row-sub-branch-x)", "calc(0px - var(--bw))", "calc(var(--center) + var(--bw))", "var(--set-row-sub-branch-w)",
    "var(--bw) solid var(--edge)", "var(--bw) solid var(--edge)", "var(--set-row-sub-branch-r)",
  ]);
  // A narrow box keeps the start of the sub row, so the branch line stays before its label: the start of settingsRow sub, two classes,
  // draws over the padding of a narrow row, one class (docs/spec/settings.md#rows, F1987-31.16).
  assert.ok(readFileSync(new URL("../settings.css", import.meta.url), "utf8").includes("@container (width < 480px){.set-row{gap:var(--u-6);padding:var(--u-2) var(--u-6);"));
  assert.deepEqual(["set-row-sub-pad", "set-row-sub-branch-x", "set-row-sub-branch-w", "set-row-sub-branch-r"].map((name) => chrome[name]),
    ["36px", "20px", "9px", "5px"]);
});

test("a Button item with iconOnly draws the square icon button of the design with its label as title and accessible name", () => {
  // The icon-only button of the design, UI.button with an icon and a title, draws .c-btn.icon{width:var(--ctl-h);padding:0}.
  const [iconSection] = declaredPage({ id: "icons", label: "아이콘", description: "아이콘 버튼.", sections: [{ id: "b", label: "버튼",
    items: [{ component: "Button", label: "아이콘 버튼", icon: "settings", iconOnly: true, command: "core.settings.open" }] }] });
  tab.replaceChildren(iconSection);
  const button = iconSection.querySelector('[data-expose="core.settings-tab.button"]');
  assert.ok(button.classList.contains("set-btn--iconOnly"), "the button is not the icon button");
  assert.ok(button.querySelector("svg"), "the icon button draws no icon");
  assert.equal(button.textContent, "", "the icon button draws a visible label");
  assert.deepEqual([button.title, button.getAttribute("aria-label")], ["아이콘 버튼", "아이콘 버튼"]);
  const s = style(button);
  // The square of controlsButton: the height of the field at the aspect ratio 1, without padding.
  assert.deepEqual([s.height, s.aspectRatio, s.paddingLeft, s.paddingRight], ["var(--field-h)", "1 / 1", "0px", "0px"]);
});

test("the foot draws the declared ok icon in the ok tone before the line of saving, as the design's .c-foot", async () => {
  await openSettingsTab(ctx);
  const saved = ctx.document.querySelector("#settingsTab .set-foot__saved");
  assert.ok(saved, "the tab has no line of saving");
  assert.equal(saved.textContent, "바꾼 값은 바로 저장된다", "the line of saving carries a text mark");
  const mark = saved.previousElementSibling;
  assert.equal(mark?.className, "set-foot__ok", "no icon precedes the line of saving");
  // The design draws ico('ok'), the icon badge-ok of workbench.json on the 16 viewBox.
  const icons = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).icons;
  const expected = ctx.document.createElementNS("http://www.w3.org/2000/svg", "svg");
  expected.innerHTML = icons["badge-ok"].svg;
  assert.equal(mark.querySelector("svg")?.innerHTML, expected.innerHTML);
  // .c-foot .ico{color:var(--ok)}: the ok token of the applied theme, the color of the ok tone of the generated controlsBadge.
  assert.equal(declared(".set-foot__ok", "color"), "var(--ok)");
  assert.equal(declared('.set-badge[data-tone="ok"]', "color"), "var(--ok)");
  assert.equal(declared(".set-dot", "background"), "var(--ok)");
  // The design's ok is #4cc38a in dark and #17784c in light; the applied theme sets --ok on the root.
  for (const [mode, ok] of [["dark", "#4cc38a"], ["light", "#17784c"]]) {
    await ctx.run("core.settings.change", { key: "mode", value: mode, scope: "common" });
    assert.equal(ctx.document.documentElement.style.getPropertyValue("--ok"), ok, `the ${mode} theme does not set the ok token`);
  }
});

test("the plain counts of the menu are the muted description text of the design's .c-desc", async () => {
  await openSettingsTab(ctx);
  // The design draws the count of nav:browse, and of nav:installed without problems or updates, as h('span',{class:'c-desc'}): 11.5px in fg3.
  // This window has no host, so it has no plugin state and the item nav:installed shows no folder count;
  // settings-menu-count-folders.test.mjs checks that nav:installed draws its folder count as .set-count.
  const counts = ctx.document.querySelectorAll("#settingsTab .set-menu .set-count");
  assert.deepEqual([...counts].map((count) => count.closest("[data-key]")?.dataset.key), ["nav:browse"], "the item 찾아보기 does not show its plain count");
  assert.equal(declared(".set-count", "font-size"), "var(--set-text-help)");
  assert.equal(chrome["set-text-help"], "11.5px");
  assert.equal(declared(".set-count", "color"), "var(--muted)");
});

test("the foot and its undo toast have the box of the design's .c-foot and .c-toast", async () => {
  // .c-foot{height:34px;gap:8px;padding:0 16px;border-top:1px;font-size:11.5px;color:var(--fg3)}: the height holds the top border.
  assert.deepEqual([chrome["set-foot-h"], chrome["set-toast-h"], chrome["set-toast-pad-l"]], ["34px", "26px", "10px"]);
  // The foot is settingsFoot of the spec, whose rule writes the gap and the padding as shorthands; every box of the page is border-box.
  const foot = readFileSync(new URL("../settings.css", import.meta.url), "utf8").match(/(?:^|\n)\.set-foot\{([^}]*)\}/)?.[1] ?? "";
  for (const part of ["height:var(--set-foot-h)", "gap:var(--u-4)", "padding:0 var(--u-8)", "font-size:var(--set-text-help)", "color:var(--muted)"]) {
    assert.ok(foot.split(";").includes(part), `the foot does not declare ${part}`);
  }
  // .c-toast{height:26px;gap:8px;padding:0 4px 0 10px;border-radius:6px}, inside the foot: toastUndo of the spec writes the rule, and the
  // height holds the border by the box sizing of every element of the page (F1987-9.22).
  const toast = [["height", "var(--set-toast-h)"], ["gap", "var(--u-4)"], ["padding", "0 var(--u-2) 0 var(--set-toast-pad-l)"], ["border-radius", "var(--set-r)"]];
  assert.deepEqual(toast.map(([property]) => [property, declared(".set-toast", property)]), toast);
  // The undo button is UI.button of size sm and variant ghost in the design: the component Button.
  await openSettingsTab(ctx);
  await ctx.run("core.settings.change", { key: "dim", value: !ctx.settings.value("dim"), scope: "common" });
  await ctx.run("core.settings-tab.nav", { page: "look" });
  const undo = ctx.document.querySelector('#settingsTab .set-foot .set-toast [data-expose="core.settings-tab.undo"]');
  assert.ok(undo, "the foot shows no undo button after a change");
  assert.deepEqual([undo.className, undo.dataset.size, undo.dataset.variant, undo.textContent, undo.dataset.command], ["set-btn", "sm", "ghost", "되돌리기", "core.settings-tab.undo"]);
});
