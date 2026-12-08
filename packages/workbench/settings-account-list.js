// The AccountList of the account group of a plugin (docs/spec/settings.md#plugin-page). It draws one row per account with its identifier,
// its kind value with the kind label as tooltip, the login badge, its captions, its inline error, its usage and its buttons, and the new
// account line. Its five commands are given by position: 1 add, 2 remove, 3 login, 4 login-cancel, 5 logout.
import { mark } from "./commands.js";
import { plugAccount, plugAccountButtons, plugAccountError, plugAccountKind, plugAccountName, plugAccountNew, plugAccountState } from "./components-plugins.js";
import { ACCOUNT_ID, ACCOUNT_ID_FORM, ACCOUNT_ID_USED } from "./accounts.js";
import { badge, button as componentButton, caption, fieldError, select, textInput } from "./settings-components.js";
import { iconButton, row } from "./settings-controls.js";

const ROLES = ["add", "remove", "login", "loginCancel", "logout"];

/** The login badge of an account: its text and its tone (docs/spec/settings.md#plugin-page). */
export function loginBadge(account) {
  if (account.running) return { text: "로그인 중", tone: "acc" };
  if (account.login === true) return { text: "로그인됨", tone: "ok" };
  if (account.login === false) return { text: "로그인 안 됨", tone: "neutral" };
  return { text: "-", tone: "neutral" };
}

/**
 * The text of an ISO 8601 instant of an account row, the until of a login or the resets of a usage line, in the local time zone as the design writes it: `YYYY. MM. DD. HH:mm` with
 * a 24-hour clock, every field of two digits but the year, and no seconds (docs/spec/plugins.md#accounts, docs/spec/cases/account-times.json).
 * The text is composed from the fields of the date, since the form of Intl.DateTimeFormat changes with the ICU data of the runtime.
 */
export function instantText(instant) {
  const date = new Date(instant);
  const two = (value) => String(value).padStart(2, "0");
  return `${date.getFullYear()}. ${two(date.getMonth() + 1)}. ${two(date.getDate())}. ${two(date.getHours())}:${two(date.getMinutes())}`;
}

/**
 * One account row, one line of the grid .acct-row of the design: its identifier, its kind value, the state cell with the login badge, its
 * captions, the button Log in and its inline error, and the buttons Cancel or Log out with the remove button (docs/spec/settings.md#plugin-page).
 */
function accountRow({ kinds, account, role, params }) {
  // default: docs/spec/plugins.md#accounts, an account whose kind the declaration no longer names shows its kind value.
  const kind = kinds.find((item) => item.value === account.kind)?.label ?? account.kind;
  const login = loginBadge(account);
  const own = params(account);
  const state = [badge({ text: login.text, tone: login.tone, expose: "core.settings-tab.account-state" })];
  if (account.login === true && account.until !== null) state.push(caption(`${instantText(account.until)}까지`));
  if (account.source !== null) {
    const source = caption(account.source);
    source.dataset.expose = "core.settings-tab.account-source";
    state.push(source);
  }
  // The inline error of a failed status run; the page records it once (docs/spec/plugins.md#accounts).
  if (account.error !== null) state.push(plugAccountError(account.error));
  for (const usage of account.usage) {
    state.push(caption(usage.resets === null ? `${usage.label} ${usage.used}%` : `${usage.label} ${usage.used}% · ${instantText(usage.resets)} 초기화`));
  }
  // The button Log in stands in the state cell, as the design's .acct-st holds it, after the lines of the state, so the text of the row
  // keeps the order of the row label of the native workbenches.
  if (!account.running && account.login === false) state.push(componentButton({ label: "로그인", size: "sm", expose: "core.settings-tab.account-login", command: role.login, params: own }));
  const buttons = [];
  if (account.running) buttons.push(componentButton({ label: "취소", expose: "core.settings-tab.account-login-cancel", command: role.loginCancel, params: own, variant: "secondary", size: "md" }));
  else if (account.login === true) buttons.push(componentButton({ label: "로그아웃", expose: "core.settings-tab.account-logout", command: role.logout, params: own, variant: "secondary", size: "md" }));
  buttons.push(iconButton("settings-close", `${account.id} 계정 제거`, { expose: "core.settings-tab.account-remove", command: role.remove, params: own }));
  const children = [plugAccountName(account.id), plugAccountKind(account.kind, kind), plugAccountState(state), plugAccountButtons(buttons)];
  return plugAccount({ id: account.id, children });
}

/** The error of the identifier of the new account row, or null for an empty identifier and an identifier that no account holds. */
export function accountIdError(id, accounts) {
  if (id === "") return null;
  if (!ACCOUNT_ID.test(id)) return ACCOUNT_ID_FORM;
  return accounts.some((account) => account.id === id) ? ACCOUNT_ID_USED : null;
}

/**
 * The AccountList of the accounts of one plugin: its rows, the new account row and the error line of its identifier. commands are the five
 * commands in position order, and params(account) gives the parameters of an account's commands, which name the plugin. draft is {id, kind}
 * of the new account row, whose kind is the first declared kind while none is chosen.
 */
export function accountList({ plugin, accounts, kinds, commands, params, draft }) {
  if (typeof plugin !== "string") throw new Error("an AccountList names its plugin");
  if (!Array.isArray(commands) || commands.length !== 5) throw new Error("an AccountList takes five commands");
  if (kinds.length === 0) throw new Error(`the plugin ${plugin} declares no account kind`);
  const role = Object.fromEntries(ROLES.map((name, index) => [name, commands[index]]));
  // default: a draft without a kind starts with the first kind of the plugin.
  const kind = draft.kind ?? kinds[0].value;
  const rows = accounts.map((account) => accountRow({ kinds, account, role, params }));
  // The field runs core.settings-tab.account-id with every entry, so the draft holds what the person typed and the row shows its error.
  const idField = textInput({ key: `account-id:${plugin}`, now: draft.id, maxLength: 40, mono: true, placeholder: "새 계정 식별자", expose: "core.settings-tab.account-id" });
  mark(idField, "core.settings-tab.account-id", { plugin }, "id");
  const kindSelect = select({
    key: `account-kind:${plugin}`, options: kinds.map((item) => [item.value, item.label]), now: kind,
    command: "core.settings-tab.account-kind", params: { plugin }, valueName: "kind", expose: "core.settings-tab.account-kind",
  });
  // The kind select is 110 px wide through the declared token set-account-kind-w (docs/spec/settings.md#plugin-page).
  kindSelect.classList.add("set-account__kind");
  const error = accountIdError(draft.id, accounts);
  const add = componentButton({ label: "추가",
    expose: "core.settings-tab.account-add", command: role.add, params: { plugin, id: draft.id, kind }, disabled: draft.id === "" || error !== null,
    variant: "primary", size: "md", icon: "settings-plus",
  });
  return { rows, fresh: plugAccountNew([idField, kindSelect, add]), error, help: fieldError(`account-id:${plugin}`, error) };
}
