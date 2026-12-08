// The observation of the test processes that a signal ends (docs/operations/examples.md#signal-ends). The test runner announces each
// process group that it kills, with the reason, the limit and the elapsed time, before the kill, and records each process of a test
// that ended by a signal: the signal, whether the runner sent it, the use of memory and CPU of the process, the memory state of the
// system, the processes alive at that time and the kernel lines of the system log in the span of the process. A test that runs a
// program itself names the end of that program by a signal with a line `SOKSAK-SIGNAL-END <json>` in its output, which the runner
// records in the same way. The lines go to the output of the run and, when SOKSAK_SIGNAL_LOG names a file, to that file; a run in which
// no process ends by a signal and the runner kills nothing writes neither.
import { appendFileSync, mkdirSync } from 'node:fs';
import { constants, homedir, userInfo } from 'node:os';
import { dirname } from 'node:path';
import { processes } from '@soksak/window-check/platform/platform.mjs';
import { kernelLog, kernelLogCommand, memoryState } from './platform/platform.js';

/** The start of the line by which a test names a program that a signal ended; the rest of the line is JSON. */
export const SIGNAL_END_PREFIX = 'SOKSAK-SIGNAL-END ';
/** The variable that names the file of the record, which CI keeps as an artifact of a failed job. */
export const SIGNAL_LOG_VARIABLE = 'SOKSAK_SIGNAL_LOG';
/** The kernel lines of one observation; the lines that name the pid come first, then the latest others. */
export const KERNEL_LINES = 40;
/** The largest processes outside the tree of the runner that an observation names. */
const LARGEST = 10;
/** The span before the start of a process that the kernel lines cover, for a kill that the kernel records a little before the end. */
const LOG_MARGIN_MS = 5000;
/** The longest command of a process in an observation. */
const COMMAND_LENGTH = 200;

const NAMES = new Map(Object.entries(constants.signals).map(([name, number]) => [number, name]));

/** The name of a signal given as its name or number, such as `SIGKILL` for 9. */
export function signalName(signal) {
  if (typeof signal === 'number') return NAMES.get(signal) ?? `signal ${signal}`;
  return String(signal);
}

/**
 * A text of the system without the home folder and the name of the person, without control characters and at most `length`
 * characters long, so a record that CI keeps names no person. `account` is the name of the account that runs the process; a name of
 * at most two characters stays, because it stands inside other words of a command.
 */
export function sanitize(text, length = COMMAND_LENGTH, { account = userInfo().username } = {}) {
  let clean = String(text).replaceAll(homedir(), '~');
  if (account.length > 2) clean = clean.replaceAll(account, '<user>');
  // eslint-disable-next-line no-control-regex
  clean = clean.replace(/[\u0000-\u001f\u007f]/g, ' ');
  return clean.length > length ? `${clean.slice(0, length - 1)}…` : clean;
}

/**
 * The `SOKSAK-SIGNAL-END` lines of the output of a test, each as its JSON value or `{error, line}` when it cannot be read. A test
 * writes the marker at the start of a line of its own, so a line that holds the marker inside other text, such as the name of a
 * test that a reporter prints, names no program.
 */
export function signalEnds(output) {
  const found = [];
  for (const line of output.split('\n')) {
    if (!line.startsWith(SIGNAL_END_PREFIX)) continue;
    const text = line.slice(SIGNAL_END_PREFIX.length);
    try {
      found.push(JSON.parse(text));
    } catch (error) {
      found.push({ error: error.message, line: sanitize(text) });
    }
  }
  return found;
}

const mib = (bytes) => `${(bytes / (1 << 20)).toFixed(1)} MiB`;

/** The use of memory and CPU of a process as one text, from wait4 of its parent or from the samples of the runner. */
export function usageText(usage) {
  if (!usage) return 'not known';
  if (usage.source === 'wait4') {
    return `peak resident ${mib(usage.peak_resident_bytes)}, CPU ${usage.user_seconds.toFixed(3)} s user + ${usage.system_seconds.toFixed(3)} s system (wait4 of its parent)`;
  }
  const failed = usage.error ? `; a sample failed: ${usage.error}` : '';
  if (usage.samples === 0) return `not sampled: the process ended before the first sample, every ${(usage.intervalMs / 1000).toFixed(3)} s${failed}`;
  const parts = [];
  if (usage.peakFootprintBytes !== undefined) parts.push(`peak footprint ${mib(usage.peakFootprintBytes)}`);
  if (usage.peakResidentKb !== undefined) parts.push(`peak resident ${mib(usage.peakResidentKb * 1024)}`);
  if (usage.peakGroupResidentKb !== undefined) parts.push(`peak resident of its group ${mib(usage.peakGroupResidentKb * 1024)}`);
  if (usage.cpuSeconds !== undefined) parts.push(`CPU ${usage.cpuSeconds.toFixed(3)} s`);
  return `${parts.length > 0 ? parts.join(', ') : 'no size or time'} (${usage.samples} samples of the runner, the last ${(usage.lastSampleMs / 1000).toFixed(3)} s after the start)${failed}`;
}

