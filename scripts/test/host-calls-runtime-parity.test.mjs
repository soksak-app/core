// Checks that the secret host calls of both runtimes name their commands, and that the surface allowlist of the Tauri host equals the
// command set of the page wire that the Tauri runtime declares. The host tests of packages/host/tauriv2 and packages/host/gpuikit keep
// the registration of the commands; this repository test reads the runtime declarations and the Tauri host source together.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";

const REPO = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const read = (path) => readFileSync(join(REPO, path), "utf8");
const SECRET_CALLS = [
  ["secretSet", "secret_set"],
  ["secretGet", "secret_get"],
  ["secretDelete", "secret_delete"],
  // The key of an account of a custom provider (docs/spec/native-surfaces.md#account-runs).
  ["accountKeySet", "account_key_set"],
  ["accountKeyGet", "account_key_get"],
  ["accountKeyDelete", "account_key_delete"],
];

const mapsSecretCalls = (runtime) => {
  const source = read(runtime);
  for (const [call, command] of SECRET_CALLS) {
    assert.ok(source.includes(`${call}: "${command}"`), `${call} is not mapped to ${command} in ${runtime}`);
  }
};
test("apps/tauriv2/runtime/index.js maps each secret host call to its command", () => mapsSecretCalls("apps/tauriv2/runtime/index.js"));
test("apps/gpuikit/runtime/index.js maps each secret host call to its command", () => mapsSecretCalls("apps/gpuikit/runtime/index.js"));

test("the surface allowlist of the Tauri host equals the command set of the surface wire of its runtime", () => {
  const rust = read("packages/host/tauriv2/src/bindings.rs");
  const declared = /pub\(crate\) const SURFACE_COMMANDS: &\[&str\] = &\[([\s\S]*?)\];/.exec(rust);
  assert.ok(declared, "SURFACE_COMMANDS is declared in packages/host/tauriv2/src/bindings.rs");
  const allowed = [...declared[1].matchAll(/"([^"]*)"/g)].map((match) => match[1]).sort();
  const source = read("apps/tauriv2/runtime/index.js");
  const start = source.indexOf("function surfaceWire(");
  const end = source.indexOf("export const page");
  assert.ok(start >= 0 && end > start, "surfaceWire is declared before page");
  const wire = source.slice(start, end);
  const fromRuntime = [];
  // command: "name" entries, then request("name", "command") entries whose command is the text that follows the name.
  for (const part of wire.split('command: "').slice(1)) fromRuntime.push(part.split('"')[0]);
  for (const part of wire.split('", "').slice(1)) {
    const name = part.split('"')[0];
    if (/^[a-z_]+$/.test(name)) fromRuntime.push(name);
  }
  const runtimeCommands = [...new Set(fromRuntime)].sort();
  assert.deepEqual(allowed, runtimeCommands);
});
