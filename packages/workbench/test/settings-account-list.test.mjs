// The AccountList component of the account group of a plugin: one row per account with its identifier, kind, login state, captions, error
// and buttons, the new account row with the error of its identifier, and the five commands by position (docs/spec/settings.md#plugin-page).
import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { accountList, instantText } from "../settings-account-list.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

const COMMANDS = ["core.accounts.add", "core.accounts.remove", "core.accounts.login", "core.accounts.login-cancel", "core.accounts.logout"];
const KINDS = [{ value: "claude", label: "Claude Code" }, { value: "codex", label: "Codex" }];
const PARAMS = (account) => ({ plugin: "agents", id: account.id });

function fixture(t) {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  return dom.window.document;
}

/** Mounts the rows and the new account row of a list into the body and returns the list result. */
function mount(document, options) {
  const list = accountList({ commands: COMMANDS, params: PARAMS, kinds: KINDS, plugin: "agents", ...options });
  for (const el of list.rows) document.body.append(el);
  document.body.append(list.fresh);
  return list;
}

const rowOf = (document, id) => document.querySelector(`[data-account="${id}"]`);
const commandOf = (el, command) => el.querySelector(`[data-command="${command}"]`);
const buttonOf = (el, label) => [...el.querySelectorAll("button")].find((button) => button.textContent === label);
const account = (fields) => ({ id: "work", kind: "claude", login: false, until: null, source: null, running: false, usage: [], error: null, ...fields });

test("an account row shows its identifier, its kind value with the label as tooltip, and the login badge", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account()], draft: { id: "", kind: null } });
  const row = rowOf(document, "work");
  assert.equal(row.querySelector(".set-account__name").textContent, "work");
  assert.equal(row.querySelector(".set-account__kind").textContent, "claude");
  assert.equal(row.querySelector(".set-account__kind").title, "Claude Code");
  const state = row.querySelector(".set-badge");
  assert.equal(state.textContent, "로그인 안 됨");
  assert.equal(state.dataset.tone, "neutral", "a logged-out account shows its state with the neutral tone");
});

test("a logged-in account shows 로그인됨 with the ok tone, its expiry, its source and its usage captions", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ login: true, until: "2026-12-01T09:00:00+09:00", source: "환경 인증", usage: [{ label: "5시간", used: 42, resets: null }] })],
    draft: { id: "", kind: null } });
  const row = rowOf(document, "work");
  const state = row.querySelector(".set-badge");
  assert.equal(state.textContent, "로그인됨");
  assert.equal(state.dataset.tone, "ok");
  const captions = [...row.querySelectorAll(".set-caption")].map((el) => el.textContent);
  assert.deepEqual(captions, [`${instantText("2026-12-01T09:00:00+09:00")}까지`, "환경 인증", "5시간 42%"]);
});

test("the error of a failed status run is drawn inline in its row", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ error: "account work: account-status printed no JSON" })], draft: { id: "", kind: null } });
  assert.ok(rowOf(document, "work").textContent.includes("account work: account-status printed no JSON"), "the error is not drawn in the row");
});

test("a logged-out account has the button 로그인 bound to the third command", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account()], draft: { id: "", kind: null } });
  assert.equal(commandOf(rowOf(document, "work"), "core.accounts.login").textContent, "로그인");
});

test("a logged-in account has 로그아웃 bound to the fifth command, the close button to the second, and no rename", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ login: true })], draft: { id: "", kind: null } });
  const row = rowOf(document, "work");
  assert.equal(buttonOf(row, "로그아웃").dataset.command, "core.accounts.logout");
  assert.equal(buttonOf(row, "이름 변경"), undefined, "an account row draws the button 이름 변경");
  assert.equal(commandOf(row, "core.accounts.remove").getAttribute("aria-label") ?? commandOf(row, "core.accounts.remove").title, "work 계정 제거");
});