/** The kernel lines to keep: those that name the pid first, then the latest others, at most `limit` in their order. */
export function keptLines(lines, pid, limit = KERNEL_LINES) {
  const named = Number.isInteger(pid) ? lines.filter((line) => new RegExp(`\\b${pid}\\b`).test(line)) : [];
  const others = lines.filter((line) => !named.includes(line));
  const kept = new Set([...named.slice(-limit), ...others.slice(-Math.max(0, limit - named.length))]);
  return lines.filter((line) => kept.has(line));
}

/** The text that stands for a redacted value. */
const REDACTED = '<redacted>';

/**
 * A command without the values that may be secrets, so a record that CI keeps holds none: the value of an environment assignment
 * `KEY=value` (a name in capitals), the value of an option that names a token, a key, a header, a password, a secret or an authorization (`--token value`,
 * `--token=value`), the value after `Authorization:` and after `Bearer`, and the credentials of an address (`scheme://user:password@`).
 */
export function redactArguments(command) {
  return String(command)
    .replace(/(^|\s)([A-Z_][A-Z0-9_]*)=("[^"]*"|'[^']*'|\S+)/g, `$1$2=${REDACTED}`)
    // The separator is `=`, spaces, or `", "` between the words of an argument list as a test names it (`sok ["--key", "value"]`).
    .replace(/(--?[A-Za-z0-9-]*(?:token|key|header|password|passwd|secret|auth[A-Za-z]*|credential[A-Za-z]*)[A-Za-z0-9-]*)(=|\s+|",\s*")("[^"]*"|'[^']*'|[^\s"',\]]+)/gi,
      (_, option, separator) => `${option}${separator}${REDACTED}`)
    .replace(/\b(Authorization:?)\s*("[^"]*"|'[^']*'|\S+(?:\s+\S+)?)/gi, `$1 ${REDACTED}`)
    .replace(/\bBearer\s+\S+/gi, `Bearer ${REDACTED}`)
    .replace(/\b([A-Za-z][A-Za-z0-9+.-]*:\/\/)[^\s/@]+@/g, `$1${REDACTED}@`);
}

/**
 * The executable name and the redacted arguments of a process of the tree of the runner: the arguments are those after the path of the
 * executable, whose last part begins with the name of the process (the kernel keeps 16 characters of it), and the path itself, which
 * names folders of the machine, is left out.
 */
export function commandOfTree(row, { account } = {}) {
  const name = row.name ?? '';
  const command = String(row.command ?? '');
  const words = command.split(' ');
  for (let end = 1; end <= words.length; end += 1) {
    const path = words.slice(0, end).join(' ');
    const last = path.slice(path.lastIndexOf('/') + 1);
    if (name !== '' && last.startsWith(name)) {
      const rest = words.slice(end).join(' ');
      return sanitize(redactArguments(rest === '' ? last : `${last} ${rest}`), COMMAND_LENGTH, { account });
    }
  }
  return `${sanitize(name === '' ? 'a process without a name' : name, COMMAND_LENGTH, { account })} (its arguments are not attributed to its executable, so they are left out)`;
}

/** A process of the tree of the runner: its ids, its size, its state, and its executable with its redacted arguments. */
const describeTreeRow = (row, options) => `pid ${row.pid} ppid ${row.ppid} pgid ${row.pgid} ${row.residentKb === undefined ? '?' : mib(row.residentKb * 1024)} ${row.state} ${commandOfTree(row, options)}`;

/** A process outside the tree of the runner: its pid, its size and the name of its executable only; its command is not written. */
const describeOtherRow = (row, options) => `pid ${row.pid} ${row.residentKb === undefined ? '?' : mib(row.residentKb * 1024)} ${sanitize(row.name ?? 'a process without a name', COMMAND_LENGTH, options)}`;

/**
 * The processes alive at the time of a reading: the tree of the runner `root` with the redacted arguments that the harness passed, then
 * the largest others by resident size with their executable names only, so a record holds no command line of another program.
 * `account` is the name of the account that `sanitize` replaces.
 */
export function processLines(rows, root, { account } = {}) {
  const tree = new Set([root]);
  for (let grew = true; grew;) {
    grew = false;
    for (const row of rows) if (!tree.has(row.pid) && tree.has(row.ppid)) { tree.add(row.pid); grew = true; }
  }
  const inTree = rows.filter((row) => tree.has(row.pid));
  const largest = rows.filter((row) => !tree.has(row.pid)).sort((a, b) => (b.residentKb ?? 0) - (a.residentKb ?? 0)).slice(0, LARGEST);
  return [
    `processes: ${rows.length} alive; the tree of the runner (${inTree.length}):`,
    ...inTree.map((row) => `  ${describeTreeRow(row, { account })}`),
    `the ${largest.length} largest others by resident size:`,
    ...largest.map((row) => `  ${describeOtherRow(row, { account })}`),
  ];
}

const DEFAULT_PROBES = {
  memory: () => memoryState(),
  processes: () => processes({ command: true, residentKb: true }),
  kernel: (options) => kernelLog(options),
  kernelCommand: (sinceMs) => kernelLogCommand(sinceMs),
};

/**
 * The record of the signal ends and the kills of a run. `write(line)` receives each line for the output of the run, and `file`, when
 * given, receives the same lines; `probes` replaces the readings of the system in a test.
 */
export function signalRecorder({ write, file = process.env[SIGNAL_LOG_VARIABLE], probes = {}, root = process.pid }) {
  const read = { ...DEFAULT_PROBES, ...probes };
  const kills = [];
  const emit = (lines) => {
    for (const line of lines) write(line);
    if (file) {
      mkdirSync(dirname(file), { recursive: true });
      appendFileSync(file, `${lines.map((line) => `${new Date().toISOString()} ${line}`).join('\n')}\n`);
    }
  };
  return {
    kills,
    /**
     * Announces a kill of the runner before it is sent: the test, the group, the reason, the limit and the elapsed time, and the
     * processes that it ends.
     */
    announceKill({ name, pgid, reason, limitMs, elapsedMs, targets = [] }) {
      kills.push({ name, pgid, reason, at: Date.now() });
      const limit = limitMs === undefined ? 'no limit' : `limit ${(limitMs / 1000).toFixed(3)}s`;
      const ends = targets.length > 0 ? `; it ends ${targets.map((target) => sanitize(redactArguments(target))).join('; ')}` : '';
      emit([`KILL ${name} group ${pgid} with SIGKILL: ${reason}; ${limit}, elapsed ${(elapsedMs / 1000).toFixed(3)}s${ends}`]);
    },
    /**
     * Records a process that a signal ended: `{name, pid, pgid, signal, command, startedMs, endedMs, usage}`, with the times in ms since
     * the epoch. Resolves with the lines it wrote.
     */
    async observe({ name, pid, pgid, signal, command, startedMs, endedMs, usage }) {
      const kill = kills.find((entry) => entry.pgid === pgid || entry.pgid === pid);
      const elapsed = Number.isFinite(startedMs) && Number.isFinite(endedMs) ? `${((endedMs - startedMs) / 1000).toFixed(3)}s after its start` : 'at an unknown time';
      const lines = [`SIGNAL ${name}: ${pid === null || pid === undefined ? 'a process of unknown pid' : `pid ${pid}`} ended by ${signalName(signal)} ${elapsed}${command ? ` (${sanitize(redactArguments(command))})` : ''}`];
      const detail = [];
      detail.push(kill
        ? `sender: the runner, which killed the group ${kill.pgid} of ${kill.name}: ${kill.reason}`
        : `sender: not the runner, which recorded no kill of ${pid === null || pid === undefined ? '' : `pid ${pid} or `}the group ${pgid}; the system or another process sent it`);
      detail.push(`usage: ${usageText(usage)}`);
      try { detail.push(`memory: ${await read.memory()}`); } catch (error) { detail.push(`memory: not read: ${error.message}`); }
      try { detail.push(...processLines(await read.processes(), root)); } catch (error) { detail.push(`processes: not read: ${error.message}`); }
      if (kill) detail.push('system log: not read, because the runner sent the signal');
      else {
        const sinceMs = (Number.isFinite(startedMs) ? startedMs : Date.now()) - LOG_MARGIN_MS;
        try {
          const all = await read.kernel({ sinceMs, pid: Number.isInteger(pid) ? pid : undefined });
          const kept = keptLines(all, pid);
          detail.push(`system log: ${kept.length} of ${all.length} kernel lines since ${new Date(sinceMs).toISOString()} that name the pid, a memory, code signing or other kill, or sok:`);
          detail.push(...kept.map((line) => `  ${sanitize(line, 400)}`));
          detail.push(`the whole kernel log of the span: ${await read.kernelCommand(sinceMs)}`);
        } catch (error) {
          detail.push(`system log: not read: ${error.message}`);
        }
      }
      const written = [...lines, ...detail.map((line) => `  ${line}`)];
      emit(written);
      return written;
    },
  };
}
