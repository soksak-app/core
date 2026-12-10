// The renderer of a declared settings page (docs/spec/settings.md#declarations): a page draws its sections in order, each with its
// boundary label and description, and each item with the component that it names, in the row grid of the design. A component outside
// the component set refuses the page with an error that names the page, the section, the item and the component.
import assert from "node:assert/strict";
import test from "node:test";
import { startSettingsTab } from "./support/settings-tab-window.mjs";

await startSettingsTab(null, { wireCase: "settings-declared-page" });
const sheet = await import("../settings-declared.js");
const { declaredPage } = sheet;
const { setSecretRefusal } = await import("../settings-state.js");
const { notificationStore } = await import("../tab-reports.js");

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
  assert.equal(sections[0].querySelector(":scope > .set-group__desc").textContent, "보이는 값.");
  assert.equal(sections[1].querySelector(":scope > .set-group__desc"), null, "a section without a description draws one");
});

test("each item is a row with the control of its component", () => {
  const [look, work] = declaredPage(page);
  const rows = [...look.querySelectorAll(":scope > .set-box > .set-row-pad > :is(.set-row, .set-row-wide)")];
  assert.deepEqual(rows.map((el) => el.dataset.row), ["mode", "font", "gap", "size", "theme"]);
  assert.deepEqual(rows.map((el) => el.dataset.component), ["Segmented", "Select", "Slider", "Number", "Theme"]);
  const [mode, font, gap, size, theme] = rows;
  assert.deepEqual([...mode.querySelectorAll(".set-segmented > button")].map((el) => el.textContent), ["어두움", "밝음"]);
  assert.deepEqual(JSON.parse(font.querySelector(".set-select").dataset.options), ["mono-system", "jetbrains", "sf-mono", "menlo"]);
  const range = gap.querySelector('input[type="range"]');
  assert.deepEqual([range.min, range.max, range.step], ["0", "32", "1"]);
  assert.ok(size.querySelector('[data-expose="core.settings-tab.stepper"]'), "the Number item has no stepper");
  assert.ok(theme.classList.contains("set-row-wide"), "the Theme item does not take the whole row");
  // The Theme item draws the Theme of the component set, the one drawing of a theme swatch (docs/spec/settings.md#controls).
  assert.ok(theme.querySelector(".set-themes .set-theme .set-theme__label"), "the Theme item has no swatch grid of the component set");
  const dim = work.querySelector(".set-row");
  assert.equal(dim.querySelector(".set-row__name").textContent, "포커스 밖 흐리게");
  assert.equal(dim.querySelector(".set-row__desc").textContent, "포커스 밖 카드를 흐리게 한다.");
  assert.equal(dim.querySelector('[role="switch"]').dataset.set, "dim");
});

test("a component outside the component set refuses the page and names it", () => {
  const broken = { ...page, sections: [{ id: "look", label: "모양", items: [{ component: "Dropdown", key: "mode", label: "모드" }] }] };
  assert.throws(() => declaredPage(broken), { message: "settings page probe, section look, item 0: component Dropdown is not in the component set" });
});

// A Segmented whose values do not hold the shown value reports it as an error of the workbench and draws its group disabled with no
// radio checked, as the three hosts do (docs/spec/host-parity.md).
test("a choice component whose values do not hold the shown value reports it and draws its group disabled", () => {
  const broken = { ...page, sections: [{ id: "look", label: "모양", items: [{ component: "Segmented", key: "mode", label: "모드", values: [{ value: "a", label: "A" }, { value: "b", label: "B" }] }] }] };
  const [look] = declaredPage(broken);
  const radios = [...look.querySelectorAll('.set-segmented [role="radio"]')];
  assert.deepEqual(radios.map((el) => [el.textContent, el.disabled, el.getAttribute("aria-checked")]), [["A", true, "false"], ["B", true, "false"]]);
  assert.equal(notificationStore().textOf("workbench"), "controlsSegmented: now dark is no value of the options");
});

