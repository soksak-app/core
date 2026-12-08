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
