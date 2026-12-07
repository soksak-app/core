// The display and the session bus of an end-to-end run on Linux (docs/operations/examples.md#end-to-end-run). The run starts an Xvfb
// display, a dbus-daemon, a Secret Service and an IBus daemon of its own as its children, so the applications of the run open no
// window on the display of the person, reach no session bus of the person, read or change no secret of the person and select no
// input source of the person, and the run ends each of them and reads their exit statuses. Each of them also ends when the run ends without its handlers, such as by SIGKILL
// (boundToRun).
import { spawn } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { once } from 'node:events';
import { existsSync, mkdirSync, openSync, closeSync, readFileSync, rmSync, watch, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { processes } from '@soksak/window-check/platform/platform.mjs';
import { describeEnd } from '../process.mjs';
import { processFolderRoot } from './linux.mjs';
import { DECLARATION, missingIbusEngines, readDeclaration } from './system-packages.mjs';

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

/** The longest path of a unix socket address on Linux: `sun_path` has 108 bytes including the terminating NUL (unix(7)). */
export const SOCKET_PATH_LIMIT = 107;

/** Returns `path` when it fits a unix socket address, and throws with the path, its length and the limit when it does not. */
export function checkSocketPath(path) {
  const length = Buffer.byteLength(path);
  if (length > SOCKET_PATH_LIMIT) {
    throw new Error(`socket path ${path} is ${length} bytes, over the limit of ${SOCKET_PATH_LIMIT} bytes of a unix socket address`);
  }
  return path;
}

/**
 * The socket folder of the session in the session folder `folder`: `soksak-sockets-` and 16 hexadecimal digits of the SHA-256 of the
 * absolute path of `folder`, in the folder of the temporary folders of the runs (processFolderRoot), so its path has the same length
 * for a session folder under a checkout of any length, and the process that removes the session folder of a run that SIGKILL ended
 * finds the socket folder of that run by the session folder.
 */
export function sessionSocketFolder(folder) {
  return join(processFolderRoot(), `soksak-sockets-${createHash('sha256').update(resolve(folder)).digest('hex').slice(0, 16)}`);
}

/**
 * Removes the socket folder of the session folder `folder` of a run that ended without ending its session, such as a run that SIGKILL
 * ended, and resolves with the removed folders: the socket folder, or none when the session of the run removed it at its end or the
 * run opened no session.
 */
export async function removeEndedDisplaySession(folder) {
  const sockets = sessionSocketFolder(folder);
  if (!existsSync(sockets)) return [];
  rmSync(sockets, { recursive: true });
  return [sockets];
}

/**
 * The folders in the socket folder `sockets` of a session in which its daemons create their sockets: `bus`, the `unix:tmpdir` of
 * dbus-daemon, which names its socket `dbus-` and 10 random characters; `keyring`, the XDG_RUNTIME_DIR of gnome-keyring-daemon,
 * whose control socket is `keyring/control` in it; and `ibus`, the XDG_CACHE_HOME of ibus-daemon, whose default address
 * `unix:tmpdir=$XDG_CACHE_HOME/ibus` makes GLib name the socket `ibus/dbus-` and 8 random characters in it. A daemon reports a socket
 * path over the limit only as a failed start, so each of these paths is checked before any daemon starts (checkSocketPath).
 */
export function socketFolders(sockets) {
  const folders = { bus: sockets, keyring: join(sockets, 'keyring'), ibus: join(sockets, 'ibus') };
  checkSocketPath(join(folders.bus, `dbus-${'x'.repeat(10)}`));
  checkSocketPath(join(folders.keyring, 'keyring', 'control'));
  checkSocketPath(join(folders.ibus, 'ibus', `dbus-${'x'.repeat(8)}`));
  return folders;
}

/**
 * The configuration of the session bus: it listens on a socket of its own in `socketFolder`, activates the services of the
 * standard session service folders, such as the portals, and lets every connection own any name, as a session bus does.
 */
export function busConfiguration(socketFolder) {
  return `<busconfig><type>session</type><listen>unix:tmpdir=${socketFolder}</listen><standard_session_servicedirs/>`
    + '<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>\n';
}

/**
 * The variables of the display session that every command and application of the run gets in addition to `outer`, the variables of
 * the run: the display `display`, the X authority file `authority` and the data folder `data` of the run as XDG_DATA_HOME. pnpm
 * finds its home folder, which holds the pnpm release that the packageManager field of package.json names, in PNPM_HOME and
 * otherwise in $XDG_DATA_HOME/pnpm, so the variables give PNPM_HOME the home folder that `outer` names. In the empty data folder of
 * the run, pnpm finds no release, installs one through `pnpm add` in a folder of that data folder, inside the workspace, and that
 * pnpm again finds no release, so each pnpm command of the run started another one without end.
 */
export function sessionVariables(outer, { display, authority, data }) {
  if (!outer.PNPM_HOME && !outer.XDG_DATA_HOME && !outer.HOME) {
    throw new Error('neither PNPM_HOME, XDG_DATA_HOME nor HOME is set, so the pnpm home folder of the run is unknown');
  }
  const pnpmHome = outer.PNPM_HOME || join(outer.XDG_DATA_HOME || join(outer.HOME, '.local/share'), 'pnpm');
  return { DISPLAY: display, XAUTHORITY: authority, XDG_DATA_HOME: data, PNPM_HOME: pnpmHome };
}

/**
 * The program and the arguments that start `file` with `args` so that the kernel sends it SIGTERM when the run exits, also when
 * SIGKILL ends the run, which no handler of the run can answer. setpriv of util-linux sets the parent death signal of its process
 * (PR_SET_PDEATHSIG, prctl(2)) and executes sh in that process; sh executes `file` only when its parent is still the run, because
 * a parent that exited before setpriv set the signal sends none, and the process then ends instead of outliving the run. The
 * kernel sends the signal when the thread that started the process exits; the run starts the process from its main thread, which
 * exits only with the run. The signal stays set across the executions of setpriv, sh and `file` while none of them gains
 * privileges (checkUnprivileged).
 */
export function boundToRun(file, args, runPid = process.pid) {
  return ['setpriv', ['--pdeathsig', 'TERM', '--', 'sh', '-c', '[ "$PPID" -eq "$0" ] || exit 1; exec "$@"', String(runPid), file, ...args]];
}

/**
 * The identities and the capabilities of a process from the text `status` of its /proc/<pid>/status (proc(5)), which `file` names
 * in an error.
 */
function privileges(status, file) {
  const field = (name) => {
    const found = new RegExp(`^${name}:\\s+(.+)$`, 'm').exec(status);
    if (found === null) throw new Error(`${file} has no ${name} line`);
    return found[1].split(/\s+/);
  };
  const [realUser, effectiveUser] = field('Uid');
  const [realGroup, effectiveGroup] = field('Gid');
  return { setId: realUser !== effectiveUser || realGroup !== effectiveGroup,
    permitted: BigInt(`0x${field('CapPrm')[0]}`), effective: BigInt(`0x${field('CapEff')[0]}`) };
}

/**
 * Whether the process of the status text `started` holds an effective identity other than its real one or a capability that the
 * run of the status text `run` does not hold, which the execution of a set-user-ID or set-group-ID file or of a file with
 * capabilities gives. The kernel clears the parent death signal at such an execution (prctl(2)).
 */
export function privilegesGained(run, started, file) {
  const own = privileges(run, '/proc/self/status');
  const its = privileges(started, file);
  return its.setId || (its.permitted & ~own.permitted) !== 0n || (its.effective & ~own.effective) !== 0n;
}

/** Fails when the process `pid`, which `what` names, gained privileges at its start, so it would outlive a run that SIGKILL ends. */
function checkUnprivileged(pid, what) {
  const file = `/proc/${pid}/status`;
  if (privilegesGained(readFileSync('/proc/self/status', 'utf8'), readFileSync(file, 'utf8'), file)) {
    throw new Error(`${what} runs with privileges that the run does not hold, from a set-user-ID or set-group-ID bit or the file `
      + 'capabilities of its executable, so the kernel cleared its parent death signal and it would outlive a run that SIGKILL ends');
  }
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

/**
 * Starts gnome-keyring-daemon with its secrets component as the Secret Service of the session bus `env`, with its keyrings in
 * `keyring` and its control socket in the folder `runtime` of the socket folder of the session, and resolves with the daemon once it
 * owns org.freedesktop.secrets. --unlock reads the password of the login keyring from the standard input and creates that keyring,
 * which the daemon makes the default collection and keeps unlocked, so a write of the secret store asks for no password. The daemon
 * starts before any client of the bus calls the Secret Service, so the bus activates no second daemon from its service file, whose
 * daemon has no unlocked default collection. `gdbus wait` waits for the name on the bus, which tells the start of the daemon.
 */
async function startSecretService(env, keyring, runtime, log) {
  const data = join(keyring, 'data');
  mkdirSync(data, { recursive: true, mode: 0o700 });
  mkdirSync(runtime, { mode: 0o700 });
  const output = openSync(log, 'a');
  let daemon;
  try {
    daemon = spawn(...boundToRun('gnome-keyring-daemon', ['--foreground', '--components=secrets', '--unlock']),
      { env: { ...process.env, ...env, XDG_DATA_HOME: data, XDG_RUNTIME_DIR: runtime }, detached: true, stdio: ['pipe', output, output] });
  } finally {
    closeSync(output);
  }
  const started = new Promise((resolve, reject) => {
    daemon.once('spawn', resolve);
    daemon.once('error', (error) => reject(new Error(`cannot start gnome-keyring-daemon: ${error.message}`)));
  });
  try {
    await started;
    daemon.stdin.end(randomBytes(16).toString('hex'));
    const wait = spawn('gdbus', ['wait', '--session', '--timeout', String(START_LIMIT_MS / 1000), 'org.freedesktop.secrets'],
      { env: { ...process.env, ...env }, stdio: ['ignore', 'ignore', 'pipe'] });
    let reason = '';
    wait.stderr.setEncoding('utf8');
    wait.stderr.on('data', (chunk) => { reason += chunk; });
    const [code, signal] = await new Promise((resolve, reject) => {
      wait.once('exit', (...end) => resolve(end));
      wait.once('error', (error) => reject(new Error(`cannot start gdbus: ${error.message}`)));
    });
    if (code !== 0) {
      const daemonEnd = daemon.exitCode !== null || daemon.signalCode !== null
        ? `gnome-keyring-daemon ended with ${describeEnd({ code: daemon.exitCode, signal: daemon.signalCode })}` : 'gnome-keyring-daemon runs';
      throw new Error(`gnome-keyring-daemon does not own org.freedesktop.secrets: gdbus wait ended with ${describeEnd({ code, signal })}`
        + `${reason.trim() === '' ? '' : `: ${reason.trim()}`}; ${daemonEnd}`);
    }
    checkUnprivileged(daemon.pid, 'gnome-keyring-daemon');
    return daemon;
  } catch (error) {
    try { await endChild(daemon, 'gnome-keyring-daemon'); } catch (endError) { throw new Error(`${error.message}; ${endError.message}`); }
    throw error;
  }
}

/** The destination and the object of the IBus daemon on its own bus. */
const IBUS = ['--dest', 'org.freedesktop.IBus', '--object-path', '/org/freedesktop/IBus'];

/** Runs `gdbus` with `args` and resolves with its standard output; an end other than status 0 rejects with its standard error. */
async function gdbus(args, env) {
  const child = spawn('gdbus', args, { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let output = '';
  let reason = '';
  child.stdout.setEncoding('utf8');
  child.stderr.setEncoding('utf8');
  child.stdout.on('data', (chunk) => { output += chunk; });
  child.stderr.on('data', (chunk) => { reason += chunk; });
  const [code, signal] = await new Promise((resolve, reject) => {
    child.once('exit', (...end) => resolve(end));
    child.once('error', (error) => reject(new Error(`cannot start gdbus: ${error.message}`)));
  });
  if (code !== 0) {
    throw new Error(`gdbus ${args.join(' ')} ended with ${describeEnd({ code, signal })}${reason.trim() === '' ? '' : `: ${reason.trim()}`}`);
  }
  return output;
}

/**
 * The address in the IBus address file `file` once the file holds IBUS_ADDRESS and IBUS_DAEMON_PID, the last line that the daemon
 * writes, or null while it does not.
 */
function writtenAddress(file) {
  let text;
  try {
    text = readFileSync(file, 'utf8');
  } catch (error) {
    // The temporary file of an atomic write is renamed between the event and the read.
    if (error.code === 'ENOENT') return null;
    throw error;
  }
  const address = /^IBUS_ADDRESS=(.+)$/m.exec(text);
  return address !== null && /^IBUS_DAEMON_PID=/m.test(text) ? address[1] : null;
}

/**
 * The engine names that the GVariant text of an answer of GetEnginesByNames lists: each serialized IBusEngineDesc holds its type
 * name, its attachments and then its engine name.
 */
export function listedEngines(text) {
  return [...text.matchAll(/\('IBusEngineDesc', (?:@a\{sv\} )?\{[^}]*\}, '([^']*)'/g)].map((found) => found[1]);
}

/**
 * Starts ibus-daemon as the input method framework of the session, without a panel and an emoji extension, which draw windows, with
 * its configuration and the address file of the display in `config` and its cache, which holds its socket, in `cache`, and resolves
 * with the daemon and its address once the daemon wrote its address file, which it writes when its bus listens; the file system event
 * of the folder tells the write. The daemon serves the interface org.freedesktop.IBus on that bus, not on the session bus, so the
 * clients of the run find it through IBUS_ADDRESS. At its start the daemon has the session bus activate its portal,
 * org.freedesktop.portal.IBus, which finds the bus of the daemon through the address file under its own XDG_CONFIG_HOME, the one of
 * the session bus, so `config` is the XDG_CONFIG_HOME of the session bus. Each engine that the declaration of the system packages
 * names must be installed (missingIbusEngines).
 */
async function startInputMethod(env, config, cache, log) {
  const addresses = join(config, 'ibus', 'bus');
  mkdirSync(addresses, { recursive: true, mode: 0o700 });
  mkdirSync(cache, { mode: 0o700 });
  const watcher = watch(addresses);
  const output = openSync(log, 'a');
  let daemon;
  try {
    daemon = spawn(...boundToRun('ibus-daemon', ['--panel=disable', '--emoji-extension=disable']),
      { env: { ...process.env, ...env, XDG_CONFIG_HOME: config, XDG_CACHE_HOME: cache }, detached: true, stdio: ['ignore', output, output] });
  } finally {
    closeSync(output);
  }
  let address = null;
  try {
    address = await new Promise((resolve, reject) => {
      const finish = (error, value) => {
        clearTimeout(timer);
        watcher.close();
        daemon.off('exit', exit);
        daemon.off('error', failed);
        if (error === null) resolve(value);
        else reject(error);
      };
      watcher.on('change', (type, name) => {
        if (name === null) return;
        try {
          const found = writtenAddress(join(addresses, name));
          if (found !== null) finish(null, found);
        } catch (error) {
          finish(new Error(`cannot read the IBus address file ${join(addresses, name)}: ${error.message}`));
        }
      });
      watcher.on('error', (error) => finish(new Error(`cannot watch the IBus address folder ${addresses}: ${error.message}`)));
      const exit = (code, signal) => finish(new Error(`ibus-daemon ended with ${describeEnd({ code, signal })} before it wrote its address`));
      const failed = (error) => finish(new Error(`cannot start ibus-daemon: ${error.message}`));
      const timer = setTimeout(() => finish(new Error(`ibus-daemon wrote no address to ${addresses} in ${START_LIMIT_MS / 1000}s`)), START_LIMIT_MS);
      daemon.once('exit', exit);
      daemon.once('error', failed);
    });
    checkUnprivileged(daemon.pid, 'ibus-daemon');
    const declaration = readDeclaration(DECLARATION);
    const names = [...declaration.ibusEngines.keys()].map((name) => `'${name}'`).join(', ');
    const answer = await gdbus(['call', '--address', address, ...IBUS, '--method', 'org.freedesktop.IBus.GetEnginesByNames', `[${names}]`],
      { ...process.env, ...env });
    const missing = missingIbusEngines(declaration, new Set(listedEngines(answer)));
    if (missing.length > 0) throw new Error(missing.join('; '));
    return { daemon, address };
  } catch (error) {
    try { await endInputMethod(daemon, address, env); } catch (endError) { throw new Error(`${error.message}; ${endError.message}`); }
    throw error;
  }
}

/**
 * Ends the IBus daemon `daemon` through its method Exit at `address`, which stops its components, the configuration and the
 * engines, before the daemon exits with status 0; a daemon without an address ends with SIGTERM. The components lead no process
 * group of their own, so the group of the daemon names them, and one that remains after the limit is sent SIGTERM and named.
 */
async function endInputMethod(daemon, address, env) {
  if (daemon.pid === undefined) return;
  if (address === null || daemon.exitCode !== null || daemon.signalCode !== null) {
    await endChild(daemon, 'ibus-daemon');
  } else {
    const exited = once(daemon, 'exit');
    await gdbus(['call', '--address', address, ...IBUS, '--method', 'org.freedesktop.IBus.Exit', 'false'], { ...process.env, ...env });
    const [code, signal] = await exited;
    if (code !== 0) throw new Error(`ibus-daemon ended with ${describeEnd({ code, signal })}`);
  }
  const stayed = await untilGroupEnds(daemon.pid, SERVICE_END_LIMIT_MS);
  if (stayed.length === 0) return;
  for (const { pid } of stayed) {
    try {
      process.kill(pid, 'SIGTERM');
    } catch (error) {
      // ESRCH is the component that ended after the table was read, which is the end the step waits for.
      if (error.code !== 'ESRCH') throw new Error(`cannot send SIGTERM to the IBus component ${pid}: ${error.message}`);
    }
  }
  throw new Error(`the components of ibus-daemon did not exit in ${SERVICE_END_LIMIT_MS / 1000}s after the daemon ended and were sent SIGTERM: `
    + stayed.map(({ pid, name }) => `${pid} ${name}`).join(', '));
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

/**
 * Starts `file` as the leader of a process group of its own that ends with the run (boundToRun), with its standard error in the
 * file `log`.
 */
function startDetached(file, args, env, log) {
  const output = openSync(log, 'a');
  try {
    return spawn(...boundToRun(file, args), { env, detached: true, stdio: ['ignore', 'pipe', output] });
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
 * Starts the display, the session bus, the Secret Service and the IBus daemon of a run in `folder`, which the run creates and keeps
 * with its logs, and in its socket folder (sessionSocketFolder), which the function creates and removes at the end; a socket folder
 * that already exists, such as one of a run that SIGKILL ended, fails the start. A socket path holds at most SOCKET_PATH_LIMIT bytes,
 * and `folder` can lie under a checkout of any length, so the sockets of the bus, the Secret Service and the IBus daemon lie in the
 * socket folder (socketFolders), whose paths are checked before any process starts. The session consists of an Xvfb display that
 * chooses a free display number and admits the clients of an X authority file of the run, a dbus-daemon whose activated services, the
 * portals, read the portal configuration of the run and draw on that display, gnome-keyring-daemon with an unlocked default
 * collection that the run creates in `folder` (startSecretService), and ibus-daemon with its configuration in the XDG_CONFIG_HOME of
 * the bus and its cache in the socket folder (startInputMethod). Resolves with `env`, the variables that the applications and the
 * window checks of the run get, among them IBUS_ADDRESS and XDG_DATA_HOME, a data folder of the run, so the desktop entry and the
 * D-Bus service file that an application writes there stay out of the data folder of the person and the bus reads that service
 * folder, and `end`, which ends the IBus daemon and its components, ends the Secret Service and removes its collection, ends the bus,
 * waits until every service that the bus started has exited, ends the display and removes the socket folder. dbus-daemon leads a
 * process group of its own, and the services that it activates stay in that group after they leave it as their parent, so the group
 * names them. A service that remains after the limit is ended with SIGTERM, and the end fails and names it. Xvfb, dbus-daemon,
 * gnome-keyring-daemon and ibus-daemon start through boundToRun, so they end also when the run ends without calling `end`, and the
 * run calls this function from its main thread.
 */
export async function openDisplaySession(folder) {
  const xdg = join(folder, 'xdg');
  mkdirSync(join(xdg, 'xdg-desktop-portal'), { recursive: true });
  writeFileSync(join(xdg, 'xdg-desktop-portal', 'portals.conf'), PORTALS_CONF);
  const data = join(folder, 'data');
  mkdirSync(data, { mode: 0o700 });
  const authority = join(folder, 'Xauthority');
  writeFileSync(authority, xauthority(randomBytes(16)), { mode: 0o600 });
  const sockets = sessionSocketFolder(folder);
  mkdirSync(sockets, { mode: 0o700 });
  let display;
  let bus;
  let secrets;
  let ibus;
  try {
    const socket = socketFolders(sockets);
    const busFile = join(folder, 'bus.conf');
    writeFileSync(busFile, busConfiguration(socket.bus));
    // An X server resets when its last client disconnects and closes each connection whose setup it has not answered (-noreset of
    // Xserver(1)); the test processes of a run open and close the display while others start, so the display keeps its state for the
    // whole run.
    display = startDetached('Xvfb', ['-displayfd', '1', '-auth', authority, '-nolisten', 'tcp', '-noreset', '-screen', '0', SCREEN], process.env,
      join(folder, 'xvfb.log'));
    const env = sessionVariables(process.env, { display: `:${await firstLine(display, 'Xvfb')}`, authority, data });
    checkUnprivileged(display.pid, 'Xvfb');
    bus = startDetached('dbus-daemon', [`--config-file=${busFile}`, '--nofork', '--print-address=1'], { ...process.env, ...env, XDG_CONFIG_HOME: xdg },
      join(folder, 'bus.log'));
    env.DBUS_SESSION_BUS_ADDRESS = await firstLine(bus, 'dbus-daemon');
    checkUnprivileged(bus.pid, 'dbus-daemon');
    secrets = await startSecretService(env, join(folder, 'keyring'), socket.keyring, join(folder, 'keyring.log'));
    ibus = await startInputMethod(env, xdg, socket.ibus, join(folder, 'ibus.log'));
    env.IBUS_ADDRESS = ibus.address;
    return { env, end: () => endDisplaySession(display, bus, secrets, join(folder, 'keyring'), ibus, join(xdg, 'ibus'), sockets, env) };
  } catch (error) {
    const failures = [error];
    for (const [child, what] of [[secrets, 'gnome-keyring-daemon'], [bus, 'dbus-daemon'], [display, 'Xvfb']]) {
      if (child === undefined) continue;
      try { await endChild(child, what); } catch (endError) { failures.push(endError); }
    }
    try { rmSync(sockets, { recursive: true }); } catch (removeError) { failures.push(removeError); }
    throw new Error(failures.map((failure) => failure.message).join('; '));
  }
}

async function endDisplaySession(display, bus, secrets, keyring, ibus, ibusConfig, sockets, env) {
  const failures = [];
  try {
    await endInputMethod(ibus.daemon, ibus.address, env);
    rmSync(ibusConfig, { recursive: true });
  } catch (error) { failures.push(error.message); }
  try {
    await endChild(secrets, 'gnome-keyring-daemon');
    rmSync(keyring, { recursive: true });
  } catch (error) { failures.push(error.message); }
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
  try { rmSync(sockets, { recursive: true }); } catch (error) { failures.push(`cannot remove the socket folder ${sockets}: ${error.message}`); }
  if (failures.length > 0) throw new Error(failures.join('; '));
}
