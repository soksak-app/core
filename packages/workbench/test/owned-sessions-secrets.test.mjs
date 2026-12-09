// core.session.secrets of the main page against the page-wire case owned-sessions-secrets (docs/spec/plugins.md#owned-sessions,
// docs/spec/settings.md#secret-settings, docs/spec/persistent-services.md#owned-session-messages): a consumer adds its secret settings to
// a deferred session that another surface owns. The refusals come in their order before any keychain read and any sidecar request, the
// core reads each value itself and sends the variables in one env message under the owner surface, and no reply or record holds a value.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { pageMarkup } from "./support/page-markup.mjs";

const SESSION = "fixture-session";
const CONSUMER = "fixture-consumer";
const SIDECAR = "@scope/fixture-sidecar";
const OWNER = "tab-aaaaa1";
const CONSUMER_SURFACE = "tab-consumer";
// The stored value of the fixture keychain. It is a fixture text, and the case checks that no reply or record other than the env message
// of the sidecar holds it.
const VALUE = "fixture-stored-value";
const wire = selectPageWire("owned-sessions-secrets");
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

// The secret settings of the case: fixture-consumer.token, whose consumer is fixture-consumer, holds VALUE; fixture-consumer.empty holds
// no value; fixture-consumer.broken fails in the keychain; fixture-session.token is read by fixture-session only. Each keychain call is
// recorded by its name and setting.
const definitions = {
  "fixture-consumer.token": { type: "secret", plugin: CONSUMER, consumer: CONSUMER },
  "fixture-consumer.empty": { type: "secret", plugin: CONSUMER, consumer: CONSUMER },
  "fixture-consumer.broken": { type: "secret", plugin: CONSUMER, consumer: CONSUMER },
  "fixture-consumer.name": { type: "string", plugin: CONSUMER },
  "fixture-session.token": { type: "secret", plugin: SESSION, consumer: SESSION },
};
const keychainCalls = [];
const secrets = createSecretSettings({
  call: async (name, { plugin, key }) => {
    keychainCalls.push(`${name} ${plugin}.${key}`);
    if (key === "broken") throw new Error("keychain is locked");
    return key === "token" ? { found: true, value: VALUE } : { found: false, value: "" };
  },
  definitions: () => definitions,
  surfacePlugin: (surface) => ({ [OWNER]: SESSION, [CONSUMER_SURFACE]: CONSUMER })[surface] ?? null,
  changed: () => {},
});
const add = (params, surface = CONSUMER_SURFACE) => owned.addSessionSecrets(params, surface, secrets);
const TOKEN = { name: "API_TOKEN", plugin: CONSUMER, key: "token" };

