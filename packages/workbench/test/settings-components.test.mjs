// The component set of the settings tab (docs/spec/settings.md#controls): each component is built once from the markup and the CSS of the
// settings design, on the tokens of workbench.json, carries its element name and runs its declared command through the shared binder.
// The stylesheets of index.html are applied in their order, and the rules that reach each component are read from the document.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { openSettingsTab, startSettingsTab } from "./support/settings-tab-window.mjs";

const chrome = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;
const ctx = await startSettingsTab(null, { wireCase: "settings-components" });
await openSettingsTab(ctx);
for (const link of document.querySelectorAll('link[rel="stylesheet"]')) {
  const style = document.createElement("style");
  style.textContent = readFileSync(new URL(`../${link.getAttribute("href")}`, import.meta.url), "utf8");
  link.replaceWith(style);
}
const sc = await import("../settings-components.js");
// The components draw inside the container of the tab, where the stylesheet of the tab applies.
const tab = document.getElementById("settingsTab");
const place = (el) => { tab.replaceChildren(el); return el; };
const style = (el) => getComputedStyle(el);
const sides = (s, name) => ["Top", "Right", "Bottom", "Left"].map((side) => s[`${name}${side}`]);
// The value that a rule of settings.css declares for a property: jsdom reads no shorthand that holds a var(), such as the padding of
// the generated button.
const settingsCss = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
const declared = (selector, property) => {
  const rule = settingsCss.split("\n").find((line) => line.startsWith(`${selector}{`));
  return rule?.slice(selector.length + 1, -1).split(";").map((part) => part.split(":")).find(([name]) => name === property)?.slice(1).join(":");
};

test("the tokens of the components are the lengths of the design", () => {
  const names = ["set-r", "set-r-in", "set-r-chip", "set-r-pill", "set-text", "set-text-sm", "set-text-help", "set-text-xs", "set-text-chip-badge",
    "set-btn-pad", "set-btn-gap", "set-toggle-w", "set-toggle-h", "set-knob", "set-knob-inset", "set-seg-pad", "set-seg-b-pad", "set-seg-b-gap",
    "set-badge-h", "set-badge-pad", "set-chip-h", "set-chip-gap", "set-chip-rm-pad", "set-chip-x", "set-chip-badge-h", "set-chip-badge-pad"];
  assert.deepEqual(names.map((name) => chrome[name]), ["6px", "4px", "5px", "10px", "12.5px", "12px", "11.5px", "11px", "10px", "12px", "6px",
    "34px", "20px", "14px", "3px", "2px", "10px", "5px", "20px", "7px", "24px", "5px", "3px", "18px", "16px", "5px"]);
  assert.equal(chrome["field-h"], "28px");
  assert.equal(chrome["button-sm-h"], "24px");
});

test("Button has the variants and the sizes of the design and runs its command", () => {
  const primary = place(sc.button({ label: "모두 설치", variant: "primary", command: "core.settings.open" }));
  assert.equal(primary.dataset.expose, "core.settings-tab.button");
  assert.equal(primary.dataset.variant, "primary");
  assert.equal(primary.dataset.command, "core.settings.open");
  const s = style(primary);
  assert.equal(s.height, "var(--field-h)");
  assert.equal(declared("button.set-btn", "padding"), "0 var(--set-btn-pad)");
  assert.equal(s.borderRadius, "var(--set-r)");
  // The label is its own part, which holds the size and the weight of the text.
  const label = style(primary.querySelector(".set-btn__label"));
  assert.equal(label.fontSize, "var(--set-text)");
  assert.equal(label.fontWeight, "var(--set-btn-weight)");
  assert.equal(s.gap, "var(--u-3)");
  // The label of a primary button is the text on an accent, acc-fg (docs/spec/settings.md#controls).
  assert.equal(s.color, "var(--acc-fg)");
  const small = place(sc.button({ label: "작게", size: "sm", command: "core.settings.open" }));
  assert.equal(small.dataset.variant, "secondary", "the default variant is secondary");
  assert.equal(style(small).height, "var(--button-sm-h)");
  // The small padding is the declared set-btn-sm-pad, which mygo reads too.
  assert.equal(declared('button.set-btn[data-size="sm"]', "padding"), "0 var(--set-btn-sm-pad)");
  assert.equal(style(small.querySelector(".set-btn__label")).fontSize, "var(--set-text-sm)");
  const icon = place(sc.button({ label: "설정", icon: "settings-diag", command: "core.settings.open", iconOnly: true }));
  assert.equal(icon.getAttribute("aria-label"), "설정");
  assert.equal(icon.title, "설정");
  assert.equal(icon.textContent, "", "an icon-only button shows its label only as its name");
  assert.equal(style(icon).height, "var(--field-h)");
  assert.equal(style(icon).aspectRatio, "1 / 1");
  for (const variant of ["ghost", "danger"]) {
    assert.equal(place(sc.button({ label: variant, variant, command: "core.settings.open" })).dataset.variant, variant);
  }
  assert.throws(() => sc.button({ label: "x", variant: "loud", command: "core.settings.open" }), /button variant loud is not one of/);
});