test("a running login shows 취소 bound to the fourth command", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ running: true })], draft: { id: "", kind: null } });
  assert.equal(buttonOf(rowOf(document, "work"), "취소").dataset.command, "core.accounts.login-cancel");
});

test("the add button of the new account row is disabled while the identifier is empty", (t) => {
  const document = fixture(t);
  const { fresh } = mount(document, { accounts: [], draft: { id: "", kind: null } });
  const add = buttonOf(fresh, "추가");
  assert.ok(add, "the button 추가 is missing");
  assert.equal(add.disabled, true);
  assert.equal(add.dataset.command, "core.accounts.add");
});

test("the add button sends the plugin with the identifier and the kind of the new row once a valid identifier is typed", (t) => {
  const document = fixture(t);
  const { fresh, error } = mount(document, { accounts: [], draft: { id: "work", kind: "codex" } });
  const add = buttonOf(fresh, "추가");
  assert.equal(add.disabled, false);
  assert.equal(add.dataset.command, "core.accounts.add");
  assert.deepEqual(JSON.parse(add.dataset.params), { plugin: "agents", id: "work", kind: "codex" });
  assert.equal(error, null);
});

test("an identifier outside the form or held by an account disables 추가 and gives its error line with the warn icon", (t) => {
  const document = fixture(t);
  for (const [id, text] of [["Work", "소문자, 숫자, _ - 만 쓸 수 있다."], ["a.b", "소문자, 숫자, _ - 만 쓸 수 있다."], ["a".repeat(41), "소문자, 숫자, _ - 만 쓸 수 있다."], ["work", "이미 있는 식별자다."]]) {
    const { fresh, error, help } = accountList({ commands: COMMANDS, params: PARAMS, kinds: KINDS, plugin: "agents", accounts: [account()], draft: { id, kind: null } });
    assert.equal(buttonOf(fresh, "추가").disabled, true, `추가 is enabled for ${id}`);
    assert.equal(error, text, `the error of ${id}`);
    assert.equal(help.textContent, text, `the error line of ${id}`);
    assert.ok(help.querySelector("svg"), `the error line of ${id} draws no warn icon`);
  }
  for (const id of ["a", "new_account-2", "a".repeat(40)]) {
    assert.equal(accountList({ commands: COMMANDS, params: PARAMS, kinds: KINDS, plugin: "agents", accounts: [account()], draft: { id, kind: null } }).error, null, `${id} is refused`);
  }
  assert.ok(document);
});

test("a list without five commands is refused with the count", () => {
  assert.throws(() => accountList({ accounts: [], kinds: KINDS, commands: [...COMMANDS, "core.accounts.rename"], params: PARAMS, plugin: "agents",
    draft: { id: "", kind: "claude" } }), /five commands/);
});

test("the source of a login is the element core.settings-tab.account-source of its row", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ login: true, until: "2026-12-01T09:00:00+09:00", source: "환경 인증" })], draft: { id: "", kind: null } });
  const source = rowOf(document, "work").querySelector('[data-expose="core.settings-tab.account-source"]');
  assert.ok(source, "the source caption of the account row has no element core.settings-tab.account-source");
  assert.equal(source.textContent, "환경 인증");
});

// Custom providers (F2176-2, docs/spec/plugins.md#custom-providers): a provider account shows its key state, a masked key field with the Set and
// Clear buttons in place of the login, and its model rows with + and remove; the new account row lists the providers after the kinds.
const PROVIDERS = [
  { id: "mesh-claude", label: "AI Mesh (Claude Code)", interface: "claude", base: "https://ai-mesh.24x365.online" },
  { id: "mesh-codex", label: "AI Mesh (Codex)", interface: "codex", base: "https://ai-mesh.24x365.online" },
];
const provided = (fields) => account({ id: "mesh", kind: "mesh-claude", provider: "mesh-claude", key: "unset", login: null, models: [], ...fields });

