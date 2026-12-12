// core.session.secrets of the main page (docs/spec/plugins.md#owned-sessions, docs/spec/settings.md#secret-settings,
// docs/spec/persistent-services.md#owned-session-messages) against the shared cases of docs/spec/cases/session-secrets.json, the workbench
// case session.secrets.refusals-and-env, and the page-wire case owned-sessions-secrets, which records the calls of the page: a consumer adds
// its secret settings to a deferred session that another surface owns. The refusals come in their order before any keychain read and any
// sidecar request, the core reads each value itself and sends the variables in one env message under the owner surface, and no reply or
// record holds a value.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
let pageMarkup;

// The shared cases: the settings of the plugin keys, the answers of the keychain and the requests with their answers.
const CASES = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/session-secrets.json", import.meta.url), "utf8"));
const SESSION = "term";
const CONSUMER = "keys";
const SIDECAR = "@scope/fixture-sidecar";
const OWNER = "tab-aaaaa1";
const CONSUMER_SURFACE = "tab-consumer";
// The stored value of the fixture keychain. It is a fixture text, and the test checks that no reply or record other than the env message
// of the sidecar holds it.
const VALUE = CASES.keychain["keys.token"].value;
const wire = selectPageWire("owned-sessions-secrets");
// The support modules below read host, so they are imported after the case is selected (scripts/check-page-wire-imports.mjs).
({ pageMarkup } = await import("./support/page-markup.mjs"));
wire.declareReply("sidecarSessions", { result: { sessions: [] } });
// The sidecar answers an open with the session ses-1 for a deferred open and ses-plain for any other, and every other message with its session.
wire.declareReply("sidecarSend", ({ payload: { body } }) => ({ result: body.operation === "open"
  ? { session: body.deferred === true ? "ses-1" : "ses-plain", creation: body.session.creation }
  : { session: body.session } }));

const markup = pageMarkup();
const dom = new JSDOM(markup, { url: "http://localhost/", pretendToBeVisual: true });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
for (const [name, value] of Object.entries({ window: dom.window, document: dom.window.document, location: dom.window.location,
  getComputedStyle: dom.window.getComputedStyle.bind(dom.window), CSS: dom.window.CSS, PointerEvent: dom.window.PointerEvent,
  MouseEvent: dom.window.MouseEvent, ErrorEvent: dom.window.ErrorEvent,
  addEventListener: dom.window.addEventListener.bind(dom.window), dispatchEvent: dom.window.dispatchEvent.bind(dom.window),
  devicePixelRatio: dom.window.devicePixelRatio })) {
  Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
}
Object.defineProperty(document.getElementById("plane"), "clientWidth", { value: 1600 });
Object.defineProperty(document.getElementById("plane"), "clientHeight", { value: 1200 });
Object.defineProperty(document, "adoptedStyleSheets", { value: [] });

const manifest = {
  id: SESSION, name: SESSION, description: "검사용 표면.", maker: "soksak fixtures", mark: "f", icon: "<path/>",
  surface: { composition: { kind: "view", page: "ui/index.html", regions: [{ name: "page", kind: "document", input: "native" }], overlays: [] } },
  dependencies: { [SIDECAR]: "1.0.0" },
  sessions: true,
};
const { installEnvironment } = await import("../environment.js");
assert.deepEqual(installEnvironment({
  runtime: "runtime",
  workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: SESSION, title: "t" }] } } },
  sidebars: { sets: [], links: [] },
}, { plugins: [{ id: SESSION, package: "@fixture/session", version: "0.0.1", folder: "/installed/plugin", manifest }] }), [], "the fixture environment refused a plugin");
const { registry } = await import("../exposure.js");
registry.declare("core", JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes);
const { begin } = await import("../projects.js");
const plane = await import("../plane.js");
const { installCoreExposure } = await import("../core-exposure.js");
const owned = await import("../owned-sessions.js");
const { createSecretSettings } = await import("../settings-secret.js");
const { flushEvents } = await import("../page-log.js");
const { logGate, logPolicyOf } = await import("../log-gate.js");
logGate.set(logPolicyOf({ lifecycle: "info" }));
const { pageMemorySaver } = await import("./support/memory-saver.mjs");
await installCoreExposure({ home: { state: () => null }, renames: { state: () => null }, chrome: () => null, drawn: async () => {},
  memorySaver: await pageMemorySaver() });
plane.nameWindow("main");
begin({ common: { "diagnostics.log": { lifecycle: "info" } }, open: [], projects: [{ id: "prj-aaaaaa", root: "/work/project", spaces: [
  { id: "spc-aaaaaa", title: "SPACE1", layout: { focusedId: "main", named: 0, windowSidebars: {}, sidebars: {}, leader: "main", lastCard: 1, state: {
    root: { card: "main", data: { tabs: [{ id: OWNER, plugin: SESSION, title: SESSION, origin: { directory: null }, role: null }], activeId: OWNER } } } } },
], activeSpaceId: "spc-aaaaaa", named: 2 }] });

