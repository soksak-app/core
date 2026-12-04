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
import { kernelLog, memoryState } from './platform/platform.js';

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
 * characters long, so a record that CI keeps names no person.
 */
export function sanitize(text, length = COMMAND_LENGTH) {
  let clean = String(text).replaceAll(homedir(), '~');
  const user = userInfo().username;
  if (user.length > 2) clean = clean.replaceAll(user, '<user>');
  // eslint-disable-next-line no-control-regex
  clean = clean.replace(/[\u0000-\u001f\u007f]/g, ' ');
  return clean.length > length ? `${clean.slice(0, length - 1)}…` : clean;
}

/** The `SOKSAK-SIGNAL-END` lines of the output of a test, each as its JSON value or `{error, line}` when it cannot be read. */
export function signalEnds(output) {
  const found = [];
  for (const line of output.split('\n')) {
    const start = line.indexOf(SIGNAL_END_PREFIX);
    if (start < 0) continue;
    const text = line.slice(start + SIGNAL_END_PREFIX.length);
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

const describeRow = (row) => `pid ${row.pid} ppid ${row.ppid} pgid ${row.pgid} ${row.residentKb === undefined ? '?' : mib(row.residentKb * 1024)} ${row.state} ${sanitize(row.command ?? row.name ?? '')}`;

/** The processes alive at the time of a reading: the tree of the runner `root`, then the largest others by resident size. */
export function processLines(rows, root) {
  const tree = new Set([root]);
  for (let grew = true; grew;) {
    grew = false;
    for (const row of rows) if (!tree.has(row.pid) && tree.has(row.ppid)) { tree.add(row.pid); grew = true; }
  }
  const inTree = rows.filter((row) => tree.has(row.pid));
  const largest = rows.filter((row) => !tree.has(row.pid)).sort((a, b) => (b.residentKb ?? 0) - (a.residentKb ?? 0)).slice(0, LARGEST);
  return [
    `processes: ${rows.length} alive; the tree of the runner (${inTree.length}):`,
    ...inTree.map((row) => `  ${describeRow(row)}`),
    `the ${largest.length} largest others by resident size:`,
    ...largest.map((row) => `  ${describeRow(row)}`),
  ];
}

const DEFAULT_PROBES = {
  memory: () => memoryState(),
  processes: () => processes({ command: true, residentKb: true }),
  kernel: (options) => kernelLog(options),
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
      const ends = targets.length > 0 ? `; it ends ${targets.map((target) => sanitize(target)).join('; ')}` : '';
      emit([`KILL ${name} group ${pgid} with SIGKILL: ${reason}; ${limit}, elapsed ${(elapsedMs / 1000).toFixed(3)}s${ends}`]);
    },
    /**
     * Records a process that a signal ended: `{name, pid, pgid, signal, command, startedMs, endedMs, usage}`, with the times in ms since
     * the epoch. Resolves with the lines it wrote.
     */
    async observe({ name, pid, pgid, signal, command, startedMs, endedMs, usage }) {
      const kill = kills.find((entry) => entry.pgid === pgid || entry.pgid === pid);
      const elapsed = Number.isFinite(startedMs) && Number.isFinite(endedMs) ? `${((endedMs - startedMs) / 1000).toFixed(3)}s after its start` : 'at an unknown time';
      const lines = [`SIGNAL ${name}: ${pid === null || pid === undefined ? 'a process of unknown pid' : `pid ${pid}`} ended by ${signalName(signal)} ${elapsed}${command ? ` (${sanitize(command)})` : ''}`];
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
          if (process.platform === 'darwin') {
            const local = new Date(sinceMs - new Date(sinceMs).getTimezoneOffset() * 60_000).toISOString().slice(0, 19).replace('T', ' ');
            detail.push(`the whole kernel log of the span: log show --start '${local}' --predicate 'process == "kernel"'`);
          }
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
