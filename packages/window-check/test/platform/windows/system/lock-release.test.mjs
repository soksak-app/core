// The wait for the lock of a configuration folder on Windows (platform/windows/lock.mjs) on the live system: the test holds the lock as
// the hosts hold process.lock, an exclusive LockFileEx of the byte at 2^63 - 2, on its own handle, and releases it while the wait runs.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import koffi from "koffi";
import { waitForLockRelease } from "../../../../platform/platform.mjs";

const kernel32 = koffi.load("kernel32.dll");
const CreateFileW = kernel32.func("intptr_t __stdcall CreateFileW(str16 name, uint32_t access, uint32_t share, void *security, uint32_t disposition, uint32_t flags, intptr_t template)");
const LockFileEx = kernel32.func("int __stdcall LockFileEx(intptr_t file, uint32_t flags, uint32_t reserved, uint32_t low, uint32_t high, _Inout_ uint8_t *overlapped)");
const CloseHandle = kernel32.func("int __stdcall CloseHandle(intptr_t handle)");

/** A lock file in a new folder whose byte 2^63 - 2 a handle of this process holds exclusively, as a host holds it; `release` closes it. */
function heldLock(t) {
  const folder = mkdtempSync(join(tmpdir(), "window-check-lock-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const lock = join(folder, "process.lock");
  writeFileSync(lock, "");
  // GENERIC_WRITE, every share mode, OPEN_EXISTING; LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY.
  const file = CreateFileW(lock, 0x40000000, 0x7, null, 3, 0, 0);
  assert.notEqual(file, -1, "CreateFileW opened the lock file");
  const overlapped = new Uint8Array(32);
  const view = new DataView(overlapped.buffer);
  view.setUint32(16, 0xfffffffe, true);
  view.setUint32(20, 0x7fffffff, true);
  assert.equal(LockFileEx(file, 0x3, 0, 1, 0, overlapped), 1, "LockFileEx took the lock");
  let open = true;
  const release = () => { if (open) { open = false; CloseHandle(file); } };
  t.after(release);
  return { lock, release };
}

test("the wait resolves once the holder of the lock releases it", { timeout: 20000 }, async (t) => {
  const { lock, release } = heldLock(t);
  let resolved = false;
  const waited = waitForLockRelease(lock, 10, { platform: "win32" }).then(() => { resolved = true; });
  // No event tells that the wait still waits, so the test gives the wait time to resolve wrongly before it releases the lock.
  await new Promise((resolve) => setTimeout(resolve, 200));
  assert.equal(resolved, false, "the wait resolved while the lock was held");
  release();
  await waited;
});

test("a lock that is still held after the seconds of the wait rejects and names the lock", { timeout: 20000 }, async (t) => {
  const { lock } = heldLock(t);
  await assert.rejects(waitForLockRelease(lock, 0.3, { platform: "win32" }), { message: `${lock}: a process still holds the lock after 0.3 s`, code: "ELOCKHELD" });
});

test("a lock file that no longer exists is held by no process", { timeout: 20000 }, async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "window-check-lock-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  await waitForLockRelease(join(folder, "process.lock"), 1, { platform: "win32" });
});
