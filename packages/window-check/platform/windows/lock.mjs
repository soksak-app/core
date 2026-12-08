// Waits for the lock of the configuration folder on Windows. The hosts hold `process.lock` with LockFileEx, an exclusive lock of the one
// byte at the offset 2^63 - 2 (the platform operation TryLockFile of the Go host and try_lock_file of the Rust host), and Windows
// has no program that waits for such a lock, so koffi calls kernel32: LockFileEx asks for a shared lock of that byte on a handle opened
// for overlapped input and output, and WaitForSingleObject waits for its event on a thread of koffi, so the event loop of the check
// runs while it waits. The selector loads this module only when the wait runs on Windows.
import koffi from "koffi";

const kernel32 = koffi.load("kernel32.dll");
const GetLastError = kernel32.func("uint32_t __stdcall GetLastError()");
const CloseHandle = kernel32.func("int __stdcall CloseHandle(intptr_t handle)");
const CreateFileW = kernel32.func("intptr_t __stdcall CreateFileW(str16 name, uint32_t access, uint32_t share, void *security, uint32_t disposition, uint32_t flags, intptr_t template)");
const CreateEventW = kernel32.func("intptr_t __stdcall CreateEventW(void *security, int manual, int initial, void *name)");
const LockFileEx = kernel32.func("int __stdcall LockFileEx(intptr_t file, uint32_t flags, uint32_t reserved, uint32_t low, uint32_t high, void *overlapped)");
const UnlockFileEx = kernel32.func("int __stdcall UnlockFileEx(intptr_t file, uint32_t reserved, uint32_t low, uint32_t high, void *overlapped)");
const WaitForSingleObject = kernel32.func("uint32_t __stdcall WaitForSingleObject(intptr_t handle, uint32_t milliseconds)");
const GetOverlappedResult = kernel32.func("int __stdcall GetOverlappedResult(intptr_t file, void *overlapped, _Out_ uint32_t *transferred, int wait)");
const CancelIoEx = kernel32.func("int __stdcall CancelIoEx(intptr_t file, void *overlapped)");

// minwinbase.h: OVERLAPPED, which stays at its address of koffi memory until the lock request ends.
const OVERLAPPED = koffi.struct("OVERLAPPED", { Internal: "uintptr_t", InternalHigh: "uintptr_t", Offset: "uint32_t", OffsetHigh: "uint32_t", hEvent: "intptr_t" });
// The byte that the hosts lock: 2^63 - 2, whose low half is 0xfffffffe and whose high half is 0x7fffffff.
const LOCK_OFFSET = { Offset: 0xfffffffe, OffsetHigh: 0x7fffffff };
// winnt.h, fileapi.h, winbase.h and winerror.h.
const GENERIC_READ = 0x80000000;
const FILE_SHARE_ALL = 0x7;
const OPEN_EXISTING = 3;
const FILE_FLAG_OVERLAPPED = 0x40000000;
const INVALID_HANDLE = -1;
const ERROR_FILE_NOT_FOUND = 2;
const ERROR_IO_PENDING = 997;
const WAIT_OBJECT_0 = 0;
const WAIT_TIMEOUT = 0x102;
/** The code of the error of a lock that a process still holds when the wait ends, which a caller tells from a failure of the wait. */
export const LOCK_HELD = "ELOCKHELD";

/** WaitForSingleObject of `handle` for `milliseconds` on a thread of koffi. */
const waitFor = (handle, milliseconds) => new Promise((resolve, reject) => {
  WaitForSingleObject.async(handle, milliseconds, (error, result) => (error ? reject(error) : resolve(result)));
});

/**
 * Resolves once no process holds the lock `lock`, after it took and released a shared lock of the byte that the hosts lock; a lock
 * still held after `seconds` rejects. A lock file that no longer exists is held by no process, so the wait resolves.
 */
export async function waitForLockRelease(lock, seconds) {
  const file = CreateFileW(lock, GENERIC_READ, FILE_SHARE_ALL, null, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, 0);
  if (file === INVALID_HANDLE) {
    const error = GetLastError();
    if (error === ERROR_FILE_NOT_FOUND) return;
    throw new Error(`${lock}: CreateFileW failed (error ${error})`);
  }
  const event = CreateEventW(null, 1, 0, null);
  const overlapped = koffi.alloc(OVERLAPPED, 1);
  try {
    if (event === 0) throw new Error(`${lock}: CreateEventW failed (error ${GetLastError()})`);
    koffi.encode(overlapped, OVERLAPPED, { Internal: 0, InternalHigh: 0, ...LOCK_OFFSET, hEvent: event });
    if (LockFileEx(file, 0, 0, 1, 0, overlapped) === 0) {
      const error = GetLastError();
      if (error !== ERROR_IO_PENDING) throw new Error(`${lock}: LockFileEx failed (error ${error})`);
      const waited = await waitFor(event, Math.round(seconds * 1000));
      if (waited === WAIT_TIMEOUT) {
        // The canceled request ends before the handle closes; a request that took the lock before the cancel took effect is a lock
        // that no process held any more.
        if (CancelIoEx(file, overlapped) === 0) throw new Error(`${lock}: CancelIoEx failed (error ${GetLastError()})`);
        if (GetOverlappedResult(file, overlapped, [0], 1) === 0) {
          throw Object.assign(new Error(`${lock}: a process still holds the lock after ${seconds} s`), { code: LOCK_HELD });
        }
      } else if (waited !== WAIT_OBJECT_0) {
        throw new Error(`${lock}: WaitForSingleObject returned ${waited} (error ${GetLastError()})`);
      } else if (GetOverlappedResult(file, overlapped, [0], 0) === 0) {
        throw new Error(`${lock}: LockFileEx failed (error ${GetLastError()})`);
      }
    }
    if (UnlockFileEx(file, 0, 1, 0, overlapped) === 0) throw new Error(`${lock}: UnlockFileEx failed (error ${GetLastError()})`);
  } finally {
    koffi.free(overlapped);
    if (event !== 0) CloseHandle(event);
    CloseHandle(file);
  }
}
