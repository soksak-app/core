// The accounts of the plugins of a window (docs/spec/plugins.md#accounts). The host calls are answered by the page-wire cases accounts-*
// (docs/spec/cases/page-wire/README.md), and the plugin key accounts is kept by the plugin store of plugin-data.js.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { host, selectPageWire } from "@soksak/runtime";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const { configureData, declareProjectData, viewDataOf } = await import("../plugin-data.js");
const { createAccounts } = await import("../accounts.js");

// The plugin store of the host: the entries of each plugin.
const entries = {};
configureData({
  data: {
    get: () => ({}),
    set: async () => { throw new Error("an account record was written as project data"); },
    plugin: {
      get: (plugin) => entries[plugin] ?? {},
      put: async (plugin, key, entry, base, fallback) => {
        const stored = entries[plugin]?.[key]?.value ?? fallback;
        if (base !== undefined && JSON.stringify(stored) !== JSON.stringify(base)) return false;
        entries[plugin] = { ...entries[plugin], [key]: entry };
        return true;
      },
    },
  },
});
declareProjectData("agents", { accounts: { schema: { type: "array" }, default: [], scope: "plugin" } });
declareProjectData("notes", {});

const PATTERNS = [{ pattern: "[a-z]+" }, { pattern: "/.+" }];
const DECLARED = {
  accounts: {
    kinds: [{ value: "claude", label: "Claude Code" }, { value: "codex", label: "Codex" }],
    programs: { status: "account-status", login: "account-login", logout: "account-logout" },
  },
  programs: Object.fromEntries(["account-status", "account-login", "account-logout"].map((name) =>
    [name, { program: "plugin:bin/account.mjs", args: PATTERNS }])),
};

// The replies of the host to the calls of each case, in the order of the calls: the folder of the homes of the plugin in the shared root
// (docs/spec/plugins.md#account-homes), and the outcome of each run of an account program (the stdout and stderr of the program, its exit
// code, and the run that is held).
const FOLDER = "/Users/person/Library/Application Support/soksak/accounts/agents";
const homes = () => ({ result: { folder: FOLDER } });
const run = (code, stdout, stderr) => ({ result: { code, stdout, stderr, truncated: { stdout: false, stderr: false } } });
const LOGGED_OUT = '{"login":false,"source":null,"until":null,"usage":[]}\n';
const REPLIES = {
  "accounts-status-read": {
    accountHomes: [homes()],
    accountRun: [
      run(0, '{"login":true,"source":null,"until":"2026-12-01T09:00:00+09:00","usage":[{"label":"5시간","used":42,"resets":"2026-11-26T15:00:00+09:00"}]}\n', ""),
      run(1, "", "codex: command not found\n"),
      run(0, "not json", ""),
      run(0, LOGGED_OUT, ""),
    ],
  },
  "accounts-add-remove": {
    accountHomeCreate: [{ error: "the home of account work holds an account of kind codex" }, { result: null }],
    accountHomes: [homes()],
    accountRun: [run(0, LOGGED_OUT, ""), run(0, "", "")],
  },
  "accounts-add-draft": {
    accountHomes: [homes(["work"]), homes(["work"])],
    accountHomeCreate: [{ result: null }],
    accountRun: [run(0, LOGGED_OUT, "")],
  },
  "accounts-remove-logout-failed": {
    accountHomes: [homes()],
    accountRun: [run(1, "", "logout refused\n")],
  },
  "accounts-login": {
    accountHomes: [homes()],
    accountRun: [
      { result: null },
      run(0, "", ""),
      run(0, '{"login":true,"source":"환경 인증","until":"2026-12-01T09:00:00+09:00","usage":[{"label":"5시간","used":42,"resets":"2026-11-26T15:00:00+09:00"}]}\n', ""),
      run(0, "", ""),
      run(0, LOGGED_OUT, ""),
    ],
    accountRunCancel: [{ result: null }],
  },
  "accounts-login-failed": {
    accountHomes: [homes()],
    accountRun: [
      run(1, "", "login refused\n"),
      run(0, '{"login":true,"source":null,"until":null,"usage":[]}\n', ""),
    ],
  },
};

/** Settles the runs that the commands and the notices started. */
const settled = () => new Promise((resolve) => setImmediate(resolve));
const store = (records) => { entries.agents = { accounts: { format: 1, value: records } }; };
const stored = () => entries.agents.accounts.value;