test("Toggle is the switch of the design and runs its command with the other state", () => {
  const on = place(sc.toggle({ key: "dim", now: true, label: "흐리게" }));
  assert.equal(on.getAttribute("role"), "switch");
  assert.equal(on.getAttribute("aria-checked"), "true");
  assert.equal(on.dataset.expose, "core.settings-tab.set");
  assert.equal(on.dataset.command, "core.settings.change");
  assert.equal(JSON.parse(on.dataset.params).value, false, "the press of an on switch sets off");
  const s = style(on);
  assert.deepEqual([s.width, s.height, s.borderRadius], ["var(--set-toggle-w)", "var(--set-toggle-h)", "var(--set-r-pill)"]);
});

test("Segmented holds its segments in one box of the field height", () => {
  const seg = place(sc.segmented({ key: "mode", options: [["dark", "어두움"], ["light", "밝음"]], now: "dark" }));
  assert.equal(seg.dataset.expose, "core.settings-tab.segmented");
  const s = style(seg);
  assert.equal(s.height, "var(--field-h)");
  assert.deepEqual(sides(s, "padding"), Array(4).fill("var(--set-seg-pad)"));
  assert.equal(s.gap, "var(--set-seg-pad)");
  const buttons = [...seg.children];
  assert.deepEqual(buttons.map((b) => [b.textContent, b.dataset.expose, b.getAttribute("role"), b.getAttribute("aria-checked")]),
    [["어두움", "core.settings-tab.choice", "radio", "true"], ["밝음", "core.settings-tab.choice", "radio", "false"]]);
  assert.deepEqual(sides(style(buttons[0]), "padding"), ["0px", "var(--set-seg-b-pad)", "0px", "var(--set-seg-b-pad)"]);
  assert.equal(style(buttons[0]).fontWeight, "var(--weight-strong)", "the chosen segment is not bold");
});

test("Badge has the height and the tone of the design", () => {
  const warn = place(sc.badge({ text: "다름", tone: "warn", icon: "badge-warn" }));
  assert.equal(warn.dataset.expose, "core.settings-tab.badge");
  assert.equal(warn.dataset.tone, "warn");
  assert.ok(warn.querySelector("svg"), "the badge has no icon");
  const s = style(warn);
  // The text of the badge is its own part of controlsBadge, which holds the size and the weight of the text.
  const t = style(warn.querySelector(".set-badge__text"));
  assert.deepEqual([s.height, s.borderRadius, t.fontSize, t.fontWeight], ["var(--set-badge-h)", "var(--set-r-pill)", "var(--set-text-xs)", "var(--weight-strong)"]);
  assert.equal(declared(".set-badge", "padding"), "0 var(--set-badge-pad)");
  assert.throws(() => sc.badge({ text: "x", tone: "loud" }), /badge tone loud is not one of/);
});

test("Chip has the height of the design, and a removable chip its remove button", () => {
  const plain = place(sc.chip({ text: "DOM" }));
  assert.equal(plain.dataset.expose, "core.settings-tab.value-chip");
  // The text of the chip is its own part controlsChipText, which holds the size of the text.
  assert.deepEqual([style(plain).height, style(plain).borderRadius, style(plain.querySelector(".set-chip__text")).fontSize], ["var(--set-chip-h)", "var(--set-r-chip)", "var(--set-text-help)"]);
  const removable = place(sc.chip({ text: "네트워크", remove: { command: "core.settings.open", params: {} } }));
  const x = removable.querySelector("button");
  assert.equal(x.getAttribute("aria-label"), "네트워크 빼기");
  assert.equal(x.dataset.command, "core.settings.open");
  assert.equal(style(removable).paddingRight, "var(--set-chip-rm-pad)");
  assert.deepEqual([style(x).width, style(x).height], ["var(--set-chip-x)", "var(--set-chip-x)"]);
  const missing = place(sc.chip({ text: "파일 트리", missing: "files(files) 플러그인 필요" }));
  assert.ok(missing.classList.contains("set-chip--missing"), "the chip of a missing section is not marked");
  assert.equal(missing.title, "files(files) 플러그인 필요");
  assert.equal(style(missing).borderStyle, "dashed");
});

