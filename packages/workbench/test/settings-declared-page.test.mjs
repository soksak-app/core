// The renderer of a declared settings page (docs/spec/settings.md#declarations): a page draws its sections in order, each with its
// boundary label and description, and each item with the component that it names, in the row grid of the design. A component outside
// the component set refuses the page with an error that names the page, the section, the item and the component.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null);
const sheet = await import("../settings-declared.js");
const { declaredPage } = sheet;

const page = {
  id: "probe", label: "시험", description: "선언 시험.",
  sections: [
    {
      id: "look", label: "모양", description: "보이는 값.",
      items: [
        { component: "Segmented", key: "mode", label: "모드", values: [{ value: "dark", label: "어두움" }, { value: "light", label: "밝음" }] },
        { component: "Select", key: "font", label: "폰트", values: [{ value: "mono-system", label: "시스템 고정폭" }, { value: "jetbrains", label: "JetBrains Mono" }, { value: "sf-mono", label: "SF Mono" }, { value: "menlo", label: "Menlo" }] },
        { component: "Slider", key: "gap", label: "통로", min: 0, max: 32, step: 1, unit: "px" },
        { component: "Number", key: "size", label: "글자 크기", min: 10, max: 20, unit: "px" },
        { component: "Theme", key: "theme", label: "테마" },
      ],
    },
    {
      id: "work", label: "동작",
      items: [{ component: "Toggle", key: "dim", label: "포커스 밖 흐리게", description: "포커스 밖 카드를 흐리게 한다." }],
    },
  ],
};

test("a declared page draws its sections in order with their boundary labels", () => {
  const sections = declaredPage(page);
  assert.deepEqual(sections.map((el) => el.dataset.group), ["look", "work"]);
  assert.deepEqual(sections.map((el) => el.querySelector(".set-group__name").textContent), ["모양", "동작"]);
  assert.equal(sections[0].querySelector(":scope > .set-caption").textContent, "보이는 값.");
  assert.equal(sections[1].querySelector(":scope > .set-caption"), null, "a section without a description draws one");
});

test("each item is a row with the control of its component", () => {
  const [look, work] = declaredPage(page);
  const rows = [...look.querySelectorAll(":scope > .set-box > .set-row")];
  assert.deepEqual(rows.map((el) => el.dataset.row), ["mode", "font", "gap", "size", "theme"]);
  assert.deepEqual(rows.map((el) => el.dataset.component), ["Segmented", "Select", "Slider", "Number", "Theme"]);
  const [mode, font, gap, size, theme] = rows;
  assert.deepEqual([...mode.querySelectorAll(".set-segmented > button")].map((el) => el.textContent), ["어두움", "밝음"]);
  assert.deepEqual(JSON.parse(font.querySelector(".set-select").dataset.options), ["mono-system", "jetbrains", "sf-mono", "menlo"]);
  const range = gap.querySelector('input[type="range"]');
  assert.deepEqual([range.min, range.max, range.step], ["0", "32", "1"]);
  assert.ok(size.querySelector('[data-expose="core.settings-tab.stepper"]'), "the Number item has no stepper");
  assert.ok(theme.classList.contains("set-row--wide"), "the Theme item does not take the whole row");
  assert.ok(theme.querySelector(".set-themes"), "the Theme item has no swatch grid");
  const dim = work.querySelector(".set-row");
  assert.equal(dim.querySelector(".set-row__name").textContent, "포커스 밖 흐리게");
  assert.equal(dim.querySelector(".set-caption").textContent, "포커스 밖 카드를 흐리게 한다.");
  assert.equal(dim.querySelector('[role="switch"]').dataset.set, "dim");
});

test("a component outside the component set refuses the page and names it", () => {
  const broken = { ...page, sections: [{ id: "look", label: "모양", items: [{ component: "Dropdown", key: "mode", label: "모드" }] }] };
  assert.throws(() => declaredPage(broken), { message: "settings page probe, section look, item 0: component Dropdown is not in the component set" });
});

test("a choice component whose values do not hold the shown value refuses the page", () => {
  const broken = { ...page, sections: [{ id: "look", label: "모양", items: [{ component: "Segmented", key: "mode", label: "모드", values: [{ value: "a", label: "A" }, { value: "b", label: "B" }] }] }] };
  assert.throws(() => declaredPage(broken), /settings page probe, section look, item 0: .*dark/);
});

