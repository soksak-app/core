// The display and the session bus of an end-to-end run on Linux (docs/operations/examples.md#end-to-end-run). The run starts an Xvfb
// display and a dbus-daemon of its own as its children, so the applications of the run open no window on the display of the person
// and reach no session bus of the person, and the run ends both and reads their exit statuses.
import { spawn } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { once } from 'node:events';
import { mkdirSync, openSync, closeSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { processes } from '@soksak/window-check/platform/platform.mjs';
import { describeEnd } from '../process.mjs';
import { processFolderRoot } from './linux.mjs';

/** The screen of the display: the size and depth that the other Linux checks use (Makefile, `xvfb-run -s`). */
const SCREEN = '1280x800x24';
/** The time that Xvfb has to name its display and dbus-daemon has to name its address. */
const START_LIMIT_MS = 30_000;
/** The time that the services of the bus have to exit after the bus ended, and again after SIGTERM. */
const SERVICE_END_LIMIT_MS = 30_000;

/**
 * The portal configuration of the run: xdg-desktop-portal serves the Settings and Inhibit interfaces that the native library calls
 * at start (docs/spec/hosts.md#linux-state) only through a backend that the configuration selects, and the gtk backend declares
 * `UseIn=gnome`, which no desktop of the run names, so the configuration selects it for every interface.
 */
export const PORTALS_CONF = '[preferred]\ndefault=gtk\n';

/**
 * The configuration of the session bus: it listens on a socket of its own in `socketFolder`, activates the services of the
 * standard session service folders, such as the portals, and lets every connection own any name, as a session bus does.
 */
export function busConfiguration(socketFolder) {
  return `<busconfig><type>session</type><listen>unix:tmpdir=${socketFolder}</listen><standard_session_servicedirs/>`
    + '<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>\n';
}

/**
 * An X authority file (Xau format) with one MIT-MAGIC-COOKIE-1 entry of the family FamilyWild and an empty display number, which
 * libXau matches for every address and display, so Xvfb accepts the clients that read it whatever display number Xvfb chooses.
 */
export function xauthority(cookie) {
  const field = (bytes) => {
    const length = Buffer.alloc(2);
    length.writeUInt16BE(bytes.length);
    return [length, bytes];
  };
  const family = Buffer.alloc(2);
  family.writeUInt16BE(0xffff);
  return Buffer.concat([family, ...field(Buffer.alloc(0)), ...field(Buffer.alloc(0)), ...field(Buffer.from('MIT-MAGIC-COOKIE-1')), ...field(cookie)]);
}

/** The first line that `child` writes to its standard output; its exit, its failed start or the limit first rejects with the name `what`. */
function firstLine(child, what) {
  return new Promise((resolve, reject) => {
    let text = '';
    const finish = (error, line) => {
      clearTimeout(timer);
      child.stdout.off('data', data);
      child.off('exit', exit);
      child.off('error', failed);
      if (error === null) resolve(line);
      else reject(error);
    };
    const data = (chunk) => {
      text += chunk;
      const end = text.indexOf('\n');
      if (end >= 0) finish(null, text.slice(0, end));
    };
    const exit = (code, signal) => finish(new Error(`${what} ended with ${describeEnd({ code, signal })} before it wrote its first line`));
    const failed = (error) => finish(new Error(`cannot start ${what}: ${error.message}`));
    const timer = setTimeout(() => finish(new Error(`${what} wrote no first line in ${START_LIMIT_MS / 1000}s`)), START_LIMIT_MS);
    child.stdout.setEncoding('utf8');
    child.stdout.on('data', data);
    child.once('exit', exit);
    child.once('error', failed);
  });
}

/** Starts `file` as the leader of a process group of its own, with its standard error in the file `log`. */
function startDetached(file, args, env, log) {
  const output = openSync(log, 'a');
  try {
    return spawn(file, args, { env, detached: true, stdio: ['ignore', 'pipe', output] });
  } finally {
    closeSync(output);
  }
}

/**
 * Ends the child `child` with SIGTERM and resolves with its end; an end other than status 0 rejects with the name `what`. A child
 * that did not start has no process to end.
 */
async function endChild(child, what) {
  if (child.pid === undefined) return;
  const ended = child.exitCode !== null || child.signalCode !== null;
  const exited = ended ? null : once(child, 'exit');
  if (!ended) child.kill('SIGTERM');
  const [code, signal] = ended ? [child.exitCode, child.signalCode] : await exited;
  if (code !== 0) throw new Error(`${what} ended with ${describeEnd({ code, signal })}`);
}

/**
 * The processes of the process group `group` once none remains, or those that remain after `limitMs`. The services of the bus are
 * not children of the run, so no wait status tells their exit, and the process table is read until the group is empty.
 */
async function untilGroupEnds(group, limitMs) {
  const bound = Date.now() + limitMs;
  for (;;) {
    const members = processes().filter((row) => row.pgid === group && row.state !== 'zombie');
    if (members.length === 0 || Date.now() >= bound) return members;
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
}

/**
 * Starts the display and the session bus of a run in `folder`, which the run creates and keeps with its logs: an Xvfb display that
 * chooses a free display number and admits the clients of an X authority file of the run, and a dbus-daemon whose activated
 * services, the portals, read the portal configuration of the run and draw on that display. Resolves with `env`, the variables that
 * the applications and the window checks of the run get, and `end`, which ends the bus, waits until every service that the bus
 * started has exited and then ends the display. dbus-daemon leads a process group of its own, and the services that it activates
 * stay in that group after they leave it as their parent, so the group names them. A service that remains after the limit is ended
 * with SIGTERM, and the end fails and names it.
 */
export async function openDisplaySession(folder) {
  const xdg = join(folder, 'xdg');
  mkdirSync(join(xdg, 'xdg-desktop-portal'), { recursive: true });
  writeFileSync(join(xdg, 'xdg-desktop-portal', 'portals.conf'), PORTALS_CONF);
  const authority = join(folder, 'Xauthority');
  writeFileSync(authority, xauthority(randomBytes(16)), { mode: 0o600 });
  const busFile = join(folder, 'bus.conf');
  writeFileSync(busFile, busConfiguration(processFolderRoot()));
  const display = startDetached('Xvfb', ['-displayfd', '1', '-auth', authority, '-nolisten', 'tcp', '-screen', '0', SCREEN], process.env, join(folder, 'xvfb.log'));
  let bus;
  try {
    const env = { DISPLAY: `:${await firstLine(display, 'Xvfb')}`, XAUTHORITY: authority };
    bus = startDetached('dbus-daemon', [`--config-file=${busFile}`, '--nofork', '--print-address=1'], { ...process.env, ...env, XDG_CONFIG_HOME: xdg },
      join(folder, 'bus.log'));
    env.DBUS_SESSION_BUS_ADDRESS = await firstLine(bus, 'dbus-daemon');
    return { env, end: () => endDisplaySession(display, bus) };
  } catch (error) {
    const failures = [error];
    for (const [child, what] of [[bus, 'dbus-daemon'], [display, 'Xvfb']]) {
      if (child === undefined) continue;
      try { await endChild(child, what); } catch (endError) { failures.push(endError); }
    }
    throw new Error(failures.map((failure) => failure.message).join('; '));
  }
}

async function endDisplaySession(display, bus) {
  const failures = [];
  try { await endChild(bus, 'dbus-daemon'); } catch (error) { failures.push(error.message); }
  const stayed = await untilGroupEnds(bus.pid, SERVICE_END_LIMIT_MS);
  if (stayed.length > 0) {
    for (const { pid } of stayed) {
      try {
        process.kill(pid, 'SIGTERM');
      } catch (error) {
        // ESRCH is the service that ended after the table was read, which is the end the step waits for.
        if (error.code !== 'ESRCH') failures.push(`cannot send SIGTERM to the service ${pid} of the session bus: ${error.message}`);
      }
    }
    const remaining = await untilGroupEnds(bus.pid, SERVICE_END_LIMIT_MS);
    failures.push(`the services of the session bus did not exit in ${SERVICE_END_LIMIT_MS / 1000}s after the bus ended and were sent SIGTERM: `
      + `${stayed.map(({ pid, name }) => `${pid} ${name}`).join(', ')}${remaining.length > 0 ? `; ${remaining.map(({ pid }) => pid).join(', ')} remain` : ''}`);
  }
  try { await endChild(display, 'Xvfb'); } catch (error) { failures.push(error.message); }
  if (failures.length > 0) throw new Error(failures.join('; '));
}
