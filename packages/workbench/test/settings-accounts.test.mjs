// The group Accounts of the plugin page of the settings tab (docs/spec/plugins.md#accounts, docs/spec/settings.md#plugin-page). The host calls
// are answered by the page-wire case settings-accounts-draw.
import assert from "node:assert/strict";
import test from "node:test";
import { selectPageWire } from "@soksak/runtime";
let startSettingsTab, openSettingsTab, declareAccountReplies;

const PATTERNS = [{ pattern: "[a-z]+" }, { pattern: "/.+" }];
const wire = selectPageWire("settings-accounts-draw");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ startSettingsTab, openSettingsTab, declareAccountReplies } = await import("./support/settings-tab-window.mjs"));
// The replies of the host calls of the test: the plugin state, the account homes and the two status runs (the first account is signed in).
declareAccountReplies(wire, [
  { result: { code: 0, stdout: "{\"login\":true,\"source\":\"환경 인증\",\"until\":\"2026-12-01T09:00:00+09:00\",\"usage\":[{\"label\":\"5시간\",\"used\":42,\"resets\":\"2026-11-26T15:00:00+09:00\"}]}\n", stderr: "", truncated: { stdout: false, stderr: false } } },
  { result: { code: 0, stdout: "{\"login\":false,\"source\":null,\"until\":null,\"usage\":[]}\n", stderr: "", truncated: { stdout: false, stderr: false } } },
]);

const shown = [];
const ctx = await startSettingsTab(null, {
  connect: false,
  setup: async () => {
    const { installEnvironment } = await import("../environment.js");
    const { configureData } = await import("../plugin-data.js");
    const entries = { agents: { accounts: { format: 1, value: [
      { id: "work", kind: "claude" }, { id: "personal", kind: "codex" },
    ] } } };
    configureData({ data: { get: () => ({}), set: async () => {}, plugin: { get: (plugin) => entries[plugin] ?? {}, put: async () => true } } });
    const refused = installEnvironment({
      runtime: "runtime",
      workspace: { focus: "main", grid: { root: { card: "main", tabs: [] } } },
      sidebars: { sets: [], links: [] },
    }, { plugins: [{ id: "agents", package: "@fixture/agents", version: "1.0.0", folder: "/installed/plugin", manifest: {
      id: "agents", name: "에이전트", maker: "soksak fixtures", description: "에이전트 정의.",
      sections: [{ id: "agents.list", name: "목록", height: "fill", composition: { kind: "view", page: "ui/list.html" } }],
      programs: Object.fromEntries(["account-status", "account-login", "account-logout"].map((name) => [name, { program: "plugin:bin/account.mjs", args: PATTERNS }])),
      data: { accounts: { schema: { type: "array" }, default: [], scope: "plugin" } },
      accounts: {
        kinds: [{ value: "claude", label: "Claude Code" }, { value: "codex", label: "Codex" }],
        programs: { status: "account-status", login: "account-login", logout: "account-logout" },
      },
    } }] });
    if (refused.length > 0) throw new Error(`fixture refused: ${refused.join(", ")}`);
  },
});
// The plugin list of the window comes from the host state, which the page reads when it starts (installed-plugins.js).
await (await import("../installed-plugins.js")).pluginOperations.refresh();
const { installAccountsExposure } = await import("../accounts-exposure.js");
installAccountsExposure({ showError: (plugin, text) => shown.push([plugin, text]), changed: () => ctx.core.redrawSettings() });
const settled = () => new Promise((resolve) => setImmediate(resolve));
const params = (el) => JSON.parse(el.dataset.params);

test("the plugin page draws a row per account in the order of the records, with its identifier and the buttons of its login", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  await settled();
  assert.deepEqual(shown, []);
  const rows = [...document.querySelectorAll('[data-expose="core.settings-tab.account"]')];
  assert.deepEqual(rows.map((row) => row.dataset.account), ["work", "personal"], "the rows are not in the order of the records");
  assert.equal(rows[0].querySelector(".set-account__name").textContent, "work", "the first row does not show the identifier of its account");
  assert.equal(rows[0].querySelector(".set-account__kind").textContent, "claude", "the kind value of the first row is not the kind value");
  assert.equal(rows[0].querySelector(".set-account__kind").title, "Claude Code", "the kind label is not the tooltip of the kind value");
  assert.equal(rows[0].querySelector(".set-badge").textContent, "로그인됨");
  assert.equal(rows[0].textContent.includes(`${(await import("../settings-account-list.js")).instantText("2026-12-01T09:00:00+09:00")}까지`), true, "the until caption of work is missing");
  assert.equal(rows[0].textContent.includes("환경 인증"), true, "the source caption of work is missing");
  assert.equal(rows[1].querySelector(".set-badge").textContent, "로그인 안 됨");
  const login = document.querySelector('[data-expose="core.settings-tab.account-login"]');
  assert.deepEqual([login.dataset.command, params(login)], ["core.accounts.login", { plugin: "agents", id: "personal" }]);
  const logout = document.querySelector('[data-expose="core.settings-tab.account-logout"]');
  assert.deepEqual([logout.dataset.command, params(logout)], ["core.accounts.logout", { plugin: "agents", id: "work" }]);
  const removes = [...document.querySelectorAll('[data-expose="core.settings-tab.account-remove"]')].map((el) => params(el).id);
  assert.deepEqual(removes, ["work", "personal"]);
  const add = document.querySelector('[data-expose="core.settings-tab.account-add"]');
  assert.deepEqual([add.dataset.command, params(add), add.disabled], ["core.accounts.add", { plugin: "agents", id: "", kind: "claude" }, true]);
});