const { shownValue } = await import("../settings-state.js");
// jsdom has no layout, so it has no scrollIntoView; the scroll of the highlighted option is recorded here, and its drawn position is left to a
// window check.
const scrolled = [];
window.Element.prototype.scrollIntoView = function scrollIntoView(options) { scrolled.push([this.textContent, options.block]); };
const settled = () => new Promise((resolve) => window.setTimeout(resolve, 0));
const key = (el, name) => el.dispatchEvent(new window.KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }));

test("Select shows its value in a box of the field height and lists its options with their hints", () => {
  const sel = place(sc.select({ key: "mode", options: [["dark", "어두움"], ["light", "밝음", "밝은 색"], ["system", "시스템 따름"]], now: "dark", label: "모드" }));
  const box = sel.querySelector("button");
  assert.equal(box.dataset.expose, "core.settings-tab.choice");
  assert.equal(box.getAttribute("aria-haspopup"), "listbox");
  assert.equal(sel.querySelector('[data-expose="core.settings-tab.select-value"]').textContent, "어두움");
  const s = style(box);
  assert.deepEqual([s.height, s.borderRadius, s.fontSize], ["var(--field-h)", "var(--set-r)", "var(--set-text)"]);
  assert.deepEqual(sides(s, "padding"), ["0px", "var(--u-4)", "0px", "var(--set-input-pad)"]);
  box.click();
  const list = sel.querySelector('[role="listbox"]');
  assert.ok(list, "the press opens no list");
  assert.equal(box.getAttribute("aria-expanded"), "true");
  const items = [...list.children];
  assert.deepEqual(items.map((item) => item.getAttribute("aria-selected")), ["true", "false", "false"]);
  assert.equal(items[1].querySelector(".set-opt__hint").textContent, "밝은 색");
  assert.ok(items[0].classList.contains("set-opt--hi"), "the list does not highlight the chosen value");
  assert.equal(style(items[0]).height, "var(--field-h)");
  key(box, "ArrowDown");
  assert.ok(items[1].classList.contains("set-opt--hi"), "↓ does not move the highlight");
  assert.deepEqual(scrolled.at(-1), ["밝음밝은 색", "nearest"], "the highlighted option is not scrolled into the list");
  key(box, "Escape");
  assert.equal(sel.querySelector('[role="listbox"]'), null, "Escape does not close the list");
  assert.equal(shownValue("mode"), "dark", "a key that moves the highlight changed the value");
});

test("Enter on the highlighted option of Select runs its command and closes the list", async () => {
  const sel = place(sc.select({ key: "mode", options: [["dark", "어두움"], ["light", "밝음"]], now: "dark" }));
  const box = sel.querySelector("button");
  key(box, "ArrowDown");
  key(box, "ArrowDown");
  key(box, "Enter");
  await settled();
  assert.equal(shownValue("mode"), "light", "Enter does not choose the highlighted option");
  assert.equal(box.getAttribute("aria-expanded"), "false", "the choice does not close the list");
});

// The box of Select is connected to the command of its options, as the mygo shell binds its trigger, so the audit of the tab lists no
// Select (docs/spec/exposure.md#user-interface), and a chosen option runs that command once.
test("the box of Select is connected to the command of its options and a choice runs it once", async () => {
  const { audit } = await import("../commands.js");
  const sel = place(sc.select({ key: "mode", options: [["dark", "어두움"], ["light", "밝음"]], now: "dark", label: "모드" }));
  assert.deepEqual(audit(tab), [], "the audit lists the box of Select");
  const box = sel.querySelector("button");
  const runs = [];
  const watch = (e) => runs.push(e);
  box.click();
  const items = [...sel.querySelector('[role="listbox"]').children];
  assert.equal(items[1].dataset.command, undefined, "an option keeps a command of its own beside the box");
  box.addEventListener("settings-choose", watch);
  items[1].click();
  await settled();
  assert.equal(runs.length, 1, "the choice did not reach the box once");
  assert.equal(shownValue("mode"), "light", "the choice does not run the command of the box");
});

