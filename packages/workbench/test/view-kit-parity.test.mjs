// The view component kit (@soksak/plugin-api/ui) draws the objects that the settings components of the workbench draw
// (docs/spec/plugins.md#view-component-kit): for the same props each kit component and its settings component draw the same elements,
// classes, text and accessible names, and the two differ only in the attributes that bind a command and name an element, which belong
// to the document that draws them. The icons are the same markup, and the surface of the kit takes the text of the settings tab.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { createBinder } from "@soksak/plugin-api";
import { DESIGN_ICON_NAMES, ICON_NAMES, UI_STYLE, createUi, designIcon as kitDesignIcon, icon as kitIcon } from "@soksak/plugin-api/ui";

const { window } = new JSDOM("<!doctype html><head></head><body></body>", { url: "https://example.test/", pretendToBeVisual: true });
globalThis.window = window;
globalThis.document = window.document;
window.Element.prototype.scrollIntoView ??= function scrollIntoView() {};
const { registry } = await import("../exposure.js");
// The core declarations, so the components that run a command of core, such as the undo button of a Toast, bind it, and the fixture command
// and element that the compared components name.
const exposes = JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes;
registry.declare("core", {
  status: exposes.status,
  commands: [...exposes.commands, { name: "core.fixture.run", description: "Runs.", params: { type: "object" }, result: {} }],
  element: [...exposes.element, { name: "core.fixture.part", description: "A part." }],
});
const sc = await import("../settings-components.js");
const controls = await import("../settings-controls.js");
const { contextIcons, declaredIcons, designIcon, icon } = await import("../icons.js");
const ui = createUi({ root: document, binder: createBinder(() => null, { check: () => {} }), report: (error) => { throw error; } });
const RUN = { command: "core.fixture.run", expose: "core.fixture.part" };

// The attributes that bind a command or name an element, which each document writes for its own commands and names.
const BINDING = new Set(["data-expose", "data-key", "data-set", "data-row", "data-group", "data-command", "data-params", "data-value",
  "data-select-command", "data-select-params", "data-options", "data-status"]);

/** The drawn object of el without its binding attributes: the tag, the sorted other attributes, and the children in order. */
function drawn(el) {
  if (el.nodeType === window.Node.TEXT_NODE) return el.textContent;
  const attributes = [...el.attributes].filter(({ name }) => !BINDING.has(name)).map(({ name, value }) => `${name}=${value}`).sort();
  return { tag: el.tagName, attributes, children: [...el.childNodes].map(drawn) };
}

const same = (core, kit, what) => assert.deepEqual(drawn(kit), drawn(core), `the kit draws ${what} unlike core`);

test("Link of the kit draws the Link of core and runs core.url.open with its address and target", () => {
  same(sc.link({ text: "로그인 페이지", url: "https://sign.test/a", expose: RUN.expose }), ui.Link({ text: "로그인 페이지", url: "https://sign.test/a", expose: RUN.expose }), "the Link");
  const link = ui.Link({ text: "열기", url: "https://sign.test/b", target: "split:right", expose: RUN.expose });
  assert.equal(link.dataset.command, "core.url.open");
  assert.deepEqual(JSON.parse(link.dataset.params), { url: "https://sign.test/b", target: "split:right" });
  const event = new window.MouseEvent("click", { bubbles: true, cancelable: true });
  link.dispatchEvent(event);
  assert.equal(event.defaultPrevented, true, "the press of a Link navigated the document");
});

test("Button and IconButton of the kit draw the Button of core for each variant, size, icon, icon-only form and disabled state", () => {
  for (const variant of ["primary", "secondary", "ghost", "danger"]) {
    for (const size of ["md", "sm"]) {
      const props = { label: "보내기", variant, size, icon: "settings-plus", title: "보낸다" };
      same(sc.button({ ...props, ...RUN }), ui.Button({ ...props, ...RUN }), `the ${variant} ${size} Button`);
      same(sc.button({ ...props, iconOnly: true, disabled: true, ...RUN }), ui.Button({ ...props, iconOnly: true, disabled: true, ...RUN }), `the icon-only ${variant} ${size} Button`);
    }
  }
  same(controls.iconButton("settings-close", "닫기", { ...RUN, params: {} }), ui.IconButton({ icon: "settings-close", label: "닫기", ...RUN }), "the IconButton");
});

