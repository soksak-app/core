// Verifies the audit of the build environment, scripts/check-tools.mjs, that `make check-tools` runs before an install or a build:
// it reports the measured toolchain, accepts a pnpm and a node of the declared major version wherever pnpm is installed, rejects
// another version with the toolchain mismatch, and rejects an argument with the usage error. The versions that the installed tools do
// not have come from the fault injection points SOKSAK_FAULT_NODE_VERSION and SOKSAK_FAULT_PNPM_VERSION of the audit.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const AUDIT = join(ROOT, "scripts", "check-tools.mjs");
const declaredPnpm = JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8")).packageManager.slice("pnpm@".length);
const declaredNodeMajor = readFileSync(join(ROOT, ".node-version"), "utf8").trim().split(".")[0];

/** Runs the audit with `args` and the variables `env` added to the environment of the test. */
function audit(args = [], env = {}) {
  return spawnSync(process.execPath, [AUDIT, ...args], { cwd: ROOT, encoding: "utf8", env: { ...process.env, ...env }, timeout: 30000 });
}

test("valid workspace toolchain reports its measured build environment", { timeout: 60000 }, () => {
  const result = audit();
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.match(result.stdout, /^BUILD_ENVIRONMENT_READY node=v[^ ]+ pnpm=[^ ]+ runtime=[^ ]+\/[^ ]+ lockSHA256=[0-9a-f]{64}\n$/);
});

test("a standalone pnpm executable of the declared version is accepted", { timeout: 120000 }, (t) => {
  // A pnpm installed as a standalone executable outside an npm package, such as pnpm/action-setup on a GitHub runner, is also a
  // matching toolchain when it reports that version. The folder of the test holds such an executable, built from the fixture with the
  // declared version, and comes first in PATH.
  const folder = mkdtempSync(join(tmpdir(), "soksak-check-tools-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const env = { ...process.env, GOWORK: "off", CGO_ENABLED: "0" };
  const program = join(folder, `pnpm${execFileSync("go", ["env", "GOEXE"], { encoding: "utf8", env }).trim()}`);
  execFileSync("go", ["build", "-ldflags", `-X main.version=${declaredPnpm}`, "-o", program, "."], {
    cwd: join(ROOT, "scripts", "test", "fixtures", "check-tools", "pnpm"), env, stdio: ["ignore", "ignore", "inherit"],
  });
  // The variable PATH of Windows is named Path; the folder goes first in the variable of the system under its own name.
  const pathName = Object.keys(process.env).find((name) => name.toUpperCase() === "PATH") ?? "PATH";
  const result = audit([], { [pathName]: [folder, process.env[pathName]].join(delimiter) });
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.match(result.stdout, new RegExp(` pnpm=${RegExp.escape(declaredPnpm)} `));
});

test("a pnpm executable of the declared major version is accepted", { timeout: 60000 }, () => {
  // A build needs the major version of a tool, so another minor or patch version is a matching toolchain.
  const result = audit([], { SOKSAK_FAULT_PNPM_VERSION: `${declaredPnpm.split(".")[0]}.999.0` });
  assert.equal(result.status, 0, result.stdout + result.stderr);
});

test("a node executable of the declared major version is accepted", { timeout: 60000 }, () => {
  // The node check also compares the major version only.
  const result = audit([], { SOKSAK_FAULT_NODE_VERSION: `v${declaredNodeMajor}.999.0` });
  assert.equal(result.status, 0, result.stdout + result.stderr);
});

test("a pnpm executable of another version is a toolchain mismatch", { timeout: 60000 }, () => {
  const result = audit([], { SOKSAK_FAULT_PNPM_VERSION: "0.0.1" });
  assert.equal(result.status, 78, result.stdout + result.stderr);
  assert.match(result.stderr, /^TOOLCHAIN_MISMATCH: expected .* actual node=v[^ ]* pnpm=0\.0\.1 /);
});

test("unexpected arguments return the declared usage error", { timeout: 60000 }, () => {
  const result = audit(["unexpected"]);
  assert.equal(result.status, 78, result.stdout + result.stderr);
  assert.equal(result.stderr, "BUILD_DECLARATION_INVALID: usage: check-tools.mjs\n");
});
