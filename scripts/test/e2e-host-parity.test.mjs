import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { auditE2EHostParity } from "../check-e2e-host-parity.mjs";

test("every application E2E suite runs the same scenario through both adapters", () => {
  const result = auditE2EHostParity();
  assert.deepEqual(result.errors, []);
  assert.ok(result.shared.length >= 14, `expected the current shared suite inventory, got ${result.shared.length}`);
});

// The command runs the audit and reports it on every system; a command that compares its own URL with a path of another form runs
// nothing and exits with 0.
test("the command reports the audit of the application suites", { timeout: 30000 }, () => {
  const result = spawnSync(process.execPath, [fileURLToPath(new URL("../check-e2e-host-parity.mjs", import.meta.url))], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /^E2E host parity audit passed: \d+ shared app suites$/m);
});

// The unit tests of the window-check helpers are in e2e/test/ (docs/operations/examples.md#test-kinds), so every test file of
// the window-check folder is an application suite and no file name is exempt.
test("a window-check file that does not run both adapters is an error whatever its name", () => {
  const result = auditE2EHostParity(["app-contract.test.mjs"], () => 'import test from "node:test";\n');
  assert.deepEqual(result.errors, ["app-contract.test.mjs: app behavior test imports neither APPS nor mainPageApps"]);
});

const IMPORT = 'import { APPS, mainPageApps, open } from "@soksak/window-check/app.mjs";\n';
const audit = (body) => auditE2EHostParity(["probe.test.mjs"], () => IMPORT + body).errors;

// A window check iterates the applications of the session (Object.values(APPS)) or, when its subject is the main page or a
// modal web view, the applications that have one (mainPageApps()); a check over another set leaves a host out unseen.
test("a window check that iterates Object.values(APPS) or mainPageApps() passes", () => {
  assert.deepEqual(audit("for (const app of Object.values(APPS)) test(app.name, () => {});\n"), []);
  assert.deepEqual(audit("for (const app of await mainPageApps()) test(app.name, () => {});\n"), []);
  assert.deepEqual(audit("const names = Object.values(APPS).map((app) => app.name);\nfor (const app of await mainPageApps()) {}\n"), []);
  assert.deepEqual(audit("const sessions = await all(t, await mainPageApps());\n"), []);
  assert.deepEqual(audit("if ((await mainPageApps()).some((candidate) => candidate.name === app.name)) {}\n"), []);
});

// A count of the applications names no application, so a window check that compares the number of its readings with the number of
// the applications selects no host and passes.
test("a window check that counts the applications selects none and passes", () => {
  assert.deepEqual(audit("const count = Object.keys(APPS).length;\nfor (const app of Object.values(APPS)) test(app.name, () => {});\n"), []);
  assert.deepEqual(audit("assert.equal(readings.size, Object.values(APPS).length);\nfor (const app of await mainPageApps()) {}\n"), []);
});

test("a window check that iterates another set of applications is an error", () => {
  assert.deepEqual(audit("for (const app of [APPS.wailsv3]) test(app.name, () => {});\n"),
    ["probe.test.mjs:2: window check selects APPS.wailsv3; it iterates Object.values(APPS) or mainPageApps()"]);
  assert.deepEqual(audit('for (const app of Object.values(APPS).filter((app) => app.name !== "mygo")) {}\n'),
    ["probe.test.mjs:2: window check selects Object.values(APPS).filter; it iterates Object.values(APPS) or mainPageApps()"]);
  assert.deepEqual(audit("for (const app of (await mainPageApps()).slice(1)) {}\n"),
    ["probe.test.mjs:2: window check selects (await mainPageApps()).slice; it iterates Object.values(APPS) or mainPageApps()"]);
  assert.deepEqual(audit("for (const [name, app] of Object.entries(APPS)) {}\n"),
    ["probe.test.mjs:2: window check selects Object.entries(APPS); it iterates Object.values(APPS) or mainPageApps()"]);
});
