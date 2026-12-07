// Checks the core commands of secret settings and the status core.settings.secret (docs/spec/settings.md#secret-settings): the set and clear
// commands write and remove the keychain item, the read command returns the value only to the consumer, and the status reports set or unset.
import assert from "node:assert/strict";
import test from "node:test";
import { createSecretSettings } from "../settings-secret.js";

const definitions = {
  "tty.token": { type: "secret", consumer: "db", plugin: "tty" },
  "tty.name": { type: "string", plugin: "tty" },
};
const surfaces = { "sur-db": "db", "sur-tty": "tty" };

// The keychain answers the host calls of the secret commands; a call records its name, and fails for a key named broken.
function fixture(keychain = new Map()) {
  const calls = [];
  let changes = 0;
  const call = async (name, argument) => {
    calls.push(name);
    const account = `${argument.plugin}.${argument.key}`;
    if (argument.key === "broken") throw new Error("keychain is locked");
    if (name === "secretSet") keychain.set(account, argument.value);
    if (name === "secretDelete") keychain.delete(account);
    if (name === "secretGet") return { found: keychain.has(account), value: keychain.get(account) ?? "" };
    return null;
  };
  const secrets = createSecretSettings({ call, definitions: () => definitions, surfacePlugin: (surface) => surfaces[surface] ?? null, changed: () => { changes += 1; } });
  return { secrets, calls, keychain, changes: () => changes };
}

test("set writes the item and the status reports it as set", async () => {
  const { secrets, calls, keychain } = fixture();
  await secrets.set({ plugin: "tty", key: "token", value: "s3cret" });
  assert.deepEqual(calls, ["secretSet"]);
  assert.equal(keychain.get("tty.token"), "s3cret");
  assert.deepEqual(secrets.status(), { "tty.token": "set" });
});

test("clear removes the item and the status reports it as unset", async () => {
  const { secrets, calls, keychain } = fixture(new Map([["tty.token", "s3cret"]]));
  await secrets.clear({ plugin: "tty", key: "token" });
  assert.deepEqual(calls, ["secretDelete"]);
  assert.equal(keychain.has("tty.token"), false);
  assert.deepEqual(secrets.status(), { "tty.token": "unset" });
});

test("read returns the value to the consumer surface", async () => {
  const { secrets } = fixture(new Map([["tty.token", "s3cret"]]));
  assert.deepEqual(await secrets.read({ plugin: "tty", key: "token" }, "sur-db"), { value: "s3cret" });
});

test("read refuses any other caller by name, before the keychain is called", async () => {
  const { secrets, calls } = fixture(new Map([["tty.token", "s3cret"]]));
  await assert.rejects(secrets.read({ plugin: "tty", key: "token" }, "sur-tty"), { message: "secret tty.token is read by db only" });
  await assert.rejects(secrets.read({ plugin: "tty", key: "token" }, undefined), { message: "secret tty.token is read by db only" });
  assert.deepEqual(calls, []);
});

test("read of an unset key returns no value and is not an error", async () => {
  const { secrets } = fixture();
  assert.deepEqual(await secrets.read({ plugin: "tty", key: "token" }, "sur-db"), { value: null });
});

test("a key that is not a declared secret setting is refused before the keychain", async () => {
  const { secrets, calls } = fixture();
  await assert.rejects(secrets.set({ plugin: "tty", key: "name", value: "x" }), { message: "secret tty.name is not a declared secret setting" });
  await assert.rejects(secrets.clear({ plugin: "tty", key: "missing" }), { message: "secret tty.missing is not a declared secret setting" });
  assert.deepEqual(calls, []);
});

test("a value that is not a text is refused before the keychain", async () => {
  const { secrets, calls } = fixture();
  await assert.rejects(secrets.set({ plugin: "tty", key: "token", value: 3 }), { message: "secret tty.token: the value is not a text" });
  assert.deepEqual(calls, []);
});

test("a keychain failure is named with the setting and leaves the state as it was", async () => {
  const keychain = new Map();
  const { secrets, changes } = fixture(keychain);
  definitions["tty.broken"] = { type: "secret", consumer: "db", plugin: "tty" };
  await assert.rejects(secrets.set({ plugin: "tty", key: "broken", value: "x" }), { message: "secret tty.broken: keychain is locked" });
  assert.deepEqual(secrets.status(), {});
  assert.equal(changes(), 0);
  delete definitions["tty.broken"];
});

test("a change notifies the status once", async () => {
  const { secrets, changes } = fixture();
  await secrets.set({ plugin: "tty", key: "token", value: "s3cret" });
  assert.equal(changes(), 1);
});

// Opening the settings page reads every declared secret key, so a key that no command touched reports its stored state, and a key whose
// read fails has no state and is returned to the caller for the error display path (docs/spec/settings.md#secret-settings).
test("opening the page reads each declared secret key and reports its stored state", async () => {
  const keychain = new Map([["tty.token", "s3cret"]]);
  const calls = [];
  const call = async (name, argument) => {
    calls.push(`${name} ${argument.key}`);
    if (argument.key === "broken") throw new Error("keychain is locked");
    if (name === "secretGet") return { found: keychain.has(`${argument.plugin}.${argument.key}`), value: keychain.get(`${argument.plugin}.${argument.key}`) ?? "" };
    return null;
  };
  const declared = {
    "tty.token": { type: "secret", consumer: "db", plugin: "tty" },
    "tty.broken": { type: "secret", consumer: "db", plugin: "tty" },
    "tty.name": { type: "string", plugin: "tty" },
  };
  const secrets = createSecretSettings({ call, definitions: () => declared, surfacePlugin: () => null, changed: () => {} });
  const failed = await secrets.load();
  assert.deepEqual(calls.sort(), ["secretGet broken", "secretGet token"]);
  assert.deepEqual(secrets.status(), { "tty.token": "set" });
  assert.deepEqual(failed.map((entry) => [entry.key, entry.error.message]), [["tty.broken", "secret tty.broken: keychain is locked"]]);
});

// A platform without a keychain answers each keychain call with the refusal `not implemented on <os>`: the call fails as any keychain
// failure does, and the secret settings keep the refusal, which the page shows on every secret row (docs/spec/settings.md#secret-settings).
test("a keychain call that answers not implemented keeps the refusal for the secret rows", async () => {
  let changes = 0;
  const call = async () => { throw new Error("not implemented on linux"); };
  const secrets = createSecretSettings({ call, definitions: () => definitions, surfacePlugin: () => null, changed: () => { changes += 1; } });
  assert.equal(secrets.unsupported(), null);
  await assert.rejects(secrets.set({ plugin: "tty", key: "token", value: "x" }), { message: "secret tty.token: not implemented on linux" });
  assert.equal(secrets.unsupported(), "not implemented on linux");
  assert.deepEqual(secrets.status(), {});
  assert.equal(changes, 1);
  const failed = await secrets.load();
  assert.deepEqual(failed.map((entry) => entry.error.message), ["secret tty.token: not implemented on linux"]);
  assert.equal(secrets.unsupported(), "not implemented on linux");
  assert.equal(changes, 1, "the same refusal again changes nothing");
});
