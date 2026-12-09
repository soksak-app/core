// The secret settings of a deferred owned session end to end (F1968-1; docs/spec/plugins.md#owned-sessions,
// docs/spec/settings.md#secret-settings, docs/spec/persistent-services.md#owned-session-messages). The fixture plugin secretsession owns
// a deferred session of its fixture sidecar secretprobe, and the fixture plugin secretconsumer, the consumer of its secret setting
// `token`, adds that setting to the environment of the session with core.session.secrets. On each host the check requires that:
// 1. after core.settings.secret.set of the fixture value, a deferred open, core.session.secrets from the consumer surface and
//    core.session.start from the owner surface, the child process of the session reads the variable in its environment: the screen
//    holds the 64-bit FNV-1a digest of the fixture value, which the child computes from its environment (secretprobe digest.rs);
// 2. no reply that the check received, no transcript line of the window and no file of the configuration folder, its records, its
//    logs, the standard error of the host and of the sidecars and its settings files among them, holds the value;
// 3. the setting is cleared again, in the body and in a cleanup that runs when the body fails.
// The value is only the fixture text probe-secret-F1968, and no message of the check names it.
//
// The keychain item lies under the service of the configuration folder of the check, never under that of the application of a
// person (F2091, docs/spec/settings.md#secret-settings): the check application runs with `--config-dir` of a folder of its own
// (`configDir` of packages/window-check/app.mjs:95: SOKSAK_CONFIG_DIR, else soksak-check-<app> under SOKSAK_CONFIG_ROOT or the
// temporary folder), which is not the default configuration folder `<user configuration folder>/<identifier>` unless
// SOKSAK_CONFIG_DIR names that folder, and every keychain call of the hosts takes the hashed service of a folder that is not the
// default one:
// - Go (wailsv3, mygo): Host.SecretSet, SecretGet and SecretDelete (packages/host/go/src/secret.go:153, 162, 171) call
//   h.secretService() (secret.go:58), which compares h.configDir with DefaultConfigDirectory(identifier) (secret.go:24, the function
//   that host.go:165 uses without --config-dir) in secretServiceOf (secret.go:47) and gives
//   `app.soksak.plugin-secret.<first 12 hex of sha256>` for any other folder (secret.go:53);
// - Rust (tauriv2, and gpuikit through the host-call table packages/workbench-gpuikit/src/host_calls.rs): the bindings secret_set,
//   secret_get and secret_delete (packages/host/tauriv2/src/bindings.rs:676, 685, 693) call soksak_host::secret_service
//   (packages/host/rust/src/host.rs:231),
//   which compares config_directory with default_config_directory_in (workspace.rs:36, the folder that host.rs:220 uses without
//   --config-dir) in secret::service_of (packages/host/rust/src/secret.rs:39) and gives the hashed service for any other folder.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh, recordCatalog } from "./fixture.mjs";

const OWNER = "secretsession";
const CONSUMER = "secretconsumer";
const KEY = "token";
const VARIABLE = "PROBE_SECRET";
// The fixture value of the secret setting; no assertion message prints it.
const VALUE = "probe-secret-F1968";
// The transcript lines are the records workbench.record.info; every class is stored down to trace, except the frames, so a value in
// any record of the run would be in the event files that the check reads.
const LOG = { lifecycle: "trace", input: "trace", call: "trace", io: "trace", frame: "info" };

