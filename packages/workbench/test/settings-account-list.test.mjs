// The AccountList component of the account group of a plugin: one row per account with its name, kind, login state, captions, error and
// buttons, the new account row, and the six commands by position (docs/spec/settings.md#plugin-page).
import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { accountList } from "../settings-account-list.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));

const COMMANDS = ["core.accounts.add", "core.accounts.rename", "core.accounts.remove", "core.accounts.login", "core.accounts.login-cancel", "core.accounts.logout"];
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
  const { rows, fresh } = accountList({ commands: COMMANDS, params: PARAMS, kinds: KINDS, plugin: "agents", ...options });
  for (const el of rows) document.body.append(el);
  document.body.append(fresh);
  return { rows, fresh };
}

const rowOf = (document, id) => document.querySelector(`[data-account="${id}"]`);
const commandOf = (el, command) => el.querySelector(`[data-command="${command}"]`);
const buttonOf = (el, label) => [...el.querySelectorAll("button")].find((button) => button.textContent === label);
const account = (fields) => ({ id: "work", name: "업무", kind: "claude", login: false, until: null, source: null, running: false, usage: [], error: null, ...fields });

test("an account row shows its name, its kind value with the label as tooltip, and the login badge", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account()], draft: { name: "", kind: null } });
  const row = rowOf(document, "work");
  assert.equal(row.querySelector(".set-account__name").textContent, "업무");
  assert.equal(row.querySelector(".set-account__kind").textContent, "claude");
  assert.equal(row.querySelector(".set-account__kind").title, "Claude Code");
  const state = row.querySelector(".set-badge");
  assert.equal(state.textContent, "로그인 안 됨");
  assert.equal(state.dataset.tone, "neutral", "a logged-out account shows its state with the neutral tone");
});

test("a logged-in account shows 로그인됨 with the ok tone, its expiry, its source and its usage captions", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ login: true, until: "2026-12-01", source: "환경 인증", usage: [{ label: "5시간", used: 42, resets: null }] })],
    draft: { name: "", kind: null } });
  const row = rowOf(document, "work");
  const state = row.querySelector(".set-badge");
  assert.equal(state.textContent, "로그인됨");
  assert.equal(state.dataset.tone, "ok");
  const captions = [...row.querySelectorAll(".set-caption")].map((el) => el.textContent);
  assert.deepEqual(captions, ["2026-12-01까지", "환경 인증", "5시간 42%"]);
});

test("the error of a failed status run is drawn inline in its row", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ error: "account 업무: account-status printed no JSON" })], draft: { name: "", kind: null } });
  assert.ok(rowOf(document, "work").textContent.includes("account 업무: account-status printed no JSON"), "the error is not drawn in the row");
});

test("a logged-out account has the button 로그인 bound to the fourth command", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account()], draft: { name: "", kind: null } });
  assert.equal(commandOf(rowOf(document, "work"), "core.accounts.login").textContent, "로그인");
});

test("a logged-in account has 로그아웃 bound to the sixth command, the close button to the third, and 이름 변경 opens its rename row", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ login: true })], draft: { name: "", kind: null } });
  const row = rowOf(document, "work");
  assert.equal(buttonOf(row, "로그아웃").dataset.command, "core.accounts.logout");
  assert.equal(buttonOf(row, "이름 변경").dataset.command, "core.settings-tab.account-edit");
  assert.equal(commandOf(row, "core.accounts.remove").getAttribute("aria-label") ?? commandOf(row, "core.accounts.remove").title, "업무 계정 제거");
});

test("a running login shows 취소 bound to the fifth command", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ running: true })], draft: { name: "", kind: null } });
  assert.equal(buttonOf(rowOf(document, "work"), "취소").dataset.command, "core.accounts.login-cancel");
});

test("the add button of the new account row is disabled while the identifier is empty", (t) => {
  const document = fixture(t);
  const { fresh } = mount(document, { accounts: [], draft: { name: "", kind: null } });
  const add = buttonOf(fresh, "추가");
  assert.ok(add, "the button 추가 is missing");
  assert.equal(add.disabled, true);
  assert.equal(add.dataset.command, "core.accounts.add");
});

test("the rename row saves with the second command and shows no action of the account", (t) => {
  const document = fixture(t);
  mount(document, { accounts: [account({ login: true })], editing: { id: "work", name: "개인" }, draft: { name: "", kind: null } });
  const row = rowOf(document, "work");
  assert.equal(buttonOf(row, "저장").dataset.command, "core.accounts.rename");
  assert.equal(buttonOf(row, "로그아웃"), undefined, "a row being renamed shows no action");
});

test("the add button sends the plugin with the name and the kind of the new row once a name is typed", (t) => {
  const document = fixture(t);
  const { fresh } = mount(document, { accounts: [], draft: { name: "work", kind: "codex" } });
  const add = buttonOf(fresh, "추가");
  assert.equal(add.disabled, false);
  assert.equal(add.dataset.command, "core.accounts.add");
});

test("a list without six commands is refused with the count", () => {
  assert.throws(() => accountList({ accounts: [], kinds: KINDS, commands: COMMANDS.slice(0, 5), params: PARAMS, plugin: "agents",
    draft: { name: "", kind: "claude" } }), /six commands/);
});
