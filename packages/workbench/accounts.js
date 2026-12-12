// The accounts of the plugins of this window (docs/spec/plugins.md#accounts): the records of the plugin key accounts, the state that
// the status program of each account reports, the runs of the account programs through the host commands accountRun and
// accountRunCancel, and the homes in the shared root through accountHomes and accountHomeCreate. The settings tab draws the group
// Accounts from this state, and the core.accounts commands and status read and change it.

/** The form of the identifier of an account, which the person enters when the account is added. */
export const ACCOUNT_ID = /^[a-z0-9_-]{1,40}$/;
/** The refusal of an identifier outside the form and of an identifier that an account holds (docs/spec/settings.md#controls). */
export const ACCOUNT_ID_FORM = "소문자, 숫자, _ - 만 쓸 수 있다.";
export const ACCOUNT_ID_USED = "이미 있는 식별자다.";
/** The aliases of a claude-interface model mapping and the error texts of a row (docs/spec/plugins.md#model-mapping). */
export const CLAUDE_ALIASES = ["opus", "sonnet", "haiku", "fast"];
export const MODEL_ALIAS_EMPTY = "별칭을 입력한다.";
export const MODEL_ALIAS_USED = "이미 있는 별칭이다.";
export const MODEL_ALIAS_CLAUDE = "opus, sonnet, haiku, fast 중 하나다.";
export const MODEL_ALIAS_SPACE = "별칭에 공백을 쓸 수 없다.";
export const MODEL_NAME_EMPTY = "모델을 입력한다.";
const WORD = /^\S+$/u;

/** The error text of each row of a model mapping of the interface cli, null for a row without one. */
export function modelErrors(models, cli) {
  const seen = new Set();
  return models.map(({ alias, model }) => {
    let error = null;
    if (alias === "") error = MODEL_ALIAS_EMPTY;
    else if (seen.has(alias)) error = MODEL_ALIAS_USED;
    else if (cli === "claude" && !CLAUDE_ALIASES.includes(alias)) error = MODEL_ALIAS_CLAUDE;
    else if (!WORD.test(alias)) error = MODEL_ALIAS_SPACE;
    else if (!WORD.test(model)) error = MODEL_NAME_EMPTY;
    seen.add(alias);
    return error;
  });
}

const isModelRow = (row) => hasMembers(row, ["alias", "model"]) && typeof row.alias === "string" && typeof row.model === "string";
/** The most characters of a label of a usage line and of the source of a login, Unicode scalar values (docs/spec/plugins.md#accounts). */
export const ACCOUNT_LABEL_LIMIT = 40;
export const ACCOUNT_SOURCE_LIMIT = 80;
/** The reads of the stored accounts before a change gives up, as runtime.data.change does (docs/spec/plugins.md#plugin-data). */
const CHANGE_READS = 64;
/** An ISO 8601 date and time. */
const INSTANT = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:\d{2})$/;

const characters = (text) => [...text].length;
const isText = (text, max) => typeof text === "string" && characters(text) >= 1 && characters(text) <= max;
const isInstant = (text) => typeof text === "string" && INSTANT.test(text) && Number.isFinite(Date.parse(text));
const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const hasMembers = (value, members) => isObject(value) && Object.keys(value).sort().join() === [...members].sort().join();

/** Refuses an identifier outside the form of an account identifier. */
function checkId(id) {
  if (typeof id !== "string" || !ACCOUNT_ID.test(id)) throw new Error(ACCOUNT_ID_FORM);
}

/**
 * The reason why the stored records are not the current form, or null: an array of {id, kind} with an identifier and a declared kind,
 * and no identifier twice.
 */