/** The accounts over the host of the selected case, with the record of the shown errors. */
function open(name) {
  const wire = selectPageWire(name);
  for (const [key, replies] of Object.entries(REPLIES[name] ?? {})) wire.declareReply(key, replies);
  const shown = [];
  let changes = 0;
  const accounts = createAccounts({
    host,
    declarations: (plugin) => (plugin === "agents" ? DECLARED : plugin === "notes" ? { accounts: null, programs: {} } : null),
    data: (plugin) => viewDataOf(null, plugin),
    changed: () => { changes += 1; },
    failed: (plugin, text) => shown.push([plugin, text]),
  });
  return { wire, accounts, shown, changes: () => changes };
}

test("showing a page runs status for each account in turn, a failure keeps the state before, and window-active reads again", { timeout: 5000 }, async () => {
  store([{ id: "work", kind: "claude" }, { id: "personal", kind: "codex" }]);
  const { wire, accounts, shown } = open("accounts-status-read");
  accounts.follow();
  assert.equal(accounts.status(), null);
  accounts.show(["agents"]);
  assert.deepEqual(accounts.status().plugins[0].accounts.map((item) => [item.id, item.login, item.usage, item.running]),
    [["work", null, [], false], ["personal", null, [], false]], "the accounts are not in the order in which they were added");
  await settled();
  await settled();
  assert.deepEqual(accounts.status(), { plugins: [{ plugin: "agents", accounts: [
    { id: "work", kind: "claude", provider: null, key: null, models: null, login: true, source: null, until: "2026-12-01T09:00:00+09:00",
      usage: [{ label: "5시간", used: 42, resets: "2026-11-26T15:00:00+09:00" }], running: false, error: null },
    { id: "personal", kind: "codex", provider: null, key: null, models: null, login: null, source: null, until: null, usage: [], running: false,
      error: "account personal: account-status exited with 1: codex: command not found" },
  ] }] });
  // A failed status run shows no toast: the account row draws the error inline and records it once (docs/spec/plugins.md#accounts).
  assert.deepEqual(shown, [], "a failed status run showed a toast");
  // Drawing the shown page again starts no run.
  accounts.show(["agents"]);
  await settled();
  assert.equal(wire.calls.length, 3);

  wire.deliverNotice({ event: "window-active" });
  await settled();
  await settled();
  assert.deepEqual(shown, [], "a failed status run showed a toast");
  assert.deepEqual(accounts.list("agents").map((item) => [item.id, item.login]), [["work", true], ["personal", false]],
    "a failed run replaced the state of its account");
  // The text of a failed run is the error of its account until a status run reads its state: the first account reads at the notice, so its error is cleared.
  assert.deepEqual(accounts.list("agents").map((item) => [item.id, item.error]), [
    ["work", "account work: account-status printed no JSON"],
    ["personal", null],
  ]);
  accounts.show([]);
  assert.equal(accounts.status(), null);
  await wire.finish();
});

test("an add creates or reuses the home in the shared root, shows the refusal of a home of another kind, and a remove keeps the home", { timeout: 5000 }, async () => {
  store([]);
  const { wire, accounts } = open("accounts-add-remove");
  const finished = [];
  accounts.onFinished((command, plugin) => finished.push([command, plugin]));
  // The home of an identifier that another application added with another kind refuses the add with that kind.
  await assert.rejects(accounts.add({ plugin: "agents", id: "work", kind: "claude" }), new Error("the home of account work holds an account of kind codex"));
  assert.deepEqual(stored(), [], "a refused add stored a record");
  assert.deepEqual(await accounts.add({ plugin: "agents", id: "personal", kind: "claude" }), { id: "personal" });
  assert.deepEqual(stored(), [{ id: "personal", kind: "claude" }]);
  assert.deepEqual(finished, [["core.accounts.add", "agents"]]);
  await settled();
  assert.equal(accounts.list("agents")[0].login, false);
  // Every program of the account runs in the home of the shared root, the home that each application names for the account.
  assert.deepEqual(wire.calls.filter((call) => call.name === "accountRun").map((call) => call.payload.args), [["claude", `${FOLDER}/personal`]]);
  assert.equal(await accounts.remove({ plugin: "agents", id: "personal" }), null);
  assert.deepEqual(stored(), []);
  assert.deepEqual(accounts.list("agents"), []);
  // The removal runs the logout in that home and removes no home, because another application may still use it.
  assert.deepEqual(wire.calls.map((call) => call.name), ["accountHomeCreate", "accountHomeCreate", "accountHomes", "accountRun", "accountRun"]);
  await wire.finish();
});