test("Text of an address shows its error line under the field and runs no command for an invalid value", () => {
  const before = shownValue("home");
  const field = place(sc.text({ key: "home", kind: "address", now: "" }));
  const input = field.querySelector("input");
  assert.equal(input.dataset.expose, "core.settings-tab.text");
  assert.ok(input.classList.contains("set-input--mono"), "an address is not in the fixed-width font");
  const line = field.querySelector('[data-expose="core.settings-tab.text-error"]');
  assert.equal(line.textContent, "", "an empty address shows an error");
  input.value = "ftp://x";
  input.dispatchEvent(new window.Event("change", { bubbles: true }));
  assert.equal(line.textContent, "http:// 또는 https:// 로 시작");
  assert.equal(input.value, "ftp://x", "the field drops the typed text");
  assert.equal(input.getAttribute("aria-invalid"), "true");
  // The line stands u-2 under the field (margin-top of .c-help); jsdom reads no shorthand of a var(), so the rule is read as declared.
  assert.deepEqual([style(line).fontSize, declared(".set-help", "margin")], ["var(--set-text-help)", "var(--u-2) 0 0 0"]);
  assert.equal(shownValue("home"), before, "an invalid address was stored");
  assert.throws(() => sc.text({ key: "home", kind: "mail" }), /text kind mail of home is not text, address or secret/);
});

test("Number is the stepper of the design with its unit, and an entry moves into the range", () => {
  const num = place(sc.number({ key: "size", now: 13, min: 10, max: 20, unit: "px", label: "글자 크기" }));
  assert.equal(num.dataset.expose, "core.settings-tab.stepper");
  const [down, rule, unit, up] = num.children;
  const input = rule.firstChild;
  assert.deepEqual([down.dataset.expose, input.dataset.expose, unit.textContent, up.dataset.expose], ["core.settings-tab.step", "core.settings-tab.number-value", "px", "core.settings-tab.step"]);
  assert.deepEqual(JSON.parse(up.dataset.params), { key: "size", value: 14, scope: "common" });
  assert.deepEqual([style(num).height, style(down).width, style(input).width], ["var(--field-h)", "var(--w-step)", "var(--w-step-number)"]);
  // The box is a group labelled by the label of its setting, and the number a spin button, the input of the type number.
  assert.deepEqual([num.getAttribute("role"), num.getAttribute("aria-label"), input.type], ["group", "글자 크기", "number"]);
  input.value = "99";
  input.dispatchEvent(new window.Event("change"));
  assert.equal(input.value, "99", "an entry above the range is kept as typed, for the store to refuse");
  const top = place(sc.number({ key: "size", now: 20, min: 10, max: 20 }));
  assert.equal(top.lastChild.disabled, true, "+ at the maximum is enabled");
  assert.throws(() => sc.number({ key: "size", now: 30, min: 10, max: 20 }), /not an integer from 10 to 20/);
});

test("Slider has its value box of the design beside the range, and the box follows the drag", () => {
  const sl = place(sc.slider({ key: "gap", now: 12, min: 0, max: 32, step: 1, unit: "px", label: "통로" }));
  const [range, boxWrap] = sl.children;
  assert.equal(style(sl).gap, "var(--set-slider-gap)");
  // The box is controlsSliderValueBox, a group of the design width w-number-box, and its value the spin button controlsSliderValue.
  assert.equal(style(boxWrap).width, "var(--w-number-box)");
  assert.deepEqual([boxWrap.getAttribute("role"), boxWrap.dataset.expose], ["group", "core.settings-tab.number-box"]);
  const box = boxWrap.querySelector("input");
  assert.deepEqual([box.dataset.expose, box.type, box.disabled], ["core.settings-tab.number-value", "number", false]);
  assert.equal(boxWrap.querySelector(".set-unit").textContent, "px");
  assert.equal(range.style.getPropertyValue("--fill-to"), "37.5%");
  range.value = "16";
  range.dispatchEvent(new window.Event("input"));
  assert.equal(box.value, "16", "the box does not follow the drag");
  assert.throws(() => sc.slider({ key: "gap", now: 1, min: 4, max: 4, step: 1, unit: "px" }), /min 4, which is not below max 4/);
});

test("Search has the icon, the field and the shortcut hint of the design", () => {
  const find = place(sc.search({ placeholder: "설정 검색", kbd: "⌘F", command: "core.settings-tab.find" }));
  const input = find.querySelector("input");
  assert.equal(input.dataset.command, "core.settings-tab.find");
  assert.equal(input.dataset.value, "query");
  // The box holds the icon, the field and the hint in a row (F1987-7.87); settings-search-design.test.mjs holds its padding and its gap.
  assert.deepEqual([find.dataset.expose, find.dataset.key], ["core.settings-tab.search-box", "core.settings-tab.find"]);
  assert.deepEqual([...find.children].map((child) => child.className), ["set-search-icon", "set-search-input", "set-kbd"]);
  const kbd = find.querySelector(".set-kbd");
  assert.deepEqual([kbd.textContent, style(kbd).height], ["⌘F", "var(--set-kbd-h)"]);
});