test("a page of every component of the set draws each item with its component", () => {
  const { registerSource } = sheet;
  registerSource("probe.badges", () => [{ label: "설치됨", tone: "ok" }, { label: "다름", tone: "warn" }]);
  registerSource("probe.status", () => ({ parts: [{ part: "mcp", file: "~/.claude.json", state: "missing", reason: "differs" }], running: null }));
  assert.throws(() => registerSource("probe.status", () => []), /settings source probe.status already has a reader/);
  const items = [
    { component: "Button", label: "모두 설치", variant: "primary", command: "core.settings.open" },
    { component: "Toggle", key: "dim", label: "흐리게" },
    { component: "Segmented", key: "mode", label: "모드", values: [{ value: "dark", label: "어두움" }, { value: "light", label: "밝음" }] },
    { component: "Select", key: "font", label: "폰트", values: [{ value: "mono-system", label: "시스템 고정폭" }, { value: "mono-jet", label: "JetBrains Mono" }, { value: "mono-d2coding", label: "D2Coding" }, { value: "sans-system", label: "시스템 기본" }] },
    { component: "Text", key: "home", kind: "address", label: "홈 주소" },
    { component: "Number", key: "size", label: "글자 크기", min: 10, max: 20, unit: "px" },
    { component: "Slider", key: "gap", label: "통로", min: 0, max: 32, step: 1, unit: "px" },
    { component: "Search", label: "설정 검색", command: "core.settings-tab.find" },
    { component: "Badge", label: "상태", source: "probe.badges" },
    { component: "Chip", label: "칩", values: [{ value: "dom", label: "DOM" }], command: "core.settings.open" },
    { component: "Order", key: "sidebarOrder", label: "순서" },
    { component: "Theme", key: "theme", label: "테마" },
    { component: "Status", label: "연동", source: "probe.status", commands: ["core.setup.check"] },
  ];
  const [section] = sheet.declaredPage({ id: "sheet", label: "시트", sections: [{ id: "all", label: "전부", items }] });
  const rows = [...section.querySelectorAll(":scope > .set-box > .set-row-pad > :is(.set-row, .set-row-wide)")];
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
  assert.ok(rows[10].classList.contains("set-row-wide"), "Order does not take the whole row");
  assert.ok(part(11, ".set-themes .set-theme"), "Theme");
  assert.equal(part(12, ".set-status__row .set-badge").textContent, "다름");
  assert.equal(part(12, ".set-status__row button").dataset.command, "core.setup.check");
  const missing = { id: "sheet", label: "시트", sections: [{ id: "all", label: "전부", items: [{ component: "Badge", label: "상태", source: "probe.none" }] }] };
  assert.throws(() => sheet.declaredPage(missing), { message: "settings page sheet, section all, item 0: settings source probe.none has no reader" });
});

// A choice whose shown value equals its warnIf draws the warning line of its warn text under the control, and no other value draws it
// (docs/spec/settings.md#declarations).
const { shownValue } = await import("../settings-state.js");
const warnPage = (warnIf) => ({
  id: "warned", label: "경고", description: "경고 시험.",
  sections: [{ id: "look", label: "모양", items: [{
    component: "Segmented", key: "mode", label: "모드", values: [{ value: "dark", label: "어두움" }, { value: "light", label: "밝음" }], warnIf, warn: "모든 member가 확인 없이 명령을 실행한다.",
  }] }],
});

test("a choice whose shown value equals warnIf draws its warning line under the control", () => {
  const shown = shownValue("mode");
  const other = shown === "dark" ? "light" : "dark";
  // The line is the generated controlsHelpLine, whose text part takes the warn tone (set-help__text--warn).
  const warned = declaredPage(warnPage(shown))[0].querySelectorAll(".set-help__text--warn");
  assert.equal(warned.length, 1, `the shown value ${shown} draws ${warned.length} warning lines`);
  assert.equal(warned[0].textContent, "모든 member가 확인 없이 명령을 실행한다.");
  assert.equal(declaredPage(warnPage(other))[0].querySelectorAll(".set-help__text--warn").length, 0, "another value draws a warning line");
});

// A Text item of kind secret draws the secret row of its plugin: the masked field, the buttons and the stored state of its key
// (docs/spec/settings.md#secret-settings). The key of a command is the key without its plugin.
test("a Text item of kind secret draws the secret row of its plugin", () => {
  const [section] = sheet.declaredPage({ id: "sheet", label: "시트", sections: [{ id: "keys", label: "키", items: [{ component: "Text", key: "tty.token", kind: "secret", label: "토큰" }] }] });
  const row = section.querySelector(":scope > .set-box > .set-row-pad > :is(.set-row, .set-row-wide)");
  assert.equal(row.dataset.component, "Text");
  const input = row.querySelector('[data-expose="core.settings-tab.secret"]');
  assert.equal(input.type, "password", "the secret field is not masked");
  assert.equal(input.dataset.command, "core.settings.secret.set");
  const buttons = [...row.querySelectorAll("button")];
  assert.deepEqual(buttons.map((b) => b.dataset.command), ["core.settings.secret.set", "core.settings.secret.clear"]);
  assert.deepEqual(JSON.parse(buttons[1].dataset.params), { plugin: "tty", key: "token" });
});

// A platform without a keychain refuses each keychain call with `not implemented on <os>`; once a call answered that refusal, every secret
// row draws its field and both buttons disabled, and its description line shows the refusal in place of the declared description
// (docs/spec/settings.md#secret-settings).
test("a secret row is disabled with the refusal of a platform without a keychain", () => {
  const draw = () => {
    const [section] = sheet.declaredPage({ id: "sheet", label: "시트", sections: [{ id: "keys", label: "키",
      items: [{ component: "Text", key: "tty.token", kind: "secret", label: "토큰", description: "API 토큰." }] }] });
    return section.querySelector(":scope > .set-box > .set-row-pad > :is(.set-row, .set-row-wide)");
  };
  const controls = (row) => [row.querySelector('[data-expose="core.settings-tab.secret"]'), ...row.querySelectorAll("button")];
  const description = (row) => row.querySelector(".set-row__label").textContent;
  const enabled = draw();
  assert.deepEqual(controls(enabled).map((el) => el.disabled), [false, false, false]);
  assert.match(description(enabled), /API 토큰\./);
  setSecretRefusal("not implemented on linux");
  try {
    const refused = draw();
    assert.deepEqual(controls(refused).map((el) => el.disabled), [true, true, true]);
    assert.match(description(refused), /not implemented on linux/);
    assert.doesNotMatch(description(refused), /API 토큰/);
  } finally {
    setSecretRefusal(null);
  }
});