test("a remove runs the logout of the account before it removes the record and the home, and a failed logout keeps both", { timeout: 5000 }, async () => {
  store([{ id: "work", kind: "claude" }]);
  const { wire, accounts } = open("accounts-remove-logout-failed");
  await assert.rejects(accounts.remove({ plugin: "agents", id: "work" }), /^Error: account work: account-logout exited with 1: logout refused$/);
  assert.deepEqual(stored(), [{ id: "work", kind: "claude" }], "a failed logout removed the record");
  assert.deepEqual(accounts.list("agents").map((item) => item.id), ["work"]);
  await wire.finish();
});

test("a login reports running until it ends, a cancel ends it, and a login and a logout read the status after them", { timeout: 5000 }, async () => {
  store([{ id: "work", kind: "claude" }]);
  const { wire, accounts } = open("accounts-login");
  // The run of the login is held until the test cancels it; the cancel is the next call of the case.
  wire.holdNext("accountRun");
  const first = accounts.login({ plugin: "agents", id: "work" });
  await settled();
  assert.equal(accounts.list("agents")[0].running, true);
  for (const refused of [
    () => accounts.login({ plugin: "agents", id: "work" }),
    () => accounts.logout({ plugin: "agents", id: "work" }),
    () => accounts.remove({ plugin: "agents", id: "work" }),
  ]) await assert.rejects(refused(), /^Error: the login of account work is running$/);
  assert.equal(await accounts.loginCancel({ plugin: "agents", id: "work" }), null);
  wire.release("accountRun");
  assert.equal(await first, null);
  assert.equal(accounts.list("agents")[0].running, false);

  assert.equal(await accounts.login({ plugin: "agents", id: "work" }), null);
  await settled();
  assert.equal(accounts.list("agents")[0].login, true);
  assert.equal(accounts.list("agents")[0].source, "환경 인증", "the source of the login was not read");
  assert.equal(await accounts.logout({ plugin: "agents", id: "work" }), null);
  await settled();
  assert.equal(accounts.list("agents")[0].login, false);
  await wire.finish();
});

test("a login that exits with another status reads the status after its exit and still shows its failure", { timeout: 5000 }, async () => {
  store([{ id: "work", kind: "claude" }]);
  const { wire, accounts } = open("accounts-login-failed");
  await assert.rejects(accounts.login({ plugin: "agents", id: "work" }), /^Error: account work: account-login exited with 1: login refused$/);
  await settled();
  assert.equal(accounts.list("agents")[0].running, false);
  assert.equal(accounts.list("agents")[0].login, true, "the status after the exit was not read");
  await wire.finish();
});

test("the commands refuse what the contract refuses before any host call", { timeout: 5000 }, async () => {
  store([{ id: "work", kind: "claude" }]);
  const { wire, accounts } = open("accounts-refused");
  const refusals = [
    [() => accounts.add({ plugin: "notes", id: "a", kind: "claude" }), "plugin notes declares no accounts"],
    [() => accounts.add({ plugin: "other", id: "a", kind: "claude" }), "plugin other declares no accounts"],
    [() => accounts.add({ plugin: "agents", id: "", kind: "claude" }), "소문자, 숫자, _ - 만 쓸 수 있다."],
    [() => accounts.add({ plugin: "agents", id: "a".repeat(41), kind: "claude" }), "소문자, 숫자, _ - 만 쓸 수 있다."],
    [() => accounts.add({ plugin: "agents", id: "Work", kind: "claude" }), "소문자, 숫자, _ - 만 쓸 수 있다."],
    [() => accounts.add({ plugin: "agents", id: "업무", kind: "claude" }), "소문자, 숫자, _ - 만 쓸 수 있다."],
    [() => accounts.add({ plugin: "agents", id: "a b", kind: "claude" }), "소문자, 숫자, _ - 만 쓸 수 있다."],
    [() => accounts.add({ plugin: "agents", id: "work", kind: "claude" }), "이미 있는 식별자다."],
    [() => accounts.add({ plugin: "agents", id: "a", kind: "gemini" }), "account kind gemini is not declared by agents"],
    [() => accounts.remove({ plugin: "agents", id: "other" }), "account other is not defined"],
    [() => accounts.loginCancel({ plugin: "agents", id: "work" }), "no login of account work is running"],
  ];
  for (const [call, text] of refusals) await assert.rejects(call(), new Error(text));

  for (const [records, reason] of [
    [[{ id: "work" }], "record 0 must be {id, kind}"],
    [[{ id: "work", name: "업무", kind: "claude" }], "record 0 must be {id, kind}"],
    [[{ id: "Work", kind: "claude" }], "record 0 id \"Work\" is not an account identifier"],
    [[{ id: "a".repeat(41), kind: "claude" }], `record 0 id "${"a".repeat(41)}" is not an account identifier`],
    [[{ id: "work", kind: "gemini" }], "record 0 kind \"gemini\" is not declared"],
    [[{ id: "work", kind: "claude" }, { id: "work", kind: "codex" }], "id work repeats"],
  ]) {
    store(records);
    assert.throws(() => accounts.list("agents"), new Error(`plugin agents data accounts: ${reason}`));
  }
  assert.equal(wire.calls.length, 0);
  await wire.finish();
});

