// The renderer of a declared settings page (docs/spec/settings.md#declarations): a page draws its sections in order, each with its
// boundary label and description, and each item with the component that it names, in the row grid of the design. A component outside
// the component set refuses the page with an error that names the page, the section, the item and the component.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

await startSettingsTab(null);
const { declaredPage } = await import("../settings-declared.js");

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
  const rows = [...look.querySelectorAll(":scope > .set-row")];
  assert.deepEqual(rows.map((el) => el.dataset.row), ["mode", "font", "gap", "size", "theme"]);
  assert.deepEqual(rows.map((el) => el.dataset.component), ["Segmented", "Select", "Slider", "Number", "Theme"]);
  const [mode, font, gap, size, theme] = rows;
  assert.deepEqual([...mode.querySelectorAll(".set-seg > button")].map((el) => el.textContent), ["어두움", "밝음"]);
  assert.deepEqual([...font.querySelectorAll("select > option")].map((el) => el.textContent), ["시스템 고정폭", "JetBrains Mono", "SF Mono", "Menlo"]);
  const range = gap.querySelector('input[type="range"]');
  assert.deepEqual([range.min, range.max, range.step], ["0", "32", "1"]);
  assert.ok(size.querySelector('[data-expose="core.settings-tab.stepper"]'), "the Number item has no stepper");
  assert.ok(theme.classList.contains("set-row--wide"), "the Theme item does not take the whole row");
  assert.ok(theme.querySelector(".th-grid"), "the Theme item has no swatch grid");
  const dim = work.querySelector(".set-row");
  assert.equal(dim.querySelector(".set-row__name").textContent, "포커스 밖 흐리게");
  assert.equal(dim.querySelector(".set-caption").textContent, "포커스 밖 카드를 흐리게 한다.");
  assert.equal(dim.querySelector('input[type="checkbox"]').dataset.set, "dim");
});

test("a component outside the component set refuses the page and names it", () => {
  const broken = { ...page, sections: [{ id: "look", label: "모양", items: [{ component: "Dropdown", key: "mode", label: "모드" }] }] };
  assert.throws(() => declaredPage(broken), { message: "settings page probe, section look, item 0: component Dropdown is not in the component set" });
});

test("a choice component whose values do not hold the shown value refuses the page", () => {
  const broken = { ...page, sections: [{ id: "look", label: "모양", items: [{ component: "Segmented", key: "mode", label: "모드", values: [{ value: "a", label: "A" }, { value: "b", label: "B" }] }] }] };
  assert.throws(() => declaredPage(broken), /settings page probe, section look, item 0: .*dark/);
});
