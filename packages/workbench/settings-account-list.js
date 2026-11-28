// The AccountList of the account group of a plugin (docs/spec/settings.md#plugin-page). It draws one row per account with its name, its
// kind value with the kind label as tooltip, the login badge, its captions, its inline error, its usage and its buttons, and the new
// account row. Its six commands are given by position: 1 add, 2 rename, 3 remove, 4 login, 5 login-cancel, 6 logout.
import { plugAccount, plugAccountButtons, plugAccountError, plugAccountHead, plugAccountKind, plugAccountName, plugAccountNew } from "./components-plugins.js";
import { button as componentButton, caption } from "./settings-components.js";
import { badge, button, iconButton, row, select, textField } from "./settings-controls.js";

const ROLES = ["add", "rename", "remove", "login", "loginCancel", "logout"];

/** The login badge of an account: its text and its tone (docs/spec/settings.md#plugin-page). */
export function loginBadge(account) {
  if (account.running) return { text: "로그인 중", tone: "acc" };
  if (account.login === true) return { text: "로그인됨", tone: "ok" };
  if (account.login === false) return { text: "로그인 안 됨", tone: "neutral" };
  return { text: "-", tone: "neutral" };
}

/** One account row: its name and kind value with the login badge, its captions, its usage and its buttons (docs/spec/settings.md#plugin-page). */
function accountRow({ plugin, kinds, account, role, params, editing }) {
  // default: docs/spec/settings.md#plugins, an account whose kind the declaration no longer names shows its kind value.
  const kind = kinds.find((item) => item.value === account.kind)?.label ?? account.kind;
  const login = loginBadge(account);
  const children = [plugAccountHead([plugAccountName(account.name), plugAccountKind(account.kind, kind), badge(login.text, login.tone, { expose: "core.settings-tab.account-state" })])];
  if (account.login === true && account.until !== null) children.push(caption(`${account.until}까지`));
  if (account.source !== null) children.push(caption(account.source));
  // The inline error of a failed status run; the page records it once (docs/spec/plugins.md#accounts).
  if (account.error !== null) children.push(plugAccountError(account.error));
  for (const usage of account.usage) {
    children.push(caption(usage.resets === null ? `${usage.label} ${usage.used}%` : `${usage.label} ${usage.used}% · ${usage.resets} 초기화`));
  }
  const own = params(account);
  const buttons = [];
  if (editing !== null) {
    buttons.push(
      textField(`account-edit-name:${plugin}:${account.id}`, { command: "core.settings-tab.account-edit-name", params: { plugin }, now: editing.name, maxLength: 40, valueName: "name", expose: "core.settings-tab.account-edit-name" }),
      button("저장", { expose: "core.settings-tab.account-save", command: role.rename, params: { ...own, name: editing.name }, variant: "primary" }),
      button("취소", { expose: "core.settings-tab.account-edit-cancel", command: "core.settings-tab.account-edit", params: { plugin, id: null }, variant: "ghost" }),
    );
  } else {
    if (account.running) buttons.push(button("취소", { expose: "core.settings-tab.account-login-cancel", command: role.loginCancel, params: own }));
    else if (account.login === false) buttons.push(componentButton({ label: "로그인", size: "sm", expose: "core.settings-tab.account-login", command: role.login, params: own }));
    else if (account.login === true) buttons.push(button("로그아웃", { expose: "core.settings-tab.account-logout", command: role.logout, params: own }));
    buttons.push(
      button("이름 변경", { expose: "core.settings-tab.account-edit", command: "core.settings-tab.account-edit", params: { plugin, id: account.id }, variant: "ghost" }),
      iconButton("close", `${account.name} 계정 제거`, { expose: "core.settings-tab.account-remove", command: role.remove, params: own }),
    );
  }
  children.push(plugAccountButtons(buttons));
  return plugAccount({ id: account.id, children });
}

/**
 * The AccountList of the accounts of one plugin: its rows and the new account row. commands are the six commands in position order, and
 * params(account) gives the parameters of an account's commands, which name the plugin. draft is {name, kind} of the new account row, whose
 * kind is the first declared kind while none is chosen. editing is {id, name} for the row being renamed, or null.
 */
export function accountList({ plugin, accounts, kinds, commands, params, draft, editing = null }) {
  if (typeof plugin !== "string") throw new Error("an AccountList names its plugin");
  if (!Array.isArray(commands) || commands.length !== 6) throw new Error("an AccountList takes six commands");
  if (kinds.length === 0) throw new Error(`the plugin ${plugin} declares no account kind`);
  const role = Object.fromEntries(ROLES.map((name, index) => [name, commands[index]]));
  const kind = draft.kind ?? kinds[0].value;
  const rows = accounts.map((account) => accountRow({ plugin, kinds, account, role, params, editing: editing?.id === account.id ? editing : null }));
  const nameField = textField(`account-name:${plugin}`, { command: "core.settings-tab.account-name", params: { plugin }, now: draft.name, maxLength: 40, mono: true, valueName: "name", expose: "core.settings-tab.account-name" });
  const kindSelect = select(`account-kind:${plugin}`, kinds.map((item) => [item.value, item.label]), kind, { command: "core.settings-tab.account-kind", params: { plugin }, valueName: "kind", expose: "core.settings-tab.account-kind" });
  // The kind select is 110 px wide through the declared token set-account-kind-w (docs/spec/settings.md#plugin-page).
  kindSelect.classList.add("set-account__kind");
  const add = button("추가", { expose: "core.settings-tab.account-add", command: role.add, params: { plugin, name: draft.name, kind }, disabled: draft.name === "", variant: "primary", icon: "settings-plus" });
  return { rows, fresh: plugAccountNew([nameField, kindSelect, add]) };
}