test("the identifier of the new account row is empty before the change that shows the record of a stored add", { timeout: 5000 }, async () => {
  // The shared cases docs/spec/cases/account-add-draft.json; the settings tab keeps the identifier as settings-ui.js does: a finished add
  // empties it, and each change draws the row, whose error display records the error of the identifier against the listed accounts.
  const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/account-add-draft.json", import.meta.url), "utf8"));
  const { accountIdError } = await import("../settings-account-state.js");
  store([]);
  const wire = selectPageWire("accounts-add-draft");
  for (const [key, replies] of Object.entries(REPLIES["accounts-add-draft"])) wire.declareReply(key, replies);
  let identifier = "";
  const errors = [];
  const accounts = createAccounts({
    host,
    declarations: (plugin) => (plugin === "agents" ? DECLARED : null),
    data: (plugin) => viewDataOf(null, plugin),
    changed: () => {
      const error = accountIdError(identifier, accounts.list("agents"));
      if (error !== null) errors.push(error);
    },
    failed: () => {},
  });
  accounts.onFinished((command) => { if (command === "core.accounts.add") identifier = ""; });
  for (const item of cases) {
    assert.deepEqual(item.records, stored().map((record) => record.id), `${item.name}: the records before the add`);
    identifier = item.id;
    errors.length = 0;
    await accounts.add({ plugin: "agents", id: item.id, kind: item.kind }).catch(() => {});
    await settled();
    assert.deepEqual(stored().map((record) => record.id), item.stored, item.name);
    assert.equal(identifier, item.identifier, item.name);
    if (item.errors !== undefined) assert.deepEqual(errors, item.errors, item.name);
  }
  await wire.finish();
});

// Custom providers (F2176, docs/spec/plugins.md#custom-providers): a declared provider names the interface of a kind and a gateway base;
// its accounts hold a key in the keychain through the host calls accountKey*, run no account program, and keep a model mapping. Fake keys.
const MESH = "https://ai-mesh.24x365.online";
const PROVIDED = {
  ...DECLARED,
  accounts: { ...DECLARED.accounts, providers: [
    { id: "mesh-claude", label: "AI Mesh (Claude Code)", interface: "claude", base: MESH, models: [{ alias: "haiku", model: "claude-haiku-4.5" }] },
    { id: "mesh-codex", label: "AI Mesh (Codex)", interface: "codex", base: MESH },
  ] },
};

/** The accounts over the host of the selected case with the providers declared. */
function openProvided(name) {
  const wire = selectPageWire(name);
  const accounts = createAccounts({
    host, declarations: (plugin) => (plugin === "agents" ? PROVIDED : null), data: (plugin) => viewDataOf(null, plugin),
    changed: () => {}, failed: () => {},
  });
  return { wire, accounts };
}

