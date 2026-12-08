// Runs the start check of each named application in a run of its own (docs/operations/examples.md#end-to-end-run):
//   node scripts/test-app-starts.mjs <application>...
// Each run is `node scripts/test-app.mjs --script test-app:start --application <application> --without-plugins`, with its own
// configuration root and its own output folder under target/e2e-logs. Every run runs, also after a failed one, and the script fails
// when any run failed, naming each. The start check targets of the Makefile run it, so their recipes need no loop of a shell, and the
// recipe runs as well under the cmd.exe of Windows as under sh (docs/spec/hosts.md#structure-checks).
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const TEST_APP = fileURLToPath(new URL('./test-app.mjs', import.meta.url));

/** Runs the start check of `application` with the Node of this process and returns its exit status; a start that fails throws. */
function runStartCheck(application) {
  const result = spawnSync(process.execPath, [TEST_APP, '--script', 'test-app:start', '--application', application, '--without-plugins'],
    { stdio: 'inherit' });
  if (result.error) throw result.error;
  // default: a run that a signal ended has no status, and it failed.
  return result.status ?? 1;
}

/**
 * Runs the start check of each of `applications` in order with `run`, which returns the exit status of one run, and returns the
 * applications whose run failed. `write` reports each failed run.
 */
export function runStartChecks(applications, { run = runStartCheck, write = (line) => process.stderr.write(`${line}\n`) } = {}) {
  if (applications.length === 0) throw new Error('usage: node scripts/test-app-starts.mjs <application>...');
  const failed = [];
  for (const application of applications) {
    const status = run(application);
    if (status !== 0) {
      write(`FAIL: start check of ${application} (status ${status})`);
      failed.push(application);
    }
  }
  return failed;
}

if (import.meta.main) {
  try {
    const failed = runStartChecks(process.argv.slice(2));
    if (failed.length > 0) {
      console.error(`the start check failed for ${failed.join(', ')}`);
      process.exitCode = 1;
    }
  } catch (error) {
    console.error(`error: ${error.message}`);
    process.exitCode = 1;
  }
}
