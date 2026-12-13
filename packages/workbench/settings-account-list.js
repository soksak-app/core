// The AccountList of the account group of a plugin (docs/spec/settings.md#plugin-page). It draws one row per account with its identifier,
// its kind value with the kind label as tooltip, the login badge, its captions, its inline error, its usage and its buttons, and the new
// account row. Its five commands are given by position: 1 add, 2 remove, 3 login, 4 login-cancel, 5 logout.
import { mark } from "./commands.js";
import { bind } from "./commands.js";
import { plugAccount, plugAccountButtons, plugAccountError, plugAccountHead, plugAccountKey, plugAccountKind, plugAccountModel, plugAccountModels,
  plugAccountName, plugAccountNew } from "./components-plugins.js";
import { ACCOUNT_ID, ACCOUNT_ID_FORM, ACCOUNT_ID_USED, CLAUDE_ALIASES } from "./accounts.js";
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

/** The key badge of a provider account: the key-set badge (ok) for a stored key and the no-key badge (neutral) otherwise (docs/spec/plugins.md#accounts). */
export function keyBadge(account) {
  return account.key === "set" ? { text: "키 설정됨", tone: "ok" } : { text: "키 없음", tone: "neutral" };
}

/**
 * The key and the model rows of a provider account (docs/spec/plugins.md#accounts): the masked key field, whose Enter runs
 * core.accounts.key-set with the typed text as the Set button does, and the Clear button; then one row per mapping row with its alias (a select of the claude
 * aliases, or a text field for codex), its model field, its remove button and its error line, and the add model button.
 */
function providerParts({ account, provider, own }) {
  const keyField = textInput({ key: `account-key:${account.id}`, secret: true, label: `${account.id} API 키`, expose: "core.settings-tab.account-key" });
  const typed = () => ({ ...own, value: keyField.value });
  bind(keyField, "core.accounts.key-set", typed, { event: "keydown", when: (e) => e.key === "Enter" });
  const set = componentButton({ label: "설정", variant: "primary", size: "sm", command: "core.accounts.key-set", params: {}, expose: "core.settings-tab.account-key-set" });
  bind(set, "core.accounts.key-set", typed);
  const clear = componentButton({ label: "지우기", size: "sm", command: "core.accounts.key-clear", params: own, expose: "core.settings-tab.account-key-clear" });
  const rows = account.models.map((line, index) => {
    const row = index + 1;
    const key = `account-model:${account.id}:${row}`;
    let alias;
    let name;
    if (provider.interface === "claude") {
      // default: an alias that is not one of the four is shown as its own option, so its error line names it.
      const options = CLAUDE_ALIASES.map((value) => [value, value]);
      alias = select({ key, options: options.some(([value]) => value === line.alias) || line.alias === "" ? options : [...options, [line.alias, line.alias]],
        now: line.alias === "" ? CLAUDE_ALIASES[0] : line.alias, command: "core.accounts.model-set", params: { ...own, row, model: line.model },
        valueName: "alias", expose: "core.settings-tab.account-model-alias" });
    } else {
      alias = textInput({ key, now: line.alias, mono: true, placeholder: "별칭", expose: "core.settings-tab.account-model-alias" });
      bind(alias, "core.accounts.model-set", () => ({ ...own, row, alias: alias.value, model: name.value }), { event: "change" });
    }
    name = textInput({ key: `${key}:model`, now: line.model, mono: true, placeholder: "모델", expose: "core.settings-tab.account-model-name" });
    const aliasNow = () => (provider.interface === "claude" ? (line.alias === "" ? CLAUDE_ALIASES[0] : line.alias) : alias.value);
    bind(name, "core.accounts.model-set", () => ({ ...own, row, alias: aliasNow(), model: name.value }), { event: "change" });
    const remove = iconButton("settings-close", `${row}번 줄 제거`, { expose: "core.settings-tab.account-model-remove", command: "core.accounts.model-remove", params: { ...own, row } });
    const children = [name, remove];
    const model = plugAccountModel({ row, alias, children });
    return line.error === null ? [model] : [model, plugAccountError(line.error)];
  }).flat();
  const add = componentButton({ label: "모델", icon: "settings-plus", size: "sm", command: "core.accounts.model-add", params: own, expose: "core.settings-tab.account-model-add" });
  return [plugAccountKey([keyField, set, clear]), plugAccountModels([...rows, add])];
}

/**
 * The text of an ISO 8601 instant of an account row, the until of a login or the resets of a usage line, in the local time zone as the design
 * writes it: `YYYY. MM. DD. HH:mm` with a 24-hour clock, every field of two digits but the year, and no seconds (docs/spec/plugins.md#accounts,
 * docs/spec/cases/account-times.json). The text is composed from the fields of the date, since the form of Intl.DateTimeFormat changes with
 * the ICU data of the runtime.
 */
export function instantText(instant) {
  const date = new Date(instant);
  const two = (value) => String(value).padStart(2, "0");
  return `${date.getFullYear()}. ${two(date.getMonth() + 1)}. ${two(date.getDate())}. ${two(date.getHours())}:${two(date.getMinutes())}`;
}

