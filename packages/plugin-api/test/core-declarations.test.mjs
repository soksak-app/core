// The core option of the manifest reader checks the theme tokens, icon names and shortcut commands of core's declarations.
// Without the option, a plugin's theme default is refused and its icon and shortcut names are left to sok at install.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { validateManifest } from "../index.js";

const surface = { composition: { kind: "view", page: "ui/page.html" } };
const manifest = (items) => ({
  id: "probe", maker: "soksak", name: "Probe", description: "Sample.", surface, mark: "P", icon: "<svg></svg>",
  settings: [{ id: "probe", label: "Probe", description: "Probe settings.", sections: [{ id: "main", label: "Main", description: "Main section.", items }] }],
});
const core = {
  themes: [
    { name: "a", shape: { r: "10px", gap: "12px", font: "mono" }, dark: { rail: "#111", focus: "#222" }, light: { rail: "#333", focus: "#444" } },
    { name: "b", shape: { r: "8px", gap: "10px", font: "sans" }, dark: { rail: "#555", focus: "#666" }, light: { rail: "#777", focus: "#888" } },
  ],
  icons: { "settings-look": "<circle/>" },
  shortcuts: ["core.home.search.focus"],
};
const themeDefault = (token) => manifest([{ component: "Theme", key: "tint", label: "Tint", default: { theme: token } }]);
const button = (extra) => manifest([{ component: "Button", label: "Run", command: "core.run", ...extra }]);
const search = (shortcut) => manifest([{ component: "Search", label: "Find", command: "core.find", shortcut }]);

test("a core theme default names a token that every theme declares", () => {
  assert.doesNotThrow(() => validateManifest(themeDefault("r"), { core }));
  assert.doesNotThrow(() => validateManifest(themeDefault("rail"), { core }));
});

test("a core theme default is refused when one theme does not declare the token", () => {
  const partial = { ...core, themes: [core.themes[0], { ...core.themes[1], shape: { r: "8px" } }] };
  assert.throws(() => validateManifest(themeDefault("gap"), { core: partial }),
    /theme token gap is not declared by every theme of the catalog/);
});

test("a theme default is refused without the core option", () => {
  assert.throws(() => validateManifest(themeDefault("r")), /theme default is core-only/);
});

test("an icon name is resolved against the icon map of core with the core option", () => {
  assert.doesNotThrow(() => validateManifest(button({ icon: "settings-look" }), { core }));
  assert.throws(() => validateManifest(button({ icon: "no-such" }), { core }),
    /icon no-such is not in the icon map of workbench.json/);
});

test("a segmented icon map is resolved against the icon map of core with the core option", () => {
  const segmented = (icon) => manifest([{ component: "Segmented", key: "view", label: "View", default: "a",
    values: [{ value: "a", label: "A" }, { value: "b", label: "B" }], icons: { a: icon, b: "settings-look" } }]);
  assert.doesNotThrow(() => validateManifest(segmented("settings-look"), { core }));
  assert.throws(() => validateManifest(segmented("no-such"), { core }), /icon no-such is not in the icon map of workbench.json/);
});

test("a shortcut is resolved against the command of an entry of shortcuts.json with the core option", () => {
  assert.doesNotThrow(() => validateManifest(search("core.home.search.focus"), { core }));
  assert.throws(() => validateManifest(search("core.no.such"), { core }),
    /shortcut core.no.such is not the command of an entry of shortcuts.json/);
});

test("without the core option, icon and shortcut names are not resolved by the reader", () => {
  assert.doesNotThrow(() => validateManifest(button({ icon: "no-such" })));
  assert.doesNotThrow(() => validateManifest(search("core.no.such")));
});

test("a core keyed item takes a theme default in place of its value, whatever the component", () => {
  const number = manifest([{ component: "Number", key: "gap", label: "Gap", min: 0, max: 48, unit: "px", default: { theme: "gap" } }]);
  const select = manifest([{ component: "Select", key: "font", label: "Font", default: { theme: "font" },
    values: [{ value: "a", label: "A" }, { value: "b", label: "B" }, { value: "c", label: "C" }, { value: "d", label: "D" }] }]);
  assert.doesNotThrow(() => validateManifest(number, { core }));
  assert.doesNotThrow(() => validateManifest(select, { core }));
  assert.throws(() => validateManifest(number), /theme default is core-only/);
});

const accountList = (commands) => manifest([{ component: "AccountList", label: "Accounts", source: "accounts", commands }]);
const coreAccounts = ["core.accounts.add", "core.accounts.remove", "core.accounts.login", "core.accounts.login-cancel", "core.accounts.logout"];

const setupStatus = (commands) => manifest([{ component: "SetupStatus", label: "Setup", source: "core.setup", commands }]);
const coreSetup = ["core.setup.check", "core.setup.install", "core.setup.change"];