// The Search of the design is an input of type text (.c-search): the design draws no clear control, so the end of the field holds
// only the hint. Escape empties a field with a text, as it empties a search field of the browser.
test("Search is a text input without a clear control, and Escape empties it", () => {
  const find = place(sc.search({ placeholder: "설정 검색", kbd: "⌘F", command: "core.settings-tab.find" }));
  const input = find.querySelector("input");
  assert.equal(input.type, "text");
  const typed = [];
  input.addEventListener("input", () => typed.push(input.value));
  input.value = "term";
  input.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
  assert.deepEqual([input.value, typed], ["", [""]]);
  input.dispatchEvent(new window.KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
  assert.deepEqual(typed, [""], "Escape on an empty search runs the search again");
});

test("the searches of 설치됨 and 찾아보기 are the Search of the design", async () => {
  for (const [page, name] of [["installed", "core.settings-tab.search"], ["browse", "core.settings-tab.browse-search"]]) {
    await ctx.run("core.settings-tab.nav", { page });
    const input = document.querySelector(`[data-expose="${name}"]`);
    assert.ok(input, `the page ${page} has no search ${name}`);
    assert.equal(input.parentElement.classList.contains("set-search-c"), true, `the search of ${page} is not the Search of the design`);
    assert.equal(input.type, "text");
  }
});

// The set card is the .set-row of the design: set-card-pad-y by set-card-pad-x, the column gap set-card-gap, set-card-r round, on the
// background with the rule border, and the rail border while the set is edited.
test("SetList draws each set as the set card of the design", () => {
  const set = { id: "one", title: "하나", layout: "list", sections: [] };
  const plain = style(place(sc.setRow({ set, usedBy: [] })));
  assert.deepEqual([...sides(plain, "padding"), plain.columnGap, plain.borderRadius, plain.backgroundColor],
    ["var(--set-card-pad-y)", "var(--set-card-pad-x)", "var(--set-card-pad-y)", "var(--set-card-pad-x)", "var(--set-card-gap)", "var(--set-card-r)", "var(--bg)"]);
  assert.equal(place(sc.setRow({ set, usedBy: [], editing: true })).classList.contains("set-set--on"), true);
  // The lines of the body stand set-card-line-gap apart (.set-meta and .miss-note have the margin 6 of the design), and the head holds
  // the name, the badge and the users set-card-name-gap apart (.set-n).
  const row = place(sc.setRow({ set, usedBy: [] }));
  assert.equal(style(row.querySelector(".set-set__body")).rowGap, "var(--set-card-line-gap)");
  assert.equal(style(row.querySelector(".set-set__head")).columnGap, "var(--set-card-name-gap)");
  // The DOM of the tests computes no border color from a custom property, so the rules state the colors.
  const sheet = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  const rule = (selector) => sheet.match(new RegExp(`\\n${selector.replace(".", "\\.")} \\{([^}]*)\\}`))?.[1] ?? "";
  assert.match(rule(".set-set"), /border-color: var\(--rule\);/);
  assert.match(rule(".set-set--on"), /border-color: var\(--rail\);/);
});

// The head of the page installed is the toolbar of the design: one wrapping line of the Search set-tool-search-w wide, the filter as the Segmented
// core.settings-tab.filter, whose choices run core.settings-tab.filter, and the button core.settings-tab.plugins.update-all after the free room (docs/spec/settings.md#plugins).
test("the head of 설치됨 is the toolbar with the Search and the Segmented filter", async () => {
  await ctx.run("core.settings-tab.nav", { page: "installed" });
  const tool = document.querySelector(".set-tool");
  assert.ok(tool, "the page 설치됨 has no toolbar");
  const s = style(tool);
  assert.deepEqual([s.display, s.flexWrap], ["flex", "wrap"]);
  // The toolbar is settingsPluginTool of the spec, whose rule writes the gap and the padding as shorthands: u-4 apart, u-6 under it.
  const rule = readFileSync(new URL("../settings.css", import.meta.url), "utf8").match(/(?:^|\n)\.set-tool\{([^}]*)\}/)?.[1] ?? "";
  assert.match(rule, /gap:var\(--u-4\)/);
  assert.match(rule, /padding:0 0 var\(--u-6\) 0/);
  const search = tool.querySelector(":scope > .set-tool__search");
  assert.ok(search?.querySelector(":scope > .set-search-c"), "the place of the search holds no search");
  assert.equal(style(search).width, "var(--set-tool-search-w)");
  const filter = tool.querySelector(":scope > .set-segmented");
  assert.equal(filter?.getAttribute("aria-label"), "거르기");
  // The free room is the element set-tool__fill after the filter, so the buttons after it end at the end of the line.
  const fill = tool.querySelector(":scope > .set-tool__fill");
  assert.ok(fill, "the toolbar has no free room");
  assert.ok([...tool.children].indexOf(fill) > [...tool.children].indexOf(filter), "the free room does not follow the filter");
  const choices = [...filter.querySelectorAll("button")];
  assert.deepEqual(choices.map((el) => [el.dataset.expose, el.dataset.command, JSON.parse(el.dataset.params).filter]),
    ["all", "active", "disabled", "updates", "problems"].map((name) => ["core.settings-tab.filter", "core.settings-tab.filter", name]));
  assert.equal(choices.filter((el) => el.getAttribute("aria-checked") === "true").length, 1);
  assert.equal([...document.querySelectorAll(".set-row__name")].some((el) => el.textContent === "거르기"), false, "the filter keeps a row 거르기");
});