/** The 64-bit FNV-1a digest of the UTF-8 bytes of text as 16 lowercase hexadecimal digits (secretprobe src/digest.rs). */
function fnv1a64(text) {
  let hash = 0xcbf29ce484222325n;
  for (const byte of Buffer.from(text, "utf8")) {
    hash = ((hash ^ BigInt(byte)) * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return hash.toString(16).padStart(16, "0");
}

/** The entries of folder, none for a folder that the running application removed meanwhile. */
function entriesOf(folder) {
  try {
    return readdirSync(folder, { withFileTypes: true });
  } catch (error) {
    if (error.code === "ENOENT") return [];
    throw error;
  }
}

/** Whether the file holds text; a file that the running application removed meanwhile holds nothing. */
function holds(file, text) {
  try {
    return readFileSync(file).includes(text);
  } catch (error) {
    if (error.code === "ENOENT") return false;
    throw error;
  }
}

/** Every regular file under folder, with its path. */
function filesUnder(folder) {
  return entriesOf(folder).flatMap((entry) => {
    const path = join(folder, entry.name);
    if (entry.isDirectory()) return filesUnder(path);
    return entry.isFile() ? [path] : [];
  });
}

/** Adds a card with a tab of plugin beside card and waits until the tab registers command; returns the tab. */
async function cardOf(s, card, side, plugin, command) {
  const { card: added } = await s.run("core.card.split", { card, side, plugin });
  const grid = await s.until("core.grid", (value) => value.cards.some((item) => item.id === added && item.tabs?.length > 0),
    `the card ${added} of ${plugin} did not appear`);
  const tab = grid.cards.find((item) => item.id === added).tabs[0].tab;
  s.cleanup(() => s.run("core.tab.close", { tab }));
  await s.until("core.surfaces", (list) => list.some((x) => x.surface === tab && x.exposes.includes(`command ${command}`)),
    `the surface ${tab} of ${plugin} did not register ${command}`);
  return tab;
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: a consumer adds its secret setting to a deferred session of another plugin, and only the process environment holds the value`, { timeout: 300000 }, async (t) => {
    const s = await open(t, app);

    s.step("prepare the fixture");
    await fresh(s, { log: LOG, reads: ["workbench.record.info"] });
    const plugins = (await s.get("core.plugins")).plugins;
    for (const id of [OWNER, CONSUMER]) {
      assert.ok(plugins.find((row) => row.id === id)?.installed, `the fixture plugin ${id} is not installed in the check configuration`);
    }
    const start = (await s.get("core.grid")).cards.find((item) => item.pane !== null);
    const owner = await cardOf(s, start.id, "bottom", OWNER, `${OWNER}.open`);
    const consumer = await cardOf(s, start.id, "right", CONSUMER, `${CONSUMER}.give`);
    const transcript = await s.transcript(recordCatalog(s.app));
    let stopped = false;
    s.cleanup(() => stopped ? undefined : transcript.stop());
    // The clear runs also when the body fails, so no check leaves the item in the keychain; a clear of a missing item is no error.
    s.cleanup(() => s.run("core.settings.secret.clear", { plugin: CONSUMER, key: KEY }));
    const replies = [];
    const run = async (name, params, surface) => {
      const reply = await s.run(name, params, surface);
      replies.push({ name, reply });
      return reply;
    };

    s.step("store the secret setting of the consumer");
    await run("core.settings.secret.set", { plugin: CONSUMER, key: KEY, value: VALUE });

    s.step("open a deferred session from the owner, add the secret from the consumer and start the session");
    const { session } = await run(`${OWNER}.open`, { variable: VARIABLE }, owner);
    assert.equal(typeof session, "string", "the deferred open answered no session");
    assert.equal(await run(`${CONSUMER}.give`, { session, name: VARIABLE }, consumer), null);
    // secretprobe answers the start after its child process wrote its line, so the read that follows reads it.
    await run(`${OWNER}.start`, { session }, owner);

    s.step("read the digest of the variable in the screen of the session");
    const { rows } = await run(`${OWNER}.read`, { session }, owner);
    assert.equal(rows[0], `${VARIABLE} fnv1a64 ${fnv1a64(VALUE)}`,
      "the child process of the session did not read the fixture value from its environment");
    await run(`${OWNER}.end`, { session }, owner);
    await run("core.settings.secret.clear", { plugin: CONSUMER, key: KEY });

    s.step("find the value in no reply, transcript line, record or file of the configuration folder");
    const lines = await transcript.stop();
    stopped = true;
    await s.flushLog();
    const holding = [
      ...replies.filter(({ reply }) => JSON.stringify(reply ?? null).includes(VALUE)).map(({ name }) => `the reply of ${name}`),
      ...lines.flatMap((line, index) => line.includes(VALUE) ? [`transcript line ${index}`] : []),
      ...filesUnder(s.app.configDir).filter((file) => holds(file, VALUE)),
    ];
    assert.deepEqual(holding, [], "these places hold the fixture secret value");
  });
}