test("a page of every component of the set draws each item with its component", async () => {
  // The sources are statuses, read through the path of every status reader.
  const list = { type: "array", items: { type: "object" } };
  ctx.registry.declare("core", { status: [{ name: "core.probe.badges", description: "Badges.", schema: list },
    { name: "core.probe.status", description: "Parts.", schema: list }, { name: "core.probe.text", description: "Text.", schema: { type: "string" } }], commands: [], element: [] });
  ctx.registry.status("core.probe.badges", () => [{ label: "설치됨", tone: "ok" }, { label: "다름", tone: "warn" }], () => () => {});
  ctx.registry.status("core.probe.status", () => [{ id: "mcp", label: "MCP 등록", path: "~/.claude.json", state: "differs" }], () => () => {});
  ctx.registry.status("core.probe.text", () => "text", () => () => {});
  const items = [
    { component: "Button", label: "모두 설치", variant: "primary", command: "core.settings.open" },
    { component: "Toggle", key: "dim", label: "흐리게" },
    { component: "Segmented", key: "mode", label: "모드", values: [{ value: "dark", label: "어두움" }, { value: "light", label: "밝음" }] },
    { component: "Select", key: "font", label: "폰트", values: [{ value: "mono-system", label: "시스템 고정폭" }, { value: "mono-sf", label: "SF Mono" }, { value: "mono-jet", label: "JetBrains Mono" }, { value: "sans-system", label: "시스템 비례" }] },
    { component: "Text", key: "home", kind: "address", label: "홈 주소" },
    { component: "Number", key: "size", label: "글자 크기", min: 10, max: 20, unit: "px" },
    { component: "Slider", key: "gap", label: "통로", min: 0, max: 32, step: 1, unit: "px" },
    { component: "Search", label: "설정 검색", command: "core.settings-tab.find" },
    { component: "Badge", label: "상태", source: "core.probe.badges" },
    { component: "Chip", label: "칩", values: [{ value: "dom", label: "DOM" }], command: "core.settings.open" },
    { component: "Order", key: "sidebarOrder", label: "순서" },
    { component: "Theme", key: "theme", label: "테마" },
    { component: "Status", label: "연동", source: "core.probe.status", commands: ["core.setup.check"] },
  ];
  const declared = { id: "sheet", label: "시트", sections: [{ id: "all", label: "전부", items }] };
  // The first draw starts to follow the sources, whose values arrive after it; the next draw shows them.
  sheet.declaredPage(declared);
  await new Promise((resolve) => window.setTimeout(resolve, 0));
  const [section] = sheet.declaredPage(declared);
  const rows = [...section.querySelectorAll(":scope > .set-box > .set-row")];
  assert.deepEqual(rows.map((el) => el.dataset.component), items.map((item) => item.component));
  const part = (index, selector) => rows[index].querySelector(selector);
  assert.ok(part(0, '.set-btn[data-variant="primary"]'), "Button");
  assert.ok(part(1, '.set-toggle[role="switch"]'), "Toggle");
  assert.ok(part(2, ".set-segmented"), "Segmented");
  assert.ok(part(3, ".set-select"), "Select");
  assert.ok(part(4, ".set-text-w .set-input--mono"), "Text");
  assert.ok(part(5, ".set-stepper"), "Number");
  assert.ok(part(6, ".set-slider .set-num-w"), "Slider");
  assert.ok(part(7, ".set-search-c input"), "Search");
  assert.deepEqual([...rows[8].querySelectorAll(".set-badge")].map((el) => el.dataset.tone), ["ok", "warn"]);
  assert.equal(part(9, ".set-chip").textContent, "DOM");
  assert.equal(rows[10].querySelectorAll(".set-order-row").length, 4);
  assert.ok(rows[10].classList.contains("set-row--wide"), "Order does not take the whole row");
  assert.ok(part(11, ".set-themes"), "Theme");
  assert.equal(part(12, ".set-status__row .set-badge").textContent, "다름");
  assert.equal(part(12, ".set-status__row button").dataset.command, "core.setup.check");
  const unpublished = { id: "sheet", label: "시트", sections: [{ id: "all", label: "전부", items: [{ component: "Badge", label: "상태", source: "probe.none" }] }] };
  const [empty] = sheet.declaredPage(unpublished);
  assert.equal(empty.querySelectorAll(".set-badge").length, 0, "a source that no surface publishes draws an entry");
  const text = { id: "sheet", label: "시트", sections: [{ id: "all", label: "전부", items: [{ component: "Badge", label: "상태", source: "core.probe.text" }] }] };
  sheet.declaredPage(text);
  await new Promise((resolve) => window.setTimeout(resolve, 0));
  assert.throws(() => sheet.declaredPage(text), { message: 'settings page sheet, section all, item 0: settings source core.probe.text is "text", which is not a list' });
});