test("Order draws one row per item with ↑ and ↓ that write the whole order", () => {
  const list = place(sc.order({ key: "sidebarOrder", now: ["left", "right", "top", "bottom"], labels: { left: "왼쪽", right: "오른쪽", top: "위", bottom: "아래" } }));
  // The order is one card, and its rows are the list of the card; the caller places the card (docs/spec/settings.md#order-rows).
  assert.equal(list.classList.contains("set-order"), true);
  const rows = [...list.querySelectorAll(".set-order-row")];
  assert.deepEqual(rows.map((row) => row.querySelector(".set-order-row__label").textContent), ["왼쪽", "오른쪽", "위", "아래"]);
  assert.equal(style(rows[0]).height, "var(--set-order-row-h)");
  const [up, down] = rows[1].querySelectorAll("button");
  assert.deepEqual([up.getAttribute("aria-label"), down.getAttribute("aria-label")], ["오른쪽 위로", "오른쪽 아래로"]);
  assert.deepEqual(JSON.parse(up.dataset.params).value, ["right", "left", "top", "bottom"]);
  assert.equal(rows[0].querySelector("button").disabled, true, "the first row has ↑");
  assert.equal(rows[3].querySelectorAll("button")[1].disabled, true, "the last row has ↓");
});

test("Theme draws one swatch per theme in the colors of the mode, and the chosen one is marked", () => {
  const themes = ctx.settings.THEMES;
  const grid = place(sc.theme({ themes, now: themes[1].name, mode: "dark" }));
  assert.equal(grid.children.length, themes.length);
  const chosen = grid.children[1];
  assert.equal(chosen.getAttribute("aria-checked"), "true");
  assert.equal(chosen.dataset.command, "core.settings.theme");
  assert.equal(chosen.querySelector(".set-theme__label").textContent, themes[1].name);
  assert.equal(style(chosen.querySelector(".set-theme__pv")).height, "var(--theme-box-h)");
  assert.equal(style(grid).gap, "var(--theme-grid-gap)");
});

// The box is settingsStatusList: a list named by the label of its item, which clips its rows to its corner and draws the rule line
// between two rows; every row is the element core.settings-tab.status-row (F1987-8.83).
test("Status draws one row per part with the badge column, the title over the path and the action", () => {
  const list = place(sc.status({ label: "연동 상태", rows: [{ key: "mcp", badge: { text: "다름", tone: "warn", icon: "badge-warn" }, title: "MCP 등록", path: "~/.claude.json",
    action: { label: "고치기", command: "core.setup.check", expose: "core.settings-tab.setup-install" } },
  { key: "skill", badge: { text: "설치됨", tone: "ok" }, title: "스킬", path: "~/.claude/skills" }] }));
  assert.deepEqual([list.className, list.getAttribute("role"), list.getAttribute("aria-label")], ["set-status", "list", "연동 상태"]);
  assert.equal(style(list).overflow, "hidden");
  const row = list.firstChild;
  assert.deepEqual([...list.children].map((each) => each.dataset.expose), ["core.settings-tab.status-row", "core.settings-tab.status-row"]);
  // The columns of .integ-row (78px, minmax(0,1fr), auto) are the parts of settingsStatusRow: the badge column of set-status-badge-w,
  // the body that takes the rest of the line and shrinks to nothing, and the action at its own width.
  assert.equal(style(row).display, "flex");
  assert.equal(style(row.querySelector(".set-status__row__badge")).width, "var(--set-status-badge-w)");
  assert.deepEqual([declared(".set-status__row__body", "flex"), declared(".set-status__row__body", "min-width")], ["1 1 0", "0"]);
  assert.equal(row.querySelector(".set-status__row__path").textContent, "~/.claude.json");
  const fix = row.querySelector("button");
  assert.deepEqual([fix.textContent, fix.dataset.expose, fix.dataset.size === "sm"], ["고치기", "core.settings-tab.setup-install", true]);
});