test("an add of a provider account stores the models of the provider and its key in the keychain, and a remove deletes the key", { timeout: 5000 }, async () => {
  store([]);
  const { wire, accounts } = openProvided("accounts-provider-add");
  await assert.rejects(accounts.add({ plugin: "agents", id: "c", kind: "claude", key: "fake-key-0000" }), new Error("account kind claude takes no key"));
  assert.deepEqual(await accounts.add({ plugin: "agents", id: "mesh", kind: "mesh-claude", key: "fake-key-0000" }), { id: "mesh" });
  assert.deepEqual(stored(), [{ id: "mesh", kind: "mesh-claude", models: [{ alias: "haiku", model: "claude-haiku-4.5" }] }]);
  assert.ok(!JSON.stringify(stored()).includes("fake-key"), "the record holds the key");
  await settled();
  const [listed] = accounts.list("agents");
  assert.deepEqual({ provider: listed.provider, key: listed.key, login: listed.login, models: listed.models }, {
    provider: "mesh-claude", key: "set", login: null, models: [{ alias: "haiku", model: "claude-haiku-4.5", error: null }],
  });
  assert.ok(!JSON.stringify(accounts.status()).includes("fake-key"), "the status holds the key");
  assert.equal(await accounts.remove({ plugin: "agents", id: "mesh" }), null);
  assert.deepEqual(stored(), []);
  await wire.finish();
});

test("the key of a provider account is set and cleared, and a kind account has no key", { timeout: 5000 }, async () => {
  store([{ id: "mesh", kind: "mesh-codex", models: [] }]);
  const { wire, accounts } = openProvided("accounts-provider-key");
  accounts.show(["agents"]);
  await settled();
  // The kind account joins after the page read its accounts, so its status program does not run in this case.
  store([{ id: "mesh", kind: "mesh-codex", models: [] }, { id: "work", kind: "claude" }]);
  assert.equal(accounts.list("agents")[0].key, "unset");
  assert.equal(accounts.list("agents")[1].key, null);
  await assert.rejects(accounts.keySet({ plugin: "agents", id: "work", value: "fake-key-0001" }), new Error("account work has no key, it logs in"));
  await assert.rejects(accounts.keySet({ plugin: "agents", id: "mesh", value: "" }), new Error("the key of account mesh is empty"));
  assert.equal(await accounts.keySet({ plugin: "agents", id: "mesh", value: "fake-key-0001" }), null);
  assert.equal(accounts.list("agents")[0].key, "set");
  assert.equal(await accounts.keyClear({ plugin: "agents", id: "mesh" }), null);
  assert.equal(accounts.list("agents")[0].key, "unset");
  accounts.show([]);
  await wire.finish();
});

test("the + button appends a row, a row is set and removed, and an empty or repeated alias is an error line of its row", { timeout: 5000 }, async () => {
  store([{ id: "mesh", kind: "mesh-claude", models: [] }, { id: "work", kind: "claude" }]);
  const { wire, accounts } = openProvided("accounts-provider-models");
  const rows = () => accounts.list("agents")[0].models;
  assert.equal(await accounts.modelAdd({ plugin: "agents", id: "mesh" }), null);
  assert.deepEqual(rows(), [{ alias: "", model: "", error: "별칭을 입력한다." }]);
  await accounts.modelSet({ plugin: "agents", id: "mesh", row: 1, alias: "haiku", model: "claude-haiku-4.5" });
  await accounts.modelAdd({ plugin: "agents", id: "mesh" });
  await accounts.modelSet({ plugin: "agents", id: "mesh", row: 2, alias: "haiku", model: "claude-sonnet-5" });
  await accounts.modelAdd({ plugin: "agents", id: "mesh" });
  await accounts.modelSet({ plugin: "agents", id: "mesh", row: 3, alias: "gpt", model: "gpt-5.6-luna" });
  assert.deepEqual(rows().map((row) => row.error), [null, "이미 있는 별칭이다.", "opus, sonnet, haiku, fast 중 하나다."]);
  await accounts.modelRemove({ plugin: "agents", id: "mesh", row: 2 });
  assert.deepEqual(stored()[0].models, [{ alias: "haiku", model: "claude-haiku-4.5" }, { alias: "gpt", model: "gpt-5.6-luna" }]);
  await assert.rejects(accounts.modelRemove({ plugin: "agents", id: "mesh", row: 3 }), new Error("account mesh has no models row 3"));
  await assert.rejects(accounts.modelAdd({ plugin: "agents", id: "work" }), new Error("account work has no model mapping"));
  assert.equal(wire.calls.length, 0);
  await wire.finish();
});
