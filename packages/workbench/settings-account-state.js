// The state of the region settings-accounts (docs/spec/regions/settings-accounts.json, docs/spec/settings.md#plugin-page): the accounts of
// one plugin and its new account row as the region reads them. The region holds every text, component and command of the list.
import { ACCOUNT_ID, ACCOUNT_ID_FORM, ACCOUNT_ID_USED, CLAUDE_ALIASES } from "./accounts.js";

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

/** The error of the identifier of the new account row, or null for an empty identifier and an identifier that no account holds. */
export function accountIdError(id, accounts) {
  if (id === "") return null;
  if (!ACCOUNT_ID.test(id)) return ACCOUNT_ID_FORM;
  return accounts.some((account) => account.id === id) ? ACCOUNT_ID_USED : null;
}

/** The state word of an account: the key of a provider account, else its login (docs/spec/plugins.md#accounts). */
function stateOf(account, provider) {
  if (provider !== null) return account.key === "set" ? "key" : "no-key";
  if (account.running) return "running";
  if (account.login === true) return "in";
  return account.login === false ? "out" : "unknown";
}

/** The lines of the model mapping of a provider account: each row, and its error as a line of its own after it. */
function modelLines(plugin, account, provider) {
  return account.models.flatMap((model, index) => {
    const row = index + 1;
    const key = `${account.id}:${row}`;
    // default: a row of a claude provider without an alias shows the first alias.
    const alias = provider.interface === "claude" && model.alias === "" ? CLAUDE_ALIASES[0] : model.alias;
    // An alias that is not one of the declared four is an option of its own, so its error line names it.
    const aliases = CLAUDE_ALIASES.includes(alias) ? CLAUDE_ALIASES : [...CLAUDE_ALIASES, alias];
    const line = { line: "model", key, plugin, id: account.id, row, interface: provider.interface, alias,
      options: provider.interface === "claude" ? aliases.map((value) => ({ value, text: value })) : [], model: model.model };
    return model.error === null ? [line] : [line, { line: "error", key: `${key}:error`, error: model.error }];
  });
}

/**
 * The state of the region for the accounts of plugin: kinds and providers are its declaration, and draft is {id, kind} of the new account
 * row, whose kind is the first declared kind while none is chosen.
 */
export function accountRegionState({ plugin, accounts, kinds, providers = [], draft }) {
  if (kinds.length === 0) throw new Error(`the plugin ${plugin} declares no account kind`);
  const rows = accounts.map((account) => {
    // default: a record of no declared provider is an account of a kind.
    const provider = providers.find((item) => item.id === account.kind) ?? null;
    // default: docs/spec/settings.md#plugins, an account whose kind the declaration no longer names shows its kind value.
    const kindLabel = provider?.label ?? kinds.find((item) => item.value === account.kind)?.label ?? account.kind;
    return {
      plugin, id: account.id, kind: account.kind, kindLabel, state: stateOf(account, provider),
      until: account.login === true && account.until !== null ? instantText(account.until) : null,
      source: account.source, error: account.error,
      usage: account.usage.map((usage, index) => ({ key: `${account.id}:usage:${index + 1}`, text: `${usage.label} ${usage.used}%${usage.resets === null ? "" : ` · ${instantText(usage.resets)} 초기화`}` })),
      provider: provider?.interface ?? null, // default: an account of a kind has no provider.
      models: provider === null ? [] : modelLines(plugin, account, provider),
    };
  });
  // default: a draft without a kind starts with the first kind of the plugin.
  const kind = draft.kind ?? kinds[0].value;
  const error = accountIdError(draft.id, accounts);
  return {
    plugin, accounts: rows,
    fresh: {
      id: draft.id, kind, provider: providers.some((item) => item.id === kind), blocked: draft.id === "" || error !== null, error,
      kinds: [...kinds.map((item) => ({ value: item.value, text: item.label })), ...providers.map((item) => ({ value: item.id, text: item.label }))],
    },
  };
}