// The box of the rows is a list named by the label of its item, in every host, so a reader announces the rows as one named list
// (docs/spec/settings.md#controls).
test("Status is a list named by the label of its item", () => {
  const list = place(sc.status({ label: "에이전트 설정", rows: [{ key: "mcp", badge: { text: "설치됨", tone: "ok" }, title: "MCP 등록", path: "~/.claude.json" }] }));
  assert.deepEqual([list.getAttribute("role"), list.getAttribute("aria-label")], ["list", "에이전트 설정"]);
});

// A control of the status names the command that it runs with its params, so a check reads which setting and scope the control writes
// (docs/spec/settings.md#status).
test("the status of the tab reports the command of a control with its name and params", async () => {
  place(sc.button({ label: "프로젝트", command: "core.settings-tab.scope", params: { scope: "project" }, expose: "core.settings-tab.scope", key: "scope" }));
  const found = (await ctx.status("core.settings-tab")).controls.find((item) => item.name === "core.settings-tab.scope" && item.label === "프로젝트");
  assert.ok(found, "the status lists no scope control");
  assert.deepEqual(found.command, { name: "core.settings-tab.scope", params: { scope: "project" } });
});

// A control of the status says whether it is the primary button of its group (docs/spec/settings.md#status).
test("the status of the tab reports the primary button of a group as primary and every other control as not primary", async () => {
  const group = document.createElement("div");
  group.append(sc.button({ label: "모두 설치", variant: "primary", command: "core.settings.open", expose: "core.settings-tab.reopen" }),
    sc.button({ label: "되돌리기", variant: "ghost", command: "core.settings.open", expose: "core.settings-tab.undo" }));
  place(group);
  const { controls } = await ctx.status("core.settings-tab");
  assert.deepEqual(["모두 설치", "되돌리기"].map((label) => controls.find((item) => item.label === label)?.primary), [true, false]);
});

test("the status of the tab reports Select with its value and its option values", async () => {
  place(sc.select({ key: "mode", options: [["dark", "어두움"], ["light", "밝음"], ["system", "시스템 따름"]], now: "light" }));
  const found = (await ctx.status("core.settings-tab")).controls.find((item) => item.key === "mode" && item.options !== null);
  assert.ok(found, "the status lists no Select of mode");
  assert.deepEqual([found.name, found.value, found.label, found.options], ["core.settings-tab.choice", "light", "", ["dark", "light", "system"]]);
});

// Each segment group of the settings tab is the one Segmented: the choice of a setting of two or three values and the layout of the set
// editor are the box core.settings-tab.segmented of .set-segmented__b segments, each with its own
// element, and no module draws a second segment box (docs/spec/settings.md#controls).
test("the choice and the set layout are the Segmented, and no module draws a second segment box", async () => {
  const controls = await import("../settings-controls.js");
  const forms = [
    [controls.choice("focusInd", [["ring", "고리"], ["bar", "막대"]], "ring"), "core.settings-tab.choice"],
    [sc.setEditor({ set: { id: "s1", title: "세트", layout: "list", sections: [] }, remaining: [] }).querySelector('[role="radiogroup"]'), "core.settings-tab.layout"],
  ];
  for (const [box, expose] of forms) {
    assert.ok(box, `no segment box of ${expose}`);
    assert.equal(box.className, "set-segmented", `the segments of ${expose} stand in ${box.className}, not in the Segmented box`);
    assert.equal(box.dataset.expose, "core.settings-tab.segmented");
    const buttons = [...box.children];
    assert.ok(buttons.length >= 2 && buttons.every((b) => b.className === "set-segmented__b" && b.dataset.expose === expose),
      `the segments of ${expose} are ${buttons.map((b) => `${b.className}/${b.dataset.expose}`).join(", ")}`);
  }
  // The shape of the Segmented is drawn once, in the block of components-form.js that the generator writes from the components spec.
  for (const file of ["settings-controls.js", "components-pages.js", "settings-components.js", "settings-pages.js", "settings-sets.js", "components-form.js"]) {
    const source = readFileSync(new URL(`../${file}`, import.meta.url), "utf8");
    assert.doesNotMatch(source, /"set-seg[" ]/, `${file} draws a second segment box`);
    assert.equal(source.match(/className = "set-segmented";/g)?.length ?? 0, file === "components-form.js" ? 1 : 0, `${file} draws the Segmented box by hand`);
  }
});

