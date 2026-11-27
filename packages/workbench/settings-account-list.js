// The AccountList component of the settings tab (docs/spec/settings.md#controls). It draws one row per account of one plugin, with the
// identifier, the CLI kind, the login state and the usage, and the new account row. Its six commands give the role by position:
// 1 add, 2 rename, 3 remove, 4 login, 5 login-cancel, 6 logout (docs/spec/settings.md#plugin-page). The component is built from the
// settings components of settings-components.js, and each button runs its command through the shared binder.
import { badge, button, select, text } from "./settings-components.js";

/** The roles of the six commands, in position order. */
const ROLES = ["add", "rename", "remove", "login", "loginCancel", "logout"];

/** The login text of an account (docs/spec/settings.md#plugin-page). */
export function loginText(account) {
  if (account.running) return "로그인 중";
  if (account.login === true) return account.until === null ? "로그인됨" : `로그인됨 · ${account.until}까지`;
  if (account.login === false) return "로그인 안 됨";
  return "-";
}

/** The state of an account as a badge: its text and its tone (docs/spec/settings.md#plugin-page). */
function stateBadge(account) {
  const text = account.running ? "로그인 중" : account.login === true ? "로그인됨" : account.login === false ? "로그인 안 됨" : "-";
  const tone = account.running ? "acc" : account.login === true ? "ok" : "neutral";
  return badge({ text, tone, expose: "core.settings-tab.account-state" });
}

/** Creates an element with a class and a text. */
function element(tag, className, text = null) {
  const el = document.createElement(tag);
  el.className = className;
  if (text !== null) el.textContent = text;
  return el;
}

/** The row of one account: its line, its usage, its buttons, or its rename field while it is renamed. */
function accountRow(account, { plugin, kinds, role, own, editing }) {
  const row = element("div", "set-account");
  row.dataset.expose = "core.settings-tab.account";
  row.dataset.account = account.id;
  // default: an account whose kind is not in the kinds shows its kind value as its kind text.
  const kind = kinds.find((item) => item.value === account.kind)?.label ?? account.kind;
  row.append(element("p", "set-account__line", `${account.id} · ${kind}`), stateBadge(account));
  if (account.login === true && account.until !== null) row.append(element("p", "set-caption", `${account.until}까지`));
  for (const usage of account.usage) {
    row.append(element("p", "set-caption", usage.resets === null ? `${usage.label} ${usage.used}%` : `${usage.label} ${usage.used}% · ${usage.resets} 초기화`));
  }
  const buttons = element("div", "set-account__buttons");
  if (editing !== null) {
    buttons.append(
      text({ key: `account-edit-name:${plugin}:${account.id}`, now: editing.name, maxLength: 40, label: "이름", command: "core.settings-tab.account-edit-name",
        params: { plugin }, valueName: "name", expose: "core.settings-tab.account-edit-name" }),
      button({ label: "저장", variant: "primary", command: role.rename, params: { ...own, name: editing.name }, expose: "core.settings-tab.account-save" }),
      button({ label: "취소", variant: "ghost", command: "core.settings-tab.account-edit", params: { plugin, id: null }, expose: "core.settings-tab.account-edit-cancel" }),
    );
  } else {
    if (account.running) buttons.append(button({ label: "취소", command: role.loginCancel, params: own, expose: "core.settings-tab.account-login-cancel" }));
    else if (account.login === false) buttons.append(button({ label: "로그인", command: role.login, params: own, expose: "core.settings-tab.account-login" }));
    else if (account.login === true) buttons.append(button({ label: "로그아웃", command: role.logout, params: own, expose: "core.settings-tab.account-logout" }));
    buttons.append(
      button({ label: "이름 변경", variant: "ghost", command: "core.settings-tab.account-edit", params: { plugin, id: account.id }, expose: "core.settings-tab.account-edit" }),
      button({ label: "삭제", variant: "danger", command: role.remove, params: own, expose: "core.settings-tab.account-remove" }),
    );
  }
  row.append(buttons);
  return row;
}

/**
 * The AccountList of the accounts of one plugin: its kinds, its six commands, and the new account row. params(account) gives the parameters of
 * an account's commands, which name the plugin. draft is {name, kind} of the new account row, and its kind is the first declared kind while none
 * is chosen. editing is {id, name} for the row being renamed, or null.
 */
export function accountList({ plugin, accounts, kinds, commands, params, draft, editing = null }) {
  if (typeof plugin !== "string") throw new Error("an AccountList names its plugin");
  if (!Array.isArray(commands) || commands.length !== 6) throw new Error("an AccountList takes six commands");
  if (kinds.length === 0) throw new Error(`the plugin ${plugin} declares no account kind`);
  const role = Object.fromEntries(ROLES.map((name, index) => [name, commands[index]]));
  const kind = kinds.some((item) => item.value === draft.kind) ? draft.kind : kinds[0].value;
  const list = element("div", "set-accounts");
  for (const account of accounts) {
    list.append(accountRow(account, { plugin, kinds, role, own: params(account), editing: editing?.id === account.id ? editing : null }));
  }
  const fresh = element("div", "set-account set-account--new");
  fresh.append(
    text({ key: `account-name:${plugin}`, now: draft.name, placeholder: "새 계정 식별자", mono: true, label: "새 계정 식별자", command: "core.settings-tab.account-name",
      params: { plugin }, valueName: "name", expose: "core.settings-tab.account-name" }),
    select({ key: `account-kind:${plugin}`, options: kinds.map((item) => [item.value, item.label]), now: kind, label: "CLI",
      command: "core.settings-tab.account-kind", params: { plugin }, valueName: "kind", expose: "core.settings-tab.account-kind" }),
    button({ label: "추가", variant: "primary", command: role.add, params: { plugin, name: draft.name, kind }, disabled: draft.name === "",
      expose: "core.settings-tab.account-add" }),
  );
  list.append(fresh);
  return list;
}
