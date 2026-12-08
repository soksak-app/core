// A command under the temporary-folder audit: it works in the temporary folder that Node reads from the variables of the system
// (os.tmpdir()), as the checks that the audit runs do.
//   node temp-entries.mjs leave <name>...   creates the folders <name> and leaves them
//   node temp-entries.mjs remove <name>...  creates the folders <name> and removes them
//   node temp-entries.mjs exit <status>     ends with the exit status <status>
import { mkdirSync, rmdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const [action, ...values] = process.argv.slice(2);
if (action === 'leave') {
  for (const name of values) mkdirSync(join(tmpdir(), name));
} else if (action === 'remove') {
  for (const name of values) mkdirSync(join(tmpdir(), name));
  for (const name of values) rmdirSync(join(tmpdir(), name));
} else if (action === 'exit') {
  process.exitCode = Number(values[0]);
} else {
  process.stderr.write(`temp-entries: unknown action ${JSON.stringify(action)}\n`);
  process.exitCode = 2;
}