// The toggle of a tab overlay is one component for the card head of the page and the head of a layer (docs/spec/plugins.md#tab-overlays).
test("OverlayToggle of the kit draws the overlay toggle of a card head, hidden and shown", async () => {
  const { overlayToggle } = await import("../components-card.js");
  assert.equal(typeof ui.OverlayToggle, "function", "the kit has no OverlayToggle");
  for (const shown of [false, true]) {
    const core = overlayToggle("LOG", shown);
    assert.equal(core.className, "set-overlay-toggle", "the card head toggle is not the toggle of the kit");
    same(core, ui.OverlayToggle({ label: "LOG", shown, ...RUN }), `the OverlayToggle ${shown}`);
  }
});

test("Toggle, Segmented and Select of the kit draw the controls of core", () => {
  for (const now of [true, false]) {
    same(sc.toggle({ key: "auto", now, label: "자동", disabled: !now, command: "core.fixture.run" }), ui.Toggle({ now, label: "자동", disabled: !now, ...RUN }), `the Toggle ${now}`);
  }
  const options = [["list", "목록"], ["tabs", "탭"]];
  same(sc.segmented({ key: "layout", options, now: "tabs", icons: { list: "settings-sets" }, label: "배치", command: "core.fixture.run", expose: "core.fixture.part" }),
    ui.Segmented({ options, now: "tabs", icons: { list: "settings-sets" }, label: "배치", ...RUN }), "the Segmented");
  const choices = [["s", "작게"], ["m", "보통", "기본"], ["l", "크게"]];
  const core = sc.select({ key: "size", options: choices, now: "m", label: "크기", command: "core.fixture.run", expose: "core.fixture.part" });
  const kit = ui.Select({ options: choices, now: "m", label: "크기", ...RUN });
  same(core, kit, "the closed Select");
  document.body.append(core, kit);
  for (const select of [core, kit]) select.querySelector(".set-select").dispatchEvent(new window.MouseEvent("click", { bubbles: true }));
  assert.ok(kit.querySelector(".set-pop"), "the kit Select opens no list");
  // The list stands at the box, whose place is the data of the layout; jsdom places both boxes at the origin.
  same(core, kit, "the open Select with its list");
  core.remove();
  kit.remove();
});

test("Text of the kit draws the Text of core, with its error line", () => {
  same(sc.text({ key: "name", now: "a", placeholder: "이름", maxLength: 40, label: "이름", command: "core.fixture.run" }),
    ui.Text({ now: "a", placeholder: "이름", maxLength: 40, label: "이름", ...RUN }), "the Text");
  const core = sc.text({ key: "code", now: "x", mono: true, label: "코드", command: "core.fixture.run", validate: () => "틀렸다" });
  const kit = ui.Text({ now: "x", mono: true, label: "코드", validate: () => "틀렸다", ...RUN });
  assert.equal(kit.querySelector(".set-help").textContent, "틀렸다");
  same(core, kit, "the refused Text with its message");
});

test("Badge and Chip of the kit draw the Badge and the Chip of core", () => {
  for (const tone of ["ok", "warn", "err", "acc", "neutral"]) {
    same(sc.badge({ text: "3", tone, icon: "badge-ok", title: "셋" }), ui.Badge({ text: "3", tone, icon: "badge-ok", title: "셋" }), `the ${tone} Badge`);
  }
  same(sc.chip({ text: "src", remove: { command: "core.fixture.run", params: {} } }),
    ui.Chip({ text: "src", remove: { ...RUN, label: "src 빼기" } }), "the removable Chip");
  same(sc.chip({ text: "files", missing: "files 플러그인 필요" }), ui.Chip({ text: "files", missing: "files 플러그인 필요" }), "the missing Chip");
});

test("Choice of the kit draws the Choice of core, the current choice and another, with and without a description", () => {
  for (const current of [true, false]) {
    for (const description of [null, "설명"]) {
      same(sc.choiceRow({ text: "Opus 5.5", current, description, ...RUN }), ui.Choice({ text: "Opus 5.5", current, description, ...RUN }),
        `the ${current ? "current" : "other"} Choice${description === null ? "" : " with a description"}`);
    }
  }
  same(sc.choiceRow({ text: "모델", current: false, label: "쓰기", ...RUN }), ui.Choice({ text: "모델", current: false, label: "쓰기", ...RUN }), "the Choice with a label");
});

test("Value of the kit draws the Value of core, the read-only value of a row, in the text font and in the mono font", () => {
  for (const mono of [false, true]) {
    same(sc.value({ text: "claude-haiku-5-5", mono }), ui.Value({ text: "claude-haiku-5-5", mono }), `the ${mono ? "mono " : ""}Value`);
  }
});

