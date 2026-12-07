// Tests of scripts/check-main-thread-lock.mjs: a Go test package whose tests call InstallMainThread without an init that calls
// runtime.LockOSThread is a finding (docs/spec/verification.md#main-thread-of-a-go-test).
import assert from "node:assert/strict";
import test from "node:test";
import { mainThreadLockFindings } from "../check-main-thread-lock.mjs";

const main = "package x_test\n\nfunc TestMain(m *testing.M) {\n\ttestplatform.InstallMainThread()\n\tos.Exit(m.Run())\n}\n";
const lock = "package x_test\n\n// An init function runs on the main thread.\nfunc init() { runtime.LockOSThread() }\n";

test("a test package that calls InstallMainThread without the lock is a finding that names its file", { timeout: 1000 }, () => {
  assert.deepEqual(mainThreadLockFindings([{ path: "packages/b/tests/main_test.go", source: main },
    { path: "packages/a/tests/x_test.go", source: "package x_test\n" }]), [
    "packages/b/tests: packages/b/tests/main_test.go calls InstallMainThread, and no init of the test files of the package calls runtime.LockOSThread",
  ]);
});

test("an init that calls runtime.LockOSThread in any test file of the package satisfies the check", { timeout: 1000 }, () => {
  assert.deepEqual(mainThreadLockFindings([{ path: "packages/b/tests/main_test.go", source: main },
    { path: "packages/b/tests/lock_test.go", source: lock }]), []);
  assert.deepEqual(mainThreadLockFindings([{ path: "packages/b/tests/main_test.go", source: lock + main.replace("package x_test\n", "") }]), []);
});

test("a lock in another package, the definition of InstallMainThread and a source that is no test are not counted", { timeout: 1000 }, () => {
  assert.deepEqual(mainThreadLockFindings([{ path: "packages/b/tests/main_test.go", source: main },
    { path: "packages/c/tests/lock_test.go", source: lock }]).length, 1, "the lock of another package does not count");
  assert.deepEqual(mainThreadLockFindings([{ path: "packages/p/main_thread_linux.go", source: "func InstallMainThread() {}\n" },
    { path: "packages/p/platform_test.go", source: "func InstallMainThread() {}\n" },
    { path: "packages/q/main.go", source: main }]), []);
});
