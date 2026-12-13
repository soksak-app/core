// The accounts of a plugin in the region settings-accounts: the state that the page gives it, and what the region then draws and runs
// (docs/spec/settings.md#plugin-page, docs/spec/regions/settings-accounts.json).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { accountRegionState } from "../settings-account-state.js";
import { createSpecHost } from "../spec-host.js";

const KINDS = [{ value: "claude", label: "Claude Code" }, { value: "codex", label: "Codex" }];
const PROVIDERS = [
  { id: "mesh-claude", label: "AI Mesh (Claude Code)", interface: "claude" }, { id: "mesh-codex", label: "AI Mesh (Codex)", interface: "codex" },
];
const account = (fields) => ({ id: "work", kind: "claude", login: false, until: null, source: null, running: false, usage: [], error: null, ...fields });
const provided = (fields) => account({ id: "mesh", kind: "mesh-claude", key: "unset", login: null, models: [], ...fields });

/** The region drawn from the state of options: the root, what its events ran, and the element name of the row key key. */
function drawn(options) {
  const { window } = new JSDOM("<!doctype html><body></body>");
  const ran = [];
  const host = createSpecHost({
    requestFrame: () => {}, emit: () => {}, report: (text) => assert.fail(text), showError: () => {},
    runCore: (command, params) => { ran.push([command, params]); return Promise.resolve(null); },
    layout: () => new Promise(() => {}), resized: () => () => {},
  });
  const state = accountRegionState({ plugin: "agents", kinds: KINDS, providers: PROVIDERS, accounts: [], draft: { id: "", kind: null }, ...options });
  const root = host.region(window.document, "accounts", "settings-accounts", state);
  window.document.body.append(root);
  const all = (name) => [...root.querySelectorAll(`[data-expose="core.settings-tab.${name}"]`)];
  // default: an element of the new account row has no row key.
  const at = (name, key = "") => all(name).find((el) => (el.dataset.key ?? "") === key);
  return { window, state, root, ran, all, at };
}

test("an account row shows its identifier, its kind value with the label as tooltip, its login and its captions", () => {
  const { at } = drawn({ accounts: [account({ login: true, until: "2026-12-01T09:00:00+09:00", source: "환경 인증", usage: [{ label: "5시간", used: 42, resets: null }], error: "no JSON" })] });
  const row = at("account", "work");
  assert.equal(row.querySelector(".set-account__name").textContent, "work");
  assert.deepEqual([row.querySelector(".set-account__kind").textContent, row.querySelector(".set-account__kind").title], ["claude", "Claude Code"]);
  assert.deepEqual([at("account-state", "work").textContent, at("account-state", "work").dataset.tone], ["로그인됨", "ok"]);
  assert.equal(at("account-source", "work").textContent, "환경 인증");
  for (const text of ["까지", "5시간 42%", "no JSON"]) assert.ok(row.textContent.includes(text), `the row shows no ${text}`);
});

test("each login state has its badge and its button, which runs its command with the account", () => {
  for (const [fields, badge, button, command] of [
    [{ running: true }, "로그인 중", "account-login-cancel", "core.accounts.login-cancel"], [{ login: false }, "로그인 안 됨", "account-login", "core.accounts.login"],
    [{ login: true }, "로그인됨", "account-logout", "core.accounts.logout"], [{ login: null }, "-", "account-remove", "core.accounts.remove"]]) {
    const { at, ran } = drawn({ accounts: [account(fields)] });
    assert.equal(at("account-state", "work").textContent, badge);
    at(button, "work").click();
    assert.deepEqual(ran, [[command, { plugin: "agents", id: "work" }]]);
  }
});

test("the new account takes no press for an identifier that is empty, outside the form or held, and shows the error", () => {
  const FORM = "소문자, 숫자, _ - 만 쓸 수 있다.";
  for (const [id, error] of [["", null], ["Work", FORM], ["a.b", FORM], ["a".repeat(41), FORM], ["work", "이미 있는 식별자다."]]) {
    const { at, state } = drawn({ accounts: [account()], draft: { id, kind: null } });
    assert.deepEqual([at("account-add").disabled, state.fresh.error, at("text-error")?.textContent ?? null], [true, error, error], id);
    if (error !== null) assert.ok(at("text-error").querySelector("svg"), "the error line draws no warn icon");
  }
  const { at, ran } = drawn({ draft: { id: "new_1", kind: "codex" } });
  at("account-add").click();
  assert.deepEqual(ran, [["core.accounts.add", { plugin: "agents", id: "new_1", kind: "codex" }]]);
});

test("the new account of a provider takes a key, and an empty key is left out", () => {
  const { window, at, ran } = drawn({ draft: { id: "x", kind: "mesh-codex" } });
  const add = { plugin: "agents", id: "x", kind: "mesh-codex" };
  at("account-add").click();
  const key = at("account-new-key");
  assert.equal(key.type, "password");
  key.value = "typed";
  key.dispatchEvent(new window.Event("input", { bubbles: true }));
  at("account-add").click();
  assert.deepEqual(ran, [["core.accounts.add", add], ["core.accounts.add", { ...add, key: "typed" }]]);
  assert.equal(drawn({ draft: { id: "x", kind: "claude" } }).at("account-new-key"), undefined);
});

test("a provider account shows its key state and its model rows, each error under its row", () => {
  const models = [{ alias: "haiku", model: "claude-haiku-4.5", error: null }, { alias: "haiku", model: "claude-sonnet-5", error: "이미 있는 별칭이다." }];
  const { root, all, at, ran } = drawn({ accounts: [provided({ key: "set", models })] });
  assert.equal(at("account-state", "mesh").textContent, "키 설정됨");
  assert.equal(at("account-login", "mesh"), undefined);
  assert.deepEqual(all("account-model-name").map((el) => el.value), ["claude-haiku-4.5", "claude-sonnet-5"]);
  const second = at("account-model", "mesh:2");
  assert.equal(second.nextElementSibling, at("text-error", "mesh:2:error"));
  at("account-model-remove", "mesh:2").click();
  assert.deepEqual(ran, [["core.accounts.model-remove", { plugin: "agents", id: "mesh", row: 2 }]]);
  assert.ok(root.textContent.includes("이미 있는 별칭이다."));
  const codex = drawn({ accounts: [provided({ kind: "mesh-codex", models: [{ alias: "fast", model: "gpt-5.6-luna", error: null }] })] });
  assert.deepEqual([codex.at("account-model-alias", "mesh:1").tagName, codex.at("account-model-alias", "mesh:1").value], ["INPUT", "fast"]);
});

test("the button that adds a model row draws its plus as its icon once and the text of the shared case", () => {
  const { button } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/account-model-add.json", import.meta.url), "utf8"));
  const { root, ran } = drawn({ accounts: [provided({})] });
  const add = root.querySelector(`[data-expose="${button.element}"]`);
  assert.equal(add.textContent, button.text);
  assert.equal(add.querySelectorAll("svg").length, 1, "the add button draws its plus icon once");
  add.click();
  assert.deepEqual(ran, [[button.command, { plugin: "agents", id: "mesh" }]]);
});