// A Segmented gives each of its segments the element name of its call, so a page draws that name once per choice, and the exposure
// declares every such name many; a name without many answers element.rect with `element <name> has <n> elements`.
test("every element name that a Segmented draws is declared many", () => {
  const declared = new Map(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes.element
    .map((item) => [item.name, item.many === true]));
  const fallback = readFileSync(new URL("../settings-components.js", import.meta.url), "utf8")
    .match(/export function segmented\(\{[\s\S]*?\bexpose = "([^"]+)"/)?.[1];
  assert.ok(fallback, "the default element name of segmented is not found");
  const names = new Set();
  for (const file of ["settings-components.js", "settings-controls.js", "settings-declared.js", "settings-pages.js", "settings-plugins.js"]) {
    const source = readFileSync(new URL(`../${file}`, import.meta.url), "utf8");
    for (const match of source.matchAll(/(?<!function )\bsegmented\(\{/g)) {
      // The argument of the call ends at the brace that closes the one it opens.
      let depth = 0;
      let end = match.index + match[0].length - 1;
      for (; end < source.length; end++) {
        if (source[end] === "{") depth++;
        else if (source[end] === "}" && --depth === 0) break;
      }
      const argument = source.slice(match.index, end + 1);
      names.add(argument.match(/\bexpose: "([^"]+)"/)?.[1] ?? fallback);
    }
  }
  assert.ok(names.size >= 5, `the scan found only ${[...names].join(", ")}`);
  const single = [...names].filter((name) => declared.get(name) !== true);
  assert.deepEqual(single, [], `the exposure does not declare many for ${single.join(", ")}`);
});

// The dot of an enabled plugin is the element core.settings-tab.dot of the role img with the item of its menu entry and the in-use label,
// and it is the design's 6 points square, the step u-3 of settingsMenuDot (docs/spec/settings.md#menu).
test("the dot of an enabled plugin is the element core.settings-tab.dot of its item, 6 points square", () => {
  const dot = place(sc.settingsMenuDotElement(document, { name: "core.settings-tab.dot", label: "사용 중", item: "plugin:card" }));
  assert.equal(dot.dataset.expose, "core.settings-tab.dot");
  assert.equal(dot.dataset.key, "plugin:card");
  assert.equal(dot.getAttribute("role"), "img");
  assert.equal(dot.getAttribute("aria-label"), "사용 중");
  assert.equal(chrome["set-dot"], undefined);
  assert.equal(style(dot).width, "var(--u-3)");
  assert.equal(style(dot).height, "var(--u-3)");
});

test("Text of kind secret is a masked field that shows no value", () => {
  const field = place(sc.text({ key: "tty.token", kind: "secret", now: "stored-value" }));
  const input = field.querySelector("input");
  assert.equal(input.type, "password", "the secret field is not masked");
  assert.equal(input.value, "", "the masked field shows the stored value");
  assert.equal(input.dataset.expose, "core.settings-tab.secret");
  assert.equal(input.dataset.command, undefined, "the text of a secret field stores on change, not through its own command");
});

test("The secret row composes the masked field, the set and clear buttons and the stored state", () => {
  const row = place(sc.secretField({ key: "tty.token", plugin: "tty", state: "unset" }));
  const input = row.querySelector('[data-expose="core.settings-tab.secret"]');
  assert.equal(input.type, "password");
  assert.equal(input.dataset.command, "core.settings.secret.set", "Enter in the masked field does not run the set command");
  const buttons = [...row.querySelectorAll("button")];
  assert.deepEqual(buttons.map((b) => b.textContent.trim()), ["설정", "지우기"]);
  assert.equal(buttons[0].dataset.command, "core.settings.secret.set");
  assert.equal(buttons[1].dataset.command, "core.settings.secret.clear");
  const status = row.querySelector('[data-status="core.settings.secret"]');
  assert.equal(status.textContent.trim(), "설정 안 됨", "an unset key shows the unset state");
  assert.equal(place(sc.secretField({ key: "tty.token", plugin: "tty", state: "set" })).querySelector('[data-status="core.settings.secret"]').textContent.trim(), "설정됨");
});