function recordsReason(records, kinds, providers = []) {
  if (!Array.isArray(records)) return "must be an array of {id, kind}";
  const ids = new Set();
  for (const [index, record] of records.entries()) {
    // An account of a custom provider holds its model mapping too (docs/spec/plugins.md#custom-providers).
    const provided = isObject(record) && providers.some((provider) => provider.id === record.kind);
    if (provided) {
      if (!hasMembers(record, ["id", "kind", "models"])) return `record ${index} must be {id, kind, models}`;
      if (!Array.isArray(record.models) || !record.models.every(isModelRow)) return `record ${index} models must be a list of {alias, model}`;
    } else if (!hasMembers(record, ["id", "kind"])) return `record ${index} must be {id, kind}`;
    if (typeof record.id !== "string" || !ACCOUNT_ID.test(record.id)) return `record ${index} id ${JSON.stringify(record.id)} is not an account identifier`;
    if (!provided && !kinds.some((kind) => kind.value === record.kind)) return `record ${index} kind ${JSON.stringify(record.kind)} is not declared`;
    if (ids.has(record.id)) return `id ${record.id} repeats`;
    ids.add(record.id);
  }
  return null;
}

/** The reason why the output of a status program is not {login, source, until, usage}, or null. */
export function statusReason(value) {
  if (!hasMembers(value, ["login", "source", "until", "usage"])) return "printed no object {login, source, until, usage}";
  if (value.login !== true && value.login !== false && value.login !== null) return "printed a login that is not true, false or null";
  if (value.source !== null && !isText(value.source, ACCOUNT_SOURCE_LIMIT)) return `printed a source that is not a text of 1 to ${ACCOUNT_SOURCE_LIMIT} characters or null`;
  if (value.until !== null && !isInstant(value.until)) return "printed an until that is not an ISO 8601 text or null";
  if (!Array.isArray(value.usage)) return "printed a usage that is not a list";
  for (const [index, line] of value.usage.entries()) {
    if (!hasMembers(line, ["label", "used", "resets"])) return `printed usage ${index} that is not {label, used, resets}`;
    if (!isText(line.label, ACCOUNT_LABEL_LIMIT)) return `printed usage ${index} with a label that is not 1 to ${ACCOUNT_LABEL_LIMIT} characters`;
    if (typeof line.used !== "number" || !Number.isFinite(line.used) || line.used < 0 || line.used > 100) return `printed usage ${index} with a used that is not a number from 0 to 100`;
    if (line.resets !== null && !isInstant(line.resets)) return `printed usage ${index} with a resets that is not an ISO 8601 text or null`;
  }
  return null;
}

/** The reason why a run did not exit 0 with a whole output, or null. */
function exitReason(reply) {
  if (reply.code === 0 && !reply.truncated.stdout) return null;
  // The last line of the error output names the failure; a program that wrote nothing there adds no text to the reason.
  const last = reply.stderr.trim().split("\n").at(-1);
  const tail = last === "" ? "" : `: ${last}`;
  if (reply.code === null) return `ended without an exit status${tail}`;
  if (reply.code !== 0) return `exited with ${reply.code}${tail}`;
  return "printed a truncated output";
}

/**
 * The accounts of one window. host is the host transport of the page; declarations(plugin) answers {accounts, programs} of an installed
 * plugin or null; data(plugin) answers the plugin data of the plugin with get(key) and replace(key, base, value) (plugin-data.js);
 * changed() is called when the records, the state or the running logins change; failed(plugin, text) shows a failure through the error
 * display with the place settings <plugin>.
 */