test("Section, Row, Caption, Toast and KeyLine of the kit draw the components of core, and a folded Section draws the fold of core", () => {
  const rowOf = (make) => make({ label: "모델", description: "답하는 모델", badges: [ui.Badge({ text: "기본" })], extras: [ui.Badge({ text: "x" })],
    control: ui.Badge({ text: "값" }) });
  same(controls.row({ label: "모델", description: "답하는 모델", badges: [sc.badge({ text: "기본" })], extras: [sc.badge({ text: "x" })], control: sc.badge({ text: "값" }) }),
    rowOf(ui.Row), "the Row");
  same(controls.row({ label: "넓게", wide: true, indent: true }), ui.Row({ label: "넓게", wide: true, indent: true }), "the wide Row");
  same(sc.section({ label: "세션", description: "열린 세션", rows: [controls.row({ label: "a" })] }),
    ui.Section({ label: "세션", description: "열린 세션", rows: [ui.Row({ label: "a" })] }), "the Section");
  same(sc.section({ content: sc.caption("내용"), after: [sc.caption("뒤")] }), ui.Section({ content: ui.Caption({ text: "내용" }), after: [ui.Caption({ text: "뒤" })] }),
    "the Section of a content");
  for (const folded of [false, true]) {
    const core = sc.section({ label: "도구", rows: [controls.row({ label: "a" })],
      fold: { folded, command: "core.fixture.run", expose: "core.fixture.part", end: [sc.badge({ text: "12" })], summary: sc.caption("12개") } });
    const kit = ui.Section({ label: "도구", rows: [ui.Row({ label: "a" })],
      fold: { folded, ...RUN, end: [ui.Badge({ text: "12" })], summary: ui.Caption({ text: "12개" }) } });
    // Each document names the box of a fold for itself, and the head of each fold controls its own box, settingsFoldBox.
    for (const section of [core, kit]) {
      const box = section.querySelector(".set-fold-box");
      assert.equal(section.querySelector(".set-fold").getAttribute("aria-controls"), box.id);
      section.querySelector(".set-fold").setAttribute("aria-controls", "box");
      box.id = "box";
    }
    same(core, kit, `the ${folded ? "folded" : "open"} Section`);
  }
  same(sc.caption("도움말", { help: true }), ui.Caption({ text: "도움말", help: true }), "the help Caption");
  same(sc.toast({ text: "저장했다" }), ui.Toast({ text: "저장했다", actions: [ui.Button({ label: "되돌리기", variant: "ghost", size: "sm", ...RUN })] }), "the Toast");
  same(sc.keyLine([["⌘K", "찾기"]], [sc.badge({ text: "b" })]), ui.KeyLine({ pairs: [["⌘K", "찾기"]], controls: [ui.Badge({ text: "b" })] }), "the KeyLine");
});

test("the icons of the kit are the core icons and the design icons of the workbench, by the same names and markup", () => {
  assert.deepEqual(ICON_NAMES, Object.keys(contextIcons));
  for (const name of ICON_NAMES) assert.equal(kitIcon(name), icon(name), `the core icon ${name}`);
  assert.deepEqual(DESIGN_ICON_NAMES, Object.keys(declaredIcons));
  for (const name of DESIGN_ICON_NAMES) assert.equal(kitDesignIcon(name), designIcon(name), `the design icon ${name}`);
});

test("the surface of the kit takes the text of the settings tab: its color, font and size, and the line height and word break of the page", () => {
  const settings = readFileSync(new URL("../settings.css", import.meta.url), "utf8");
  const app = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  const declarations = (css, selector) => {
    const body = css.replace(/\/\*[\s\S]*?\*\//g, "").match(new RegExp(`\\n${selector.replace(/[.]/g, "\\.")} \\{\\n([^}]*)\\}`))[1];
    return Object.fromEntries(body.split(";").map((line) => line.trim()).filter(Boolean).map((line) => line.split(/:\s*/)));
  };
  const surface = declarations(UI_STYLE, ".set-surface");
  // The tab is settingsTab, whose generated rule stands on one line.
  const tabRule = settings.match(/\n\.settings-tab\{([^}]*)\}/)[1];
  const tab = Object.fromEntries(tabRule.split(";").filter(Boolean).map((line) => line.split(/:\s*/)));
  for (const property of ["color", "font-family", "font-size"]) assert.equal(surface[property], tab[property], `the surface ${property}`);
  const body = app.match(/\nbody\{margin:0;([^}]*)\}/)[1];
  assert.match(body, /word-break:keep-all/);
  assert.match(body, /font:var\(--size\)\/var\(--line-height\) var\(--font\)/);
  assert.equal(surface["line-height"], "var(--line-height)");
  assert.equal(surface["word-break"], "keep-all");
});