test("a provider account shows 키 없음 and a masked key field with 설정 and 지우기, and no login button", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [provided()], providers: PROVIDERS, draft: { id: "", kind: null } });
  const row = rowOf(document, "mesh");
  assert.equal(row.querySelector(".set-account__kind").title, "AI Mesh (Claude Code)");
  assert.equal(row.querySelector('[data-expose="core.settings-tab.account-state"]').textContent, "키 없음");
  const field = row.querySelector('[data-expose="core.settings-tab.account-key"]');
  assert.equal(field.type, "password");
  assert.equal(field.value, "");
  assert.equal(buttonOf(row, "설정").dataset.command, "core.accounts.key-set");
  assert.equal(buttonOf(row, "지우기").dataset.command, "core.accounts.key-clear");
  assert.equal(buttonOf(row, "로그인"), undefined, "a provider account draws a login button");
});

test("the model rows of a provider account draw the alias select, the model field, the remove button and the error line, and + adds a row", (t) => {
  const document = fixture(t);
  const models = [{ alias: "haiku", model: "claude-haiku-4.5", error: null }, { alias: "haiku", model: "claude-sonnet-5", error: "이미 있는 별칭이다." }];
  mount(document, { accounts: [provided({ key: "set", models })], providers: PROVIDERS, draft: { id: "", kind: null } });
  const row = rowOf(document, "mesh");
  assert.equal(row.querySelector('[data-expose="core.settings-tab.account-state"]').textContent, "키 설정됨");
  const lines = [...row.querySelectorAll('[data-expose="core.settings-tab.account-model"]')];
  assert.equal(lines.length, 2);
  assert.equal(lines[1].dataset.item, "2");
  const alias = lines[0].querySelector('[data-expose="core.settings-tab.account-model-alias"]');
  assert.deepEqual(JSON.parse(alias.dataset.options), ["opus", "sonnet", "haiku", "fast"]);
  assert.equal(lines[0].querySelector('[data-expose="core.settings-tab.account-model-name"]').value, "claude-haiku-4.5");
  assert.equal(commandOf(lines[1], "core.accounts.model-remove").getAttribute("aria-label"), "2번 줄 제거");
  assert.deepEqual(JSON.parse(commandOf(lines[1], "core.accounts.model-remove").dataset.params), { plugin: "agents", id: "mesh", row: 2 });
  assert.ok(row.textContent.includes("이미 있는 별칭이다."), "the error line of the second row is not drawn");
  // The icon is the plus of the add button, so its text holds none (docs/spec/cases/account-model-add.json).
  const { button } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/account-model-add.json", import.meta.url), "utf8"));
  const add = row.querySelector(`[data-expose="${button.element}"]`);
  assert.equal(add.textContent, button.text);
  assert.equal(add.dataset.command, button.command);
  assert.equal(add.querySelectorAll("svg").length, 1, "the add button draws its plus icon once");
});

test("a codex provider row takes its alias in a text field, and the new account row shows a key field only for a provider", (t) => {
  const document = fixture(t);
  const models = [{ alias: "fast", model: "gpt-5.6-luna", error: null }];
  const list = mount(document, { accounts: [provided({ kind: "mesh-codex", provider: "mesh-codex", models })], providers: PROVIDERS, draft: { id: "x", kind: "mesh-codex" } });
  const alias = rowOf(document, "mesh").querySelector('[data-expose="core.settings-tab.account-model-alias"]');
  assert.equal(alias.tagName, "INPUT");
  assert.equal(alias.value, "fast");
  const kind = list.fresh.querySelector('[data-expose="core.settings-tab.account-kind"][data-options]');
  assert.deepEqual(JSON.parse(kind.dataset.options), ["claude", "codex", "mesh-claude", "mesh-codex"]);
  assert.equal(list.fresh.querySelector('[data-expose="core.settings-tab.account-new-key"]').type, "password");
  document.body.replaceChildren();
  const plain = mount(document, { accounts: [], providers: PROVIDERS, draft: { id: "x", kind: "claude" } });
  assert.equal(plain.fresh.querySelector('[data-expose="core.settings-tab.account-new-key"]'), null);
});
