// The Windows operations of the end-to-end run (docs/operations/examples.md#end-to-end-run). The process table and the lock wait of
// window-check load the system libraries of Windows when their module loads, so each operation loads that module when it runs, and an
// import of this module, as the selector of a test on another system makes, loads none.
/** The quit paths of the run (scripts/test-app.mjs): the item of the application menu and the quit key. */
const QUIT_PATHS = new Set(['menu', 'key']);

/**
 * Quits the application of the endpoint `client` with the quit request `host.quit`, which runs the quit of the system's quit
 * request, the saves of the windows included (docs/spec/hosts.md#process-lifecycle), and returns the name of the action for the
 * messages of the step. The Windows hosts have no application menu (`platform/windows/unsupported.*`), and the quit key `cmd+q` is
 * the key equivalent of its Quit item (packages/workbench/shortcuts.json), so on Windows neither the menu path nor the key path
 * exists, and a key that input.key gives a window in the background goes to its page through the DevTools protocol
 * (docs/spec/exposure.md), which runs no quit. Each of them therefore quits by the request.
 */
export async function quitApplication(client, by) {
  if (!QUIT_PATHS.has(by)) throw new Error(`unknown quit path ${JSON.stringify(by)}`);
  const reply = await client.request('command.run', { window: 'main', name: 'host.quit', params: {} });
  if (reply !== null) throw new Error(`host.quit returned ${JSON.stringify(reply)}, expected null`);
  return 'the quit request host.quit';
}

/** The code of the error of the lock wait of window-check for a lock that a process still holds when the wait ends. */
const LOCK_HELD = 'ELOCKHELD';

/**
 * Resolves with true once no process holds the lock file `lock`, and with false when `seconds` pass first. The hosts hold the lock
 * with LockFileEx, and the lock wait of window-check takes a shared lock of the same byte, which the system grants when the owner
 * exits (packages/window-check/platform/windows/lock.mjs); any other failure of the wait rejects with its reason.
 */
export async function waitForLockRelease(lock, seconds, { wait } = {}) {
  wait ??= (await import('@soksak/window-check/platform/platform.mjs')).waitForLockRelease;
  try {
    await wait(lock, seconds, { platform: 'win32' });
    return true;
  } catch (error) {
    if (error.code === LOCK_HELD) return false;
    throw error;
  }
}

/**
 * Lists every process of the system as `{pid, ppid, executable, arguments}` records from the process table of window-check
 * (docs/spec/verification.md#process-table), which reads the system through kernel32 and ntdll. `executable` is the path that the
 * process executes, or null for a process that the system does not open for this user, and `arguments` is its command line, empty
 * for a process whose command line the system gives to no user, such as a protected process, so a check reads its executable alone.
 */
export async function listProcesses() {
  const { processes } = await import('@soksak/window-check/platform/platform.mjs');
  return processes({ command: true, executable: true })
    .map(({ pid, ppid, executable, command }) => ({ pid, ppid, executable, arguments: command ?? '' }));
}