// The secret settings of the shared cases: the settings of keys, each secret one with its consumer. Each keychain call is answered with the
// entry of the case for its setting and recorded by its setting.
const definitions = Object.fromEntries(CASES.settings.map(({ key, kind, consumer }) =>
  [`${CONSUMER}.${key}`, kind === "secret" ? { type: "secret", plugin: CONSUMER, consumer } : { type: "string", plugin: CONSUMER }]));
const keychainCalls = [];
const secrets = createSecretSettings({
  call: async (name, { plugin, key }) => {
    assert.equal(name, "secretGet");
    keychainCalls.push(`${plugin}.${key}`);
    const answer = CASES.keychain[`${plugin}.${key}`] ?? { found: false, value: "" };
    if (answer.error !== undefined) throw new Error(answer.error);
    return answer;
  },
  definitions: () => definitions,
  surfacePlugin: (surface) => ({ [OWNER]: SESSION, [CONSUMER_SURFACE]: CONSUMER })[surface] ?? null,
  changed: () => {},
});
// The account keys of the shared cases (docs/spec/plugins.md#custom-providers): each read of accountKeyGet is recorded as <plugin>/account/<id>.
const accountKeys = {
  check: ({ plugin, account }, surface) => {
    const surfaceOf = { [OWNER]: SESSION, [CONSUMER_SURFACE]: CONSUMER }[surface] ?? null;
    if (surfaceOf !== plugin) throw new Error(`account ${plugin}/${account} is read by ${plugin} only`);
    const record = CASES.accounts.find((item) => item.id === account);
    if (record === undefined) throw new Error(`account ${account} is not defined`);
    if (record.provider === null) throw new Error(`account ${account} has no key, it logs in`);
  },
  stored: async ({ plugin, account }) => {
    keychainCalls.push(`${plugin}/account/${account}`);
    const answer = CASES.accountKeys[`${plugin}/account/${account}`] ?? { found: false, value: "" };
    return answer.found ? answer.value : null;
  },
};
const CALLERS = { owner: OWNER, consumer: CONSUMER_SURFACE };
const SIZE = { width: 640, height: 384, scale: 2 };
let started = false;
let sentBefore = 0;

test("the owner opens ses-plain, which starts at its open, and the deferred session ses-1", async () => {
  await owned.startOwnedSessions();
  assert.deepEqual(await owned.openOwnedSession({ plugin: SESSION, params: {}, size: SIZE }, OWNER), { session: "ses-plain" });
  assert.deepEqual(await owned.openOwnedSession({ plugin: SESSION, params: {}, size: SIZE, deferred: true,
    env: [{ name: "API_TOKEN", value: "open-value" }] }, OWNER), { session: "ses-1" });
});

// The page holds one window for the file, so the cases run in the order of the file, which starts ses-1 only for its last cases.
for (const kase of CASES.cases) {
  // contract: session.secrets.refusals-and-env
  test(`session-secrets.json: ${kase.name}`, async () => {
    if (kase.started && !started) {
      assert.deepEqual(await owned.startOwnedSession({ session: "ses-1" }, OWNER), { session: "ses-1" });
      started = true;
    }
    assert.equal(started, kase.started, "a case without started follows a case that started ses-1");
    keychainCalls.length = 0;
    sentBefore = wire.calls.length;
    const answer = owned.addSessionSecrets(kase.params, CALLERS[kase.caller], secrets, accountKeys);
    if (kase.error === null) assert.deepEqual(await answer, {});
    else await assert.rejects(answer, { message: kase.error });
    assert.deepEqual(keychainCalls, kase.reads);
    // The page may flush its log meanwhile; no other call than the env message is sent.
    const sent = wire.calls.slice(sentBefore).filter(({ name }) => name !== "log");
    if (kase.env === null) {
      assert.deepEqual(sent.map(({ name }) => name), [], "the case sent a call");
      return;
    }
    assert.equal(sent.length, 1);
    assert.equal(sent[0].name, "sidecarSend");
    assert.equal(sent[0].payload.surface, OWNER);
    assert.deepEqual(sent[0].payload.body, { operation: "env", session: "ses-1", env: kase.env });
  });
}

test("no call of the page other than the env message holds the value", async () => {
  await flushEvents();
  // Not the status, not an event, not a log record.
  const holders = wire.calls.filter((call) => !(call.name === "sidecarSend" && call.payload?.body?.operation === "env") &&
    (JSON.stringify(call).includes(VALUE) || JSON.stringify(call).includes(CASES.accountKeys["keys/account/mesh"].value)));
  assert.deepEqual(holders.map(({ name }) => name), []);
  assert.equal(JSON.stringify(owned.ownedSessionsState()).includes(VALUE), false);
  await wire.finish();
});