/** One account row: its identifier and kind value with the login badge, its captions, its usage and its buttons (docs/spec/settings.md#plugin-page). */
function accountRow({ kinds, providers, account, role, params }) {
  // default: a record of no declared provider is an account of a kind.
  const provider = providers.find((item) => item.id === account.kind) ?? null;
  // default: docs/spec/settings.md#plugins, an account whose kind the declaration no longer names shows its kind value.
  const kind = provider?.label ?? kinds.find((item) => item.value === account.kind)?.label ?? account.kind;
  const login = provider === null ? loginBadge(account) : keyBadge(account);
  const children = [plugAccountHead([plugAccountName(account.id), plugAccountKind(account.kind, kind), badge({ text: login.text, tone: login.tone, expose: "core.settings-tab.account-state" })])];
  if (account.login === true && account.until !== null) children.push(caption(`${instantText(account.until)}까지`));
  if (account.source !== null) {
    const source = caption(account.source);
    source.dataset.expose = "core.settings-tab.account-source";
    children.push(source);
  }
  // The inline error of a failed status run; the page records it once (docs/spec/plugins.md#accounts).
  if (account.error !== null) children.push(plugAccountError(account.error));
  for (const usage of account.usage) {
    children.push(caption(usage.resets === null ? `${usage.label} ${usage.used}%` : `${usage.label} ${usage.used}% · ${instantText(usage.resets)} 초기화`));
  }
  const own = params(account);
  if (provider !== null) {
    children.push(...providerParts({ account, provider, own }));
    children.push(plugAccountButtons([iconButton("settings-close", `${account.id} 계정 제거`, { expose: "core.settings-tab.account-remove", command: role.remove, params: own })]));
    return plugAccount({ id: account.id, children });
  }
  const buttons = [];
  if (account.running) buttons.push(componentButton({ label: "취소", expose: "core.settings-tab.account-login-cancel", command: role.loginCancel, params: own, variant: "secondary", size: "md" }));
  else if (account.login === false) buttons.push(componentButton({ label: "로그인", size: "sm", expose: "core.settings-tab.account-login", command: role.login, params: own }));
  else if (account.login === true) buttons.push(componentButton({ label: "로그아웃", expose: "core.settings-tab.account-logout", command: role.logout, params: own, variant: "secondary", size: "md" }));
  buttons.push(iconButton("settings-close", `${account.id} 계정 제거`, { expose: "core.settings-tab.account-remove", command: role.remove, params: own }));
  children.push(plugAccountButtons(buttons));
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
export function accountList({ plugin, accounts, kinds, providers = [], commands, params, draft }) {
  if (typeof plugin !== "string") throw new Error("an AccountList names its plugin");
  if (!Array.isArray(commands) || commands.length !== 5) throw new Error("an AccountList takes five commands");
  if (kinds.length === 0) throw new Error(`the plugin ${plugin} declares no account kind`);
  const role = Object.fromEntries(ROLES.map((name, index) => [name, commands[index]]));
  // default: a draft without a kind starts with the first kind of the plugin.
  const kind = draft.kind ?? kinds[0].value;
  const rows = accounts.map((account) => accountRow({ kinds, providers, account, role, params }));
  // The field runs core.settings-tab.account-id with every entry, so the draft holds what the person typed and the row shows its error.
  const idField = textInput({ key: `account-id:${plugin}`, now: draft.id, maxLength: 40, mono: true, placeholder: "새 계정 식별자", expose: "core.settings-tab.account-id" });
  mark(idField, "core.settings-tab.account-id", { plugin }, "id");
  const kindSelect = select({
    key: `account-kind:${plugin}`, options: [...kinds.map((item) => [item.value, item.label]), ...providers.map((item) => [item.id, item.label])], now: kind,
    command: "core.settings-tab.account-kind", params: { plugin }, valueName: "kind", expose: "core.settings-tab.account-kind",
  });
  const error = accountIdError(draft.id, accounts);
  const add = componentButton({ label: "추가",
    expose: "core.settings-tab.account-add", command: role.add, params: { plugin, id: draft.id, kind }, disabled: draft.id === "" || error !== null,
    variant: "primary", size: "md", icon: "settings-plus",
  });
  if (!providers.some((item) => item.id === kind)) {
    return { rows, fresh: plugAccountNew([idField, kindSelect, add]), error, help: fieldError(`account-id:${plugin}`, error) };
  }
  // A provider takes its key in the new account row; the typed text is the key of the add, which the page keeps nowhere else.
  const keyField = textInput({ key: `account-new-key:${plugin}`, secret: true, label: "API 키", expose: "core.settings-tab.account-new-key" });
  bind(add, role.add, () => ({ plugin, id: draft.id, kind, ...(keyField.value === "" ? {} : { key: keyField.value }) }));
  return { rows, fresh: plugAccountNew([idField, kindSelect, keyField, add]), error, help: fieldError(`account-id:${plugin}`, error) };
}
