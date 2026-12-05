// The macOS readings of the observation of a test process that a signal ended (scripts/signal-observation.mjs,
// docs/operations/examples.md#signal-ends): the memory state of the system and the kernel lines of the unified log in the span of the
// process.
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';

const run = promisify(execFile);
/** The bound of one reading; a reading that does not end in it is reported as not read. */
const READ_LIMIT_MS = 30_000;

/** kern.memorystatus_vm_pressure_level: the pressure levels of the kernel. */
const PRESSURE = new Map([['1', 'normal'], ['2', 'warning'], ['4', 'critical']]);
/** The vm_stat counters that the memory state names, by their label in its output. */
const PAGES = [
  ['Pages free', 'free'], ['Pages active', 'active'], ['Pages inactive', 'inactive'], ['Pages wired down', 'wired'],
  ['Pages occupied by compressor', 'compressor'], ['Pageouts', 'pageouts'], ['Swapouts', 'swapouts'],
];

/**
 * The memory state of the system as one line: the free memory percentage of the kernel (`kern.memorystatus_level`, which
 * `memory_pressure` prints), the pressure level, the swap use and the page counts of vm_stat.
 */
export async function memoryState() {
  const { stdout: levels } = await run('/usr/sbin/sysctl', ['-n', 'kern.memorystatus_level', 'kern.memorystatus_vm_pressure_level', 'vm.swapusage'],
    { encoding: 'utf8', timeout: READ_LIMIT_MS });
  const [free, pressure, swap] = levels.split('\n');
  const { stdout: stats } = await run('/usr/bin/vm_stat', [], { encoding: 'utf8', timeout: READ_LIMIT_MS });
  const page = /page size of (\d+) bytes/.exec(stats)?.[1] ?? '?';
  const counts = PAGES.map(([label, name]) => `${name} ${new RegExp(`^${label}:\\s+(\\d+)`, 'm').exec(stats)?.[1] ?? '?'}`);
  return `free ${free}% (kern.memorystatus_level), pressure ${PRESSURE.get(pressure) ?? `level ${pressure}`}, swap ${swap.trim()}; `
    + `pages of ${page} bytes: ${counts.join(', ')}`;
}

/** The command that shows the whole kernel log of the unified log from `sinceMs` (ms since the epoch) on. */
export function kernelLogCommand(sinceMs) {
  return `log show --start '${logTime(sinceMs)}' --predicate 'process == "kernel"'`;
}

/** The local time of `ms` as `log show` reads it: `YYYY-MM-DD HH:MM:SS`. */
export function logTime(ms) {
  const at = new Date(ms);
  const two = (value) => String(value).padStart(2, '0');
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())} ${two(at.getHours())}:${two(at.getMinutes())}:${two(at.getSeconds())}`;
}

/**
 * The predicate of the kernel lines that can name the end of the process `pid`: a line that names the pid, and the lines of the memory
 * kills (memorystatus, jetsam), of the code signing kills, of a kill and of the process `sok`, which the kernel writes as `[sok]` or
 * `sok[<pid>]`. A line that only holds a path ending in `/sok` is not selected: the kernel writes `has no CMS blob?` and
 * `Unrecoverable CT signature issue, bailing out.` with the path at the first start of each new ad-hoc signed executable, also of one
 * that runs to its end, and those lines name no kill.
 */
export function kernelPredicate(pid) {
  const words = [
    ...['"memorystatus"', '"jetsam"', '"CODE SIGNING"', '"kill"'].map((word) => `eventMessage CONTAINS[c] ${word}`),
    ...['"[sok]"', '"sok["'].map((word) => `eventMessage CONTAINS ${word}`),
  ];
  if (Number.isInteger(pid)) words.unshift(`eventMessage CONTAINS "${pid}"`);
  return `process == "kernel" AND (${words.join(' OR ')})`;
}

/** The kernel lines of the unified log from `sinceMs` to now that `kernelPredicate(pid)` selects, in the compact style. */
export async function kernelLog({ sinceMs, pid }) {
  const { stdout } = await run('/usr/bin/log', ['show', '--style', 'compact', '--start', logTime(sinceMs), '--predicate', kernelPredicate(pid)],
    { encoding: 'utf8', timeout: READ_LIMIT_MS, maxBuffer: 64 << 20 });
  // The first line is the header of the compact style.
  return stdout.split('\n').filter((line) => line !== '' && !line.startsWith('Timestamp ') && !line.startsWith('Filtering the log data'));
}