test("a SetupStatus names by position its check, install and change commands, which the core option declares", () => {
  assert.doesNotThrow(() => validateManifest(setupStatus(coreSetup), { core: { ...core, commands: coreSetup } }));
  assert.throws(() => validateManifest(setupStatus(coreSetup.slice(0, 2)), { core: { ...core, commands: coreSetup } }), /component SetupStatus needs the three commands check, install and change/);
  assert.throws(() => validateManifest(setupStatus(coreSetup), { core: { ...core, commands: coreSetup.slice(0, 2) } }),
    /command 3 core\.setup\.change is not a declared command/);
});

test("an AccountList names by position commands that the core option declares", () => {
  assert.doesNotThrow(() => validateManifest(accountList(coreAccounts), { core: { ...core, commands: coreAccounts } }));
  assert.throws(() => validateManifest(accountList(coreAccounts), { core: { ...core, commands: coreAccounts.slice(0, 3) } }),
    /command 4 core\.accounts\.login-cancel is not a declared command/);
  assert.throws(() => validateManifest(accountList([...coreAccounts, "core.accounts.rename"]), { core: { ...core, commands: [...coreAccounts, "core.accounts.rename"] } }),
    /component AccountList needs the five commands add, remove, login, login-cancel and logout/);
});

const titledPage = (extra) => ({ ...manifest([]), settings: [{ id: "probe", label: "Probe", description: "Probe settings.", ...extra, sections: [{ id: "main", label: "Main", description: "Main section.", items: [] }] }] });

test("a core page takes its head title, which is required with the core option", () => {
  assert.doesNotThrow(() => validateManifest(titledPage({ title: "Probe title" }), { core, corePages: true }));
  assert.throws(() => validateManifest(titledPage({}), { core, corePages: true }), /page probe: title must be 1 to 40 characters/);
});

// The head title of a core page counts Unicode scalar values: the limit "settings.page.title" of docs/spec/cases/text-lengths.json
// with the letter a and with its character outside the basic plane (docs/spec/settings.md#declarations).
test("the head title of a core page holds its limit in characters", () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/text-lengths.json", import.meta.url), "utf8"));
  const { min, max } = cases.limits.find((limit) => limit.name === "settings.page.title");
  const read = (title) => validateManifest(titledPage({ title }), { core, corePages: true });
  for (const character of ["a", cases.character]) {
    assert.doesNotThrow(() => read(character.repeat(max)), `a title of ${max} of ${character}`);
    assert.throws(() => read(character.repeat(max + 1)), /title must be 1 to 40 characters/, `a title of ${max + 1} of ${character}`);
  }
  assert.throws(() => read("a".repeat(min - 1)), /title must be 1 to 40 characters/);
});

test("a plugin page takes no head title", () => {
  assert.throws(() => validateManifest(titledPage({ title: "Probe title" })), /unknown field title/);
});

// The shortcuts flag of an Order draws the shortcut line and reset line of the workspace sidebar, so the core option accepts it only as a boolean.
const sideOrder = (extra) => manifest([{ component: "Order", key: "sidebarOrder", label: "Sidebar order", default: ["left", "right", "top", "bottom"],
  rowControls: [{ select: "sidebar-sets", prefix: "" }, "toggle"], ...extra }]);

test("the shortcuts flag of an Order is accepted as true or false with the core option", () => {
  assert.doesNotThrow(() => validateManifest(sideOrder({ shortcuts: true }), { core }));
  assert.doesNotThrow(() => validateManifest(sideOrder({ shortcuts: false }), { core }));
});

test("the shortcuts flag of an Order that is not a boolean is refused with the core option", () => {
  assert.throws(() => validateManifest(sideOrder({ shortcuts: "yes" }), { core }), /shortcuts must be true or false/);
});

test("without the core option, the shortcuts flag is an unknown field", () => {
  assert.throws(() => validateManifest(sideOrder({ shortcuts: true })), /unknown field shortcuts/);
});

// The validator fills each optional member of a settings item with its declared default, so a renderer reads the member without a fallback.
test("the validator fills the optional members of a settings item with their declared defaults", () => {
  const [button] = validateManifest(manifest([{ component: "Button", label: "Run", command: "core.run" }])).settings[0].sections[0].items;
  assert.deepEqual([button.variant, button.size, button.icon], ["secondary", "md", null]);
  const [text] = validateManifest(manifest([{ component: "Text", key: "name", label: "Name", kind: "text", maxLength: 8, default: "a" }])).settings[0].sections[0].items;
  assert.equal(text.placeholder, null);
  const [number] = validateManifest(manifest([{ component: "Number", key: "gap", label: "Gap", default: 1, min: 0, max: 9 }])).settings[0].sections[0].items;
  assert.deepEqual([number.step, number.unit], [1, ""]);
  const declared = manifest([{ component: "Button", label: "Run", command: "core.run" }]);
  validateManifest(declared);
  assert.equal("variant" in declared.settings[0].sections[0].items[0], false, "the validator leaves the caller's manifest unchanged");
});