export function createAccounts({ host, declarations, data, changed, failed }) {
  // The state that the last status run of each account reported: plugin → id → {login, source, until, usage}.
  const states = new Map();
  // The text of the failure of the last status run of each account, null or absent after a run that read its state: plugin → id → text.
  const statusErrors = new Map();
  // The key state of each account of a custom provider that accountKeyGet or a key command read: plugin → id → "set" | "unset".
  const keys = new Map();
  // The run of the login of each account while it runs: plugin → id → run.
  const logins = new Map();
  // The end of the last queued status or logout run of each plugin, after which the next one starts.
  const queues = new Map();
  // The folder of the homes of each plugin in the shared root, which accountHomes answered; it does not change in a window.
  const folders = new Map();
  let lastRun = 0;
  // The plugins whose accounts the settings tab shows: each loaded plugin of the agents page, or the one plugin of a plugin page.
  let shown = [];
  // The listeners of a finished add, each called with (command, plugin).
  const finishedListeners = new Set();
  const finished = (command, plugin) => { for (const fn of [...finishedListeners]) fn(command, plugin); };

  const entries = (table, plugin) => {
    if (!table.has(plugin)) table.set(plugin, new Map());
    return table.get(plugin);
  };

  /** The declaration of the accounts and the programs of plugin; a plugin without accounts is refused. */
  function declared(plugin) {
    const found = declarations(plugin);
    if (!found?.accounts) throw new Error(`plugin ${plugin} declares no accounts`);
    return found;
  }

  /** The stored records of plugin; a record of another form fails with the plugin and the reason. */
  function records(plugin) {
    const { accounts } = declared(plugin);
    const stored = data(plugin).get("accounts");
    const reason = recordsReason(stored, accounts.kinds, accounts.providers ?? []); // default: declarations without providers expose no custom providers.
    if (reason !== null) throw new Error(`plugin ${plugin} data accounts: ${reason}`);
    return stored;
  }

  function recordOf(plugin, id) {
    const record = records(plugin).find((item) => item.id === id);
    if (!record) throw new Error(`account ${id} is not defined`);
    return record;
  }

  /** The declared custom provider of the record, or null for an account of a kind. */
  function providerOf(plugin, record) {
    // default: a declaration without providers declares none (docs/spec/plugins.md#accounts).
    return (declared(plugin).accounts.providers ?? []).find((provider) => provider.id === record.kind) ?? null;
  }

  /** The record of id, which must be an account of a custom provider; an account of a kind is refused with refusal. */
  function providedOf(plugin, id, refusal) {
    const record = recordOf(plugin, id);
    if (providerOf(plugin, record) === null) throw new Error(refusal(id));
    return record;
  }
  const NO_KEY = (id) => `account ${id} has no key, it logs in`;
  const NO_MODELS = (id) => `account ${id} has no model mapping`;

  /** Reads whether the keychain holds the key of a provider account; the value of the answer is never kept. */
  async function readKey(plugin, id) {
    const answer = await host.call("accountKeyGet", { plugin, id });
    entries(keys, plugin).set(id, answer.found ? "set" : "unset");
    changed();
  }

  function refuseRunning(plugin, record) {
    if (entries(logins, plugin).has(record.id)) throw new Error(`the login of account ${record.id} is running`);
  }

  /**
   * Stores the records that next makes from the stored records, with the stored records as the base, and reads them again when another
   * window stored first. next throws its refusal against the records that stand. committed runs once the records are stored, before
   * the change is drawn.
   */
  async function change(plugin, next, committed = () => {}) {
    for (let reads = 0; reads < CHANGE_READS; reads += 1) {
      const base = records(plugin);
      const value = next(structuredClone(base));
      if (await data(plugin).replace("accounts", base, value)) {
        // committed runs before the change is drawn, so what it changes shows with the records in one draw.
        committed();
        changed();
        return value;
      }
    }
    throw new Error(`accounts of ${plugin}: other writers changed the records ${CHANGE_READS} times`);
  }

  /** Runs the account program of the role for record and answers its reply, or null for a run that ended before its exit. */
  async function run(plugin, role, record, started = () => {}) {
    const { accounts, programs } = declared(plugin);
    const folder = folders.get(plugin) ?? (await homes(plugin)); // default: the first run of a plugin reads its folder.
    lastRun += 1;
    const id = lastRun;
    started(id);
    const reply = await host.call("accountRun", { plugin, programs, run: id, name: accounts.programs[role], args: [record.kind, `${folder}/${record.id}`] });
    if (reply === null) return null;
    const reason = exitReason(reply);
    if (reason !== null) throw new Error(`account ${record.id}: ${accounts.programs[role]} ${reason}`);
    return reply;
  }

  /**
   * The folder of the homes of plugin in the shared root, through accountHomes, which first moves the homes of an earlier version
   * that the records name into the shared root (docs/spec/plugins.md#account-homes).
   */
  async function homes(plugin) {
    const answer = await host.call("accountHomes", { plugin, accounts: records(plugin) });
    folders.set(plugin, answer.folder);
    return answer.folder;
  }

  /** Queues fn after the last queued run of plugin, so the status and logout runs of a plugin follow one another. */
  function queue(plugin, fn) {
    // default: a plugin that queued no run starts at once.
    const previous = queues.get(plugin) ?? Promise.resolve();
    // The run starts after the previous run settles either way; the failure of the previous run is the answer of its own caller.
    const done = previous.then(() => fn(), () => fn());
    queues.set(plugin, done);
    return done;
  }

  /** Runs status for the account id of plugin and keeps what it printed; a failure is shown and keeps the state before. */
  function readState(plugin, id) {
    return queue(plugin, async () => {
      const record = records(plugin).find((item) => item.id === id);
      if (!record) return;
      // An account of a custom provider has no login: its state is whether its key is stored, and no account program runs for it.
      if (providerOf(plugin, record) !== null) {
        try {
          await readKey(plugin, id);
          entries(statusErrors, plugin).delete(id);
        } catch (error) {
          entries(statusErrors, plugin).set(id, error.message);
          changed();
        }
        return;
      }
      try {
        const reply = await run(plugin, "status", record);
        if (reply === null) return;
        let value;
        try {
          value = JSON.parse(reply.stdout);
        } catch {
          throw new Error(`account ${record.id}: ${declared(plugin).accounts.programs.status} printed no JSON`);
        }
        const reason = statusReason(value);
        if (reason !== null) throw new Error(`account ${record.id}: ${declared(plugin).accounts.programs.status} ${reason}`);
        entries(states, plugin).set(id, value);
        entries(statusErrors, plugin).delete(id);
        changed();
      } catch (error) {
        // The failure is the error of the account row until the next status run reads its state; the row shows and records it, so no toast.
        entries(statusErrors, plugin).set(id, error.message);
        changed();
      }
    });
  }

  /** Runs status for every account of plugin; a failure of the records is shown. */
  function readStates(plugin) {
    let stored;
    try {
      stored = records(plugin);
    } catch (error) {
      failed(plugin, error.message);
      return Promise.resolve();
    }
    return Promise.all(stored.map((record) => readState(plugin, record.id)));
  }

  async function add({ plugin, id, kind, key }) {
    const { accounts } = declared(plugin);
    checkId(id);
    // default: a declaration without providers declares none.
    const provider = (accounts.providers ?? []).find((item) => item.id === kind) ?? null;
    if (provider === null && !accounts.kinds.some((item) => item.value === kind)) throw new Error(`account kind ${kind} is not declared by ${plugin}`);
    if (provider === null && key !== undefined) throw new Error(`account kind ${kind} takes no key`);
    if (key !== undefined && (typeof key !== "string" || key === "")) throw new Error(`the key of account ${id} is empty`);
    if (records(plugin).some((record) => record.id === id)) throw new Error(ACCOUNT_ID_USED);
    // The host reuses a home of the same kind that another application created, so its login holds at once, and refuses a home of
    // another kind with that kind. A home stays when the store refuses the record, since another application may use it. The kind of the
    // home of an account of a custom provider is its provider, so a home never serves a login and a key (docs/spec/plugins.md#custom-providers).
    await host.call("accountHomeCreate", { plugin, id, kind });
    // The add finishes when its record is stored, before the change is drawn: the settings tab empties the identifier of the new
    // account row then, so no draw shows the stored record with its own identifier as a held one (docs/spec/plugins.md#accounts).
    await change(plugin, (stored) => {
      if (stored.some((record) => record.id === id)) throw new Error(ACCOUNT_ID_USED);
      // default: a provider without models gives its accounts an empty mapping.
      return [...stored, provider === null ? { id, kind } : { id, kind, models: structuredClone(provider.models ?? []) }];
    }, () => { if (key === undefined) finished("core.accounts.add", plugin); });
    // The key is stored after the record, so a key never stands without its account; the record never holds it. The add with a key
    // finishes after the key, so the new account row keeps its key field until the key is stored.
    if (key !== undefined) {
      await host.call("accountKeySet", { plugin, id, value: key });
      finished("core.accounts.add", plugin);
    }
    readState(plugin, id);
    return { id };
  }

  async function remove({ plugin, id }) {
    const record = recordOf(plugin, id);
    refuseRunning(plugin, record);
    const provided = providerOf(plugin, record) !== null;
    // The logout program runs in the home before the record goes; a logout that fails keeps the record and throws its reason. The home
    // stays, because another application may still use it (docs/spec/plugins.md#account-homes). An account of a custom provider has no
    // login, so its key goes after its record.
    if (!provided) await queue(plugin, () => run(plugin, "logout", record));
    await change(plugin, (stored) => {
      if (!stored.some((item) => item.id === id)) throw new Error(`account ${id} is not defined`);
      return stored.filter((item) => item.id !== id);
    });
    entries(states, plugin).delete(id);
    entries(statusErrors, plugin).delete(id);
    if (provided) {
      await host.call("accountKeyDelete", { plugin, id });
      entries(keys, plugin).delete(id);
    }
    changed();
    return null;
  }

  async function keySet({ plugin, id, value }) {
    providedOf(plugin, id, NO_KEY);
    if (typeof value !== "string" || value === "") throw new Error(`the key of account ${id} is empty`);
    await host.call("accountKeySet", { plugin, id, value });
    entries(keys, plugin).set(id, "set");
    changed();
    return null;
  }

  async function keyClear({ plugin, id }) {
    providedOf(plugin, id, NO_KEY);
    await host.call("accountKeyDelete", { plugin, id });
    entries(keys, plugin).set(id, "unset");
    changed();
    return null;
  }

  /** Changes the model mapping of the account id with next(models), which throws its refusal against the rows that stand. */
  async function changeModels(plugin, id, next) {
    providedOf(plugin, id, NO_MODELS);
    await change(plugin, (stored) => stored.map((item) => (item.id === id ? { ...item, models: next(item.models) } : item)));
    return null;
  }

  /** The index of the row number row, counted from 1, of models; a row that does not exist is refused. */
  function rowIndex(id, models, row) {
    if (!Number.isInteger(row) || row < 1 || row > models.length) throw new Error(`account ${id} has no models row ${row}`);
    return row - 1;
  }

  const modelAdd = ({ plugin, id }) => changeModels(plugin, id, (models) => [...models, { alias: "", model: "" }]);
  const modelSet = ({ plugin, id, row, alias, model }) => {
    if (typeof alias !== "string" || typeof model !== "string") throw new Error(`account ${id} models row ${row}: alias and model must be texts`);
    return changeModels(plugin, id, (models) => models.with(rowIndex(id, models, row), { alias, model }));
  };
  const modelRemove = ({ plugin, id, row }) => changeModels(plugin, id, (models) => models.toSpliced(rowIndex(id, models, row), 1));

  /** Refuses a login or a logout of an account of a custom provider, which has no login. */
  function refuseProvided(plugin, record) {
    if (providerOf(plugin, record) !== null) throw new Error(`account ${record.id} has no login, it holds a key`);
  }

  async function login({ plugin, id }) {
    const record = recordOf(plugin, id);
    refuseProvided(plugin, record);
    refuseRunning(plugin, record);
    const running = entries(logins, plugin);
    let reply = null;
    let failure = null;
    try {
      reply = await run(plugin, "login", record, (runId) => {
        running.set(id, runId);
        changed();
      });
    } catch (error) {
      failure = error; // the status is read after every exit, and then the exit status is thrown.
    } finally {
      running.delete(id);
      changed();
    }
    if (failure === null && reply === null) return null; // a cancelled run has no exit, so no status is read after it.
    readState(plugin, id);
    if (failure !== null) throw failure;
    return null;
  }

  async function loginCancel({ plugin, id }) {
    const record = recordOf(plugin, id);
    const runId = entries(logins, plugin).get(id);
    if (runId === undefined) throw new Error(`no login of account ${record.id} is running`);
    await host.call("accountRunCancel", { plugin, run: runId });
    return null;
  }

  async function logout({ plugin, id }) {
    const record = recordOf(plugin, id);
    refuseProvided(plugin, record);
    refuseRunning(plugin, record);
    await queue(plugin, () => run(plugin, "logout", record));
    readState(plugin, id);
    return null;
  }

  /** The accounts of plugin in the order in which they were added, with the state of their last status run and whether their login runs. */
  function list(plugin) {
    const state = entries(states, plugin);
    const running = entries(logins, plugin);
    const errors = entries(statusErrors, plugin);
    const held = entries(keys, plugin);
    return records(plugin).map((record) => {
      // default: an account before its first status run has no login state and no usage.
      const { login: now, source, until, usage } = state.get(record.id) ?? { login: null, source: null, until: null, usage: [] };
      const provider = providerOf(plugin, record);
      // An account of a kind has no key and no mapping; a provider account has no key state before its first read.
      const key = provider === null ? null : held.get(record.id) ?? null; // default: provider key state is unknown until the keychain read completes.
      const rows = provider === null ? null : record.models;
      const rowErrors = rows === null ? [] : modelErrors(rows, provider.interface);
      const models = rows === null ? null : rows.map((row, index) => ({ ...row, error: rowErrors[index] }));
      // default: an account without a recorded error has no error.
      return { id: record.id, kind: record.kind, provider: provider?.id ?? null, key, models, login: now, source, until, usage,
        running: running.has(record.id), error: errors.get(record.id) ?? null }; // default: an account without a recorded status error has none.
    });
  }

  /** Records the plugins whose accounts the settings tab shows; a plugin with accounts that appears reads them. */
  function show(plugins) {
    const appeared = plugins.filter((plugin) => !shown.includes(plugin));
    shown = plugins;
    for (const plugin of appeared) if (declarations(plugin)?.accounts) readStates(plugin);
  }

  /** Reads the accounts of the shown plugins again when the window becomes the key window. */
  function follow() {
    host.on("window-active", () => {
      for (const plugin of shown) if (declarations(plugin)?.accounts) readStates(plugin);
    });
  }

  /** The status core.accounts: the accounts of each shown plugin that declares accounts, in the order of the plugin ids, or null while none shows. */
  function status() {
    if (shown.length === 0) return null;
    const plugins = shown.filter((plugin) => declarations(plugin)?.accounts).toSorted();
    return { plugins: plugins.map((plugin) => {
      try {
        return { plugin, accounts: list(plugin) };
      } catch (error) {
        // A record of another form is shown through the error display, and the status holds no account of that plugin.
        failed(plugin, error.message);
        return { plugin, accounts: [] };
      }
    }) };
  }

  /** Registers fn(command, plugin) for each finished add; returns the function that removes it. */
  function onFinished(fn) {
    finishedListeners.add(fn);
    return () => { finishedListeners.delete(fn); };
  }

  /**
   * The account keys of core.session.secrets (docs/spec/plugins.md#custom-providers): check(item, plugin of the caller) refuses a caller of
   * another plugin, an account that is not defined and an account of a kind before any read; stored(item) reads the key with accountKeyGet
   * and answers it, or null, for the env message of the session only.
   */
  const keysOfSessions = {
    check({ plugin, account }, caller) {
      if (caller !== plugin) throw new Error(`account ${plugin}/${account} is read by ${plugin} only`);
      providedOf(plugin, account, NO_KEY);
    },
    async stored({ plugin, account }) {
      const answer = await host.call("accountKeyGet", { plugin, id: account });
      entries(keys, plugin).set(account, answer.found ? "set" : "unset");
      return answer.found ? answer.value : null;
    },
  };

  return { sessionKeys: keysOfSessions, add, remove, login, loginCancel, logout, keySet, keyClear, modelAdd, modelSet, modelRemove, list, show, follow, status, records, onFinished };
}
