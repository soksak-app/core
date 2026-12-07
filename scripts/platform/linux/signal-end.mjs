// The Linux readings of the observation of a test process that a signal ended (scripts/signal-observation.mjs,
// docs/operations/examples.md#signal-ends): the memory state of the system and the kernel lines of the journal in the span of the
// process.
import { execFile } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { promisify } from 'node:util';

const run = promisify(execFile);
/** The bound of one reading; a reading that does not end in it is reported as not read. */
const READ_LIMIT_MS = 30_000;

/** The memory state of the system as one line: the fields of /proc/meminfo and the memory pressure of /proc/pressure/memory. */
export async function memoryState() {
  const info = readFileSync('/proc/meminfo', 'utf8');
  const field = (name) => new RegExp(`^${name}:\\s+(\\d+) kB`, 'm').exec(info)?.[1] ?? '?';
  const fields = ['MemTotal', 'MemAvailable', 'SwapTotal', 'SwapFree'].map((name) => `${name} ${field(name)} kB`).join(', ');
  const pressure = existsSync('/proc/pressure/memory') ? readFileSync('/proc/pressure/memory', 'utf8').trim().split('\n').join('; ') : 'no /proc/pressure/memory';
  return `${fields}; pressure ${pressure}`;
}

/** The command that shows the whole kernel log of the journal from `sinceMs` (ms since the epoch) on. */
export function kernelLogCommand(sinceMs) {
  return `journalctl -k --no-pager -o short-iso --since @${Math.floor(sinceMs / 1000)}`;
}

/** The kernel lines of the journal from `sinceMs` to now that name the pid `pid`, a memory kill or a kill. */
export async function kernelLog({ sinceMs, pid }) {
  const { stdout } = await run('journalctl', ['-k', '--no-pager', '-o', 'short-iso', '--since', `@${Math.floor(sinceMs / 1000)}`],
    { encoding: 'utf8', timeout: READ_LIMIT_MS, maxBuffer: 64 << 20 });
  const words = [/oom/i, /killed/i, /\bsok\b/];
  return stdout.split('\n').filter((line) => (Number.isInteger(pid) && line.includes(String(pid))) || words.some((word) => word.test(line)));
}
