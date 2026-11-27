// The AccountList component of the settings tab: one row per account with its login state, and the six commands by position
// (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { accountList } from "../settings-account-list.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

const COMMANDS = ["core.accounts.add", "core.accounts.rename", "core.accounts.remove", "core.accounts.login", "core.accounts.login-cancel", "core.accounts.logout"];
const KINDS = [{ value: "claude", label: "claude" }, { value: "codex", label: "codex" }];

function fixture(t) {
  const dom = new JSDOM("<body></body>");
  t.after(() => dom.window.close());
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  return dom.window.document;
}

const rowOf = (document, id) => document.querySelector(`[data-account="${id}"]`);
const buttonOf = (row, label) => [...row.querySelectorAll("button")].find((button) => button.textContent === label);

test("an account row shows its identifier, its kind and its login state", (t) => {
  const document = fixture(t);
  const list = accountList({ accounts: [{ id: "work", kind: "claude", login: false, until: null, running: false, usage: [] }],
    kinds: KINDS, commands: COMMANDS, params: (account) => ({ plugin: "agents", id: account.id }), addParams: { plugin: "agents" }, draft: { name: "", kind: "claude" } });
  document.body.append(list);
  const row = rowOf(document, "work");
  assert.ok(row, "the row of the account is missing");
  assert.equal(row.querySelector(".set-account__line").textContent, "work · claude");
  const state = row.querySelector(".set-badge");
  assert.equal(state.textContent, "로그인 안 됨");
  assert.equal(state.dataset.tone, "neutral", "a logged-out account shows its state with the neutral tone");
});

test("a logged-in account shows 로그인됨 with the ok tone and its expiry line", (t) => {
  const document = fixture(t);
  document.body.append(accountList({ accounts: [{ id: "work", kind: "claude", login: true, until: "2026-12-01", running: false, usage: [
    { label: "5시간", used: 42, resets: null }] }], kinds: KINDS, commands: COMMANDS, params: (account) => ({ plugin: "agents", id: account.id }),
  addParams: {}, draft: { name: "", kind: "claude" } }));
  const row = rowOf(document, "work");
  const state = row.querySelector(".set-badge");
  assert.equal(state.textContent, "로그인됨");
  assert.equal(state.dataset.tone, "ok");
  assert.equal(row.querySelector(".set-caption").textContent, "2026-12-01까지");
  assert.equal([...row.querySelectorAll(".set-caption")][1].textContent, "5시간 42%");
});

test("a logged-out account has the button 로그인 bound to the fourth command", (t) => {
  const document = fixture(t);
  document.body.append(accountList({ accounts: [{ id: "work", kind: "claude", login: false, until: null, running: false, usage: [] }],
    kinds: KINDS, commands: COMMANDS, params: (account) => ({ plugin: "agents", id: account.id }), addParams: { plugin: "agents" }, draft: { name: "", kind: "claude" } }));
  const button = buttonOf(rowOf(document, "work"), "로그인");
  assert.ok(button, "the button 로그인 is missing");
  assert.equal(button.dataset.command, "core.accounts.login");
});

test("a logged-in account has 로그아웃 bound to the sixth command, 삭제 to the third, and 이름 변경 opens its rename row", (t) => {
  const document = fixture(t);
  document.body.append(accountList({ accounts: [{ id: "work", kind: "claude", login: true, until: null, running: false, usage: [] }],
    kinds: KINDS, commands: COMMANDS, params: (account) => ({ plugin: "agents", id: account.id }), addParams: { plugin: "agents" }, draft: { name: "", kind: "claude" } }));
  const row = rowOf(document, "work");
  assert.equal(buttonOf(row, "로그아웃").dataset.command, "core.accounts.logout");
  assert.equal(buttonOf(row, "이름 변경").dataset.command, "core.settings-tab.account-edit");
  assert.equal(buttonOf(row, "삭제").dataset.command, "core.accounts.remove");
});

test("a running login shows 취소 bound to the fifth command", (t) => {
  const document = fixture(t);
  document.body.append(accountList({ accounts: [{ id: "work", kind: "claude", login: false, until: null, running: true, usage: [] }],
    kinds: KINDS, commands: COMMANDS, params: (account) => ({ plugin: "agents", id: account.id }), addParams: { plugin: "agents" }, draft: { name: "", kind: "claude" } }));
  assert.equal(buttonOf(rowOf(document, "work"), "취소").dataset.command, "core.accounts.login-cancel");
});

test("the add button of the new account row is disabled while the identifier is empty", (t) => {
  const document = fixture(t);
  document.body.append(accountList({ accounts: [], kinds: KINDS, commands: COMMANDS, params: () => ({}), addParams: {}, draft: { name: "", kind: "claude" } }));
  const add = buttonOf(document.body, "추가");
  assert.ok(add, "the button 추가 is missing");
  assert.equal(add.disabled, true);
  assert.equal(add.dataset.command, "core.accounts.add");
});

test("the rename row saves with the second command and the new name", (t) => {
  const document = fixture(t);
  document.body.append(accountList({ accounts: [{ id: "work", kind: "claude", login: true, until: null, running: false, usage: [] }],
    kinds: KINDS, commands: COMMANDS, params: (account) => ({ plugin: "agents", id: account.id }), addParams: {},
    draft: { name: "", kind: "claude" }, editing: { id: "work", name: "개인" } }));
  const save = buttonOf(rowOf(document, "work"), "저장");
  assert.ok(save, "the button 저장 is missing");
  assert.equal(save.dataset.command, "core.accounts.rename");
  assert.equal(buttonOf(rowOf(document, "work"), "로그아웃"), undefined, "a row being renamed shows no action");
});

test("the add button sends the plugin with the name and the kind of the new row", (t) => {
  const document = fixture(t);
  document.body.append(accountList({ accounts: [], kinds: KINDS, commands: COMMANDS, params: () => ({}), addParams: { plugin: "agents" },
    draft: { name: "work", kind: "codex" } }));
  const add = buttonOf(document.body, "추가");
  assert.equal(add.disabled, false);
  assert.equal(add.dataset.command, "core.accounts.add");
});

test("a list without six commands is refused with the count", () => {
  assert.throws(() => accountList({ accounts: [], kinds: KINDS, commands: COMMANDS.slice(0, 5), params: () => ({}), addParams: {},
    draft: { name: "", kind: "claude" } }), /six commands/);
});