test("core.session.secrets refuses, in its order, before any keychain read and any sidecar request, and sends the read values in one env message under the owner", async () => {
  await owned.startOwnedSessions();
  assert.deepEqual(await owned.openOwnedSession({ plugin: SESSION, params: {}, size: { width: 640, height: 384, scale: 2 } }, OWNER), { session: "ses-plain" });
  assert.deepEqual(await owned.openOwnedSession({ plugin: SESSION, params: {}, size: { width: 640, height: 384, scale: 2 }, deferred: true,
    env: [{ name: "API_TOKEN", value: "open-value" }] }, OWNER), { session: "ses-1" });
  const sent = wire.calls.length;
  // The form of secrets, before the session: the session of these requests is not open.
  for (const [given, refusal] of [
    [undefined, "core.session.secrets secrets must be a non-empty array of {name, plugin, key}"],
    [[], "core.session.secrets secrets must be a non-empty array of {name, plugin, key}"],
    [{ name: "A" }, "core.session.secrets secrets must be a non-empty array of {name, plugin, key}"],
    [[null], "core.session.secrets secrets[0] name must be a non-empty text without = or NUL"],
    [[{ ...TOKEN, name: "" }], "core.session.secrets secrets[0] name must be a non-empty text without = or NUL"],
    [[TOKEN, { ...TOKEN, name: "A=B" }], "core.session.secrets secrets[1] name must be a non-empty text without = or NUL"],
    [[{ ...TOKEN, name: "A\0B" }], "core.session.secrets secrets[0] name must be a non-empty text without = or NUL"],
    [[{ ...TOKEN, value: "x" }], "core.session.secrets secrets[0] has unknown member value"],
    [[{ name: "A", plugin: CONSUMER }], "core.session.secrets secrets[0] plugin and key must be non-empty texts"],
    [[{ name: "A", plugin: "", key: "token" }], "core.session.secrets secrets[0] plugin and key must be non-empty texts"],
    [[TOKEN, { ...TOKEN, key: "empty" }], "core.session.secrets secret API_TOKEN is given twice"],
  ]) {
    await assert.rejects(add({ session: "ses-missing", secrets: given }), { message: refusal }, JSON.stringify(given));
  }
  // The session, before the settings: the caller of these requests is no consumer.
  await assert.rejects(add({ session: "ses-missing", secrets: [TOKEN] }, OWNER), { message: "session ses-missing is not open" });
  await assert.rejects(add({ session: "ses-plain", secrets: [TOKEN] }, OWNER), { message: "session ses-plain is not deferred" });
  // Each setting in its order, before any read.
  await assert.rejects(add({ session: "ses-1", secrets: [{ name: "A", plugin: CONSUMER, key: "name" }, TOKEN] }),
    { message: "secret fixture-consumer.name is not a declared secret setting" });
  await assert.rejects(add({ session: "ses-1", secrets: [TOKEN] }, OWNER), { message: "secret fixture-consumer.token is read by fixture-consumer only" });
  await assert.rejects(add({ session: "ses-1", secrets: [TOKEN, { name: "B", plugin: SESSION, key: "token" }] }),
    { message: "secret fixture-session.token is read by fixture-session only" });
  assert.deepEqual(keychainCalls, []);
  // After the reads: a setting without a stored value and a keychain failure send nothing.
  await assert.rejects(add({ session: "ses-1", secrets: [TOKEN, { name: "EMPTY", plugin: CONSUMER, key: "empty" }] }),
    { message: "secret fixture-consumer.empty has no stored value for variable EMPTY" });
  await assert.rejects(add({ session: "ses-1", secrets: [{ name: "BROKEN", plugin: CONSUMER, key: "broken" }] }),
    { message: "secret fixture-consumer.broken: keychain is locked" });
  // The page may flush its log meanwhile; no sidecar message is sent.
  assert.deepEqual(wire.calls.slice(sent).filter(({ name }) => name !== "log").map(({ name }) => name), [], "a refused core.session.secrets sent a call");
  // The consumer adds the variable; the core sends one env message under the owner surface and answers {}.
  keychainCalls.length = 0;
  assert.deepEqual(await add({ session: "ses-1", secrets: [TOKEN] }), {});
  assert.deepEqual(keychainCalls, ["secretGet fixture-consumer.token"]);
  const envCalls = wire.calls.slice(sent).filter(({ payload }) => payload?.body?.operation === "env");
  assert.equal(envCalls.length, 1);
  assert.equal(envCalls[0].payload.surface, OWNER);
  assert.deepEqual(envCalls[0].payload.body, { operation: "env", session: "ses-1", env: [{ name: "API_TOKEN", value: VALUE }] });
  // The owner starts the session as before; a later request is refused as started.
  assert.deepEqual(await owned.startOwnedSession({ session: "ses-1" }, OWNER), { session: "ses-1" });
  await assert.rejects(add({ session: "ses-1", secrets: [TOKEN] }), { message: "session ses-1 has started" });
  await flushEvents();
  // No call of the page other than the env message holds the value: not the status, not an event, not a log record.
  const holders = wire.calls.filter((call) => call !== envCalls[0] && JSON.stringify(call).includes(VALUE));
  assert.deepEqual(holders.map(({ name }) => name), []);
  assert.equal(JSON.stringify(owned.ownedSessionsState()).includes(VALUE), false);
  await wire.finish();
});