test("the row shows its login as a badge, its kind value as a caption and its removal as an icon-only button titled with the identifier", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  const rows = new Map([...document.querySelectorAll('[data-expose="core.settings-tab.account"]')].map((row) => [row.dataset.account, row]));
  const first = rows.get("work");
  const badge = first.querySelector(".set-badge");
  assert.deepEqual([badge?.textContent, badge?.dataset.tone], ["로그인됨", "ok"], "the login of work is not a badge with tone ok");
  const removeFirst = first.querySelector('[data-expose="core.settings-tab.account-remove"]');
  assert.equal(removeFirst.title, "work 계정 제거", "the removal of work is not titled with its identifier");
  assert.equal(removeFirst.textContent, "", "the removal of work draws a text, want an icon only");
  const second = rows.get("personal");
  const badgeSecond = second.querySelector(".set-badge");
  assert.deepEqual([badgeSecond?.textContent, badgeSecond?.dataset.tone], ["로그인 안 됨", "neutral"], "the login of personal is not a badge with tone neutral");
  const loginSecond = second.querySelector('[data-expose="core.settings-tab.account-login"]');
  // The button of the component set marks its size with data-size (controlsButtonElement, settings.css `button.set-btn[data-size="sm"]`).
  assert.equal(loginSecond?.dataset.size, "sm", "the login button of personal is not the small button");
});

test("an account row has no rename", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  for (const name of ["account-edit", "account-edit-name", "account-save", "account-edit-cancel", "account-name"]) {
    assert.equal(document.querySelectorAll(`[data-expose="core.settings-tab.${name}"]`).length, 0, `the page draws core.settings-tab.${name}`);
  }
  const texts = [...document.querySelectorAll('[data-expose="core.settings-tab.account"] button')].map((el) => el.textContent);
  assert.equal(texts.includes("이름 변경"), false, "an account row draws the button 이름 변경");
  await assert.rejects(ctx.run("core.settings-tab.account-edit", { plugin: "agents", id: "work" }));
});

test("the new account form draws its identifier field in mono, its kind select and the primary button 추가 with the plus icon", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  const field = document.querySelector('[data-expose="core.settings-tab.account-id"]');
  assert.ok(field.classList.contains("set-input--mono"), "the identifier field is not in the mono font");
  const select = document.querySelector('[data-expose="core.settings-tab.account-kind"]');
  assert.ok(select.closest(".set-account-new__kind"), "the kind select has no settingsAccountKindBox wrapper");
  const add = document.querySelector('[data-expose="core.settings-tab.account-add"]');
  assert.ok(add.classList.contains("set-btn") && add.dataset.variant === "primary", "the button 추가 is not the primary Button of the component set");
  assert.ok(add.querySelector("svg"), "the button 추가 draws no plus icon");
});

test("the new account identifier and kind are kept in the state of the tab and refuse an undeclared kind", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  const add = () => document.querySelector('[data-expose="core.settings-tab.account-add"]');
  await ctx.run("core.settings-tab.account-id", { plugin: "agents", id: "new_1" });
  await ctx.run("core.settings-tab.account-kind", { plugin: "agents", kind: "codex" });
  assert.deepEqual([params(add()), add().disabled], [{ plugin: "agents", id: "new_1", kind: "codex" }, false]);
  const error = document.querySelector('[data-expose="core.settings-tab.text-error"][data-key="account-id:agents"]');
  assert.equal(error?.textContent, "", "a valid identifier shows an error");
  assert.equal(document.querySelector('[data-expose="core.settings-tab.account-id"]').placeholder, "새 계정 식별자");
  await ctx.run("core.settings-tab.account-id", { plugin: "agents", id: "" });
  assert.equal(add().disabled, true, "추가 is enabled for the empty identifier");
  await assert.rejects(ctx.run("core.settings-tab.account-kind", { plugin: "agents", kind: "gemini" }), /account kind gemini is not declared$/);
});

test("the account commands are refused outside a page of a plugin with accounts", async () => {
  await openSettingsTab(ctx);
  await ctx.run("core.settings-tab.plugin", { plugin: "agents" });
  await settled();
  await ctx.run("core.settings-tab.nav", { page: "look" });
  await assert.rejects(ctx.run("core.settings-tab.account-id", { plugin: "agents", id: "a" }), /no shown page lists the accounts of agents/);
  await wire.finish();
});
