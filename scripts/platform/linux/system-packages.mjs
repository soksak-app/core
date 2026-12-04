// The system packages that the Linux test targets need at run time (system-packages.json): the commands that the display session
// and the tests start, the session bus services that the bus of the display session activates and the IBus engines that the IBus
// daemon of the display session lists. The display run judges the commands and the services before it starts its display
// (display-run.mjs), and the display session judges the engines once its IBus daemon runs (session.mjs), so a host without one fails
// with the name of each missing command, service or engine and its Debian package instead of with the start error of the first one.
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { delimiter, join } from 'node:path';

/** The tracked declaration of the system packages. */
export const DECLARATION = join(import.meta.dirname, 'system-packages.json');

const KEYS = ['description', 'commands', 'sessionServices', 'ibusEngines'];

/**
 * Reads the declaration `file` as {file, commands, sessionServices, ibusEngines}, each of the three a Map from the name of a command,
 * of a session bus service or of an IBus engine to its Debian package. A declaration of another form is refused with an error that names the file and what it found.
 */
export function readDeclaration(file) {
  let value;
  try {
    value = JSON.parse(readFileSync(file, 'utf8'));
  } catch (error) {
    throw new Error(`${file}: cannot read the declaration: ${error.code ?? error.message}`);
  }
  const refuse = (text) => { throw new Error(`${file}: ${text}`); };
  if (value === null || typeof value !== 'object' || Array.isArray(value)) refuse(`the declaration is no object: ${JSON.stringify(value)}`);
  for (const key of Object.keys(value)) if (!KEYS.includes(key)) refuse(`the declaration has the unknown key ${key}`);
  if (typeof value.description !== 'string' || value.description === '') refuse('the declaration has no description');
  const packages = (key) => {
    if (!(key in value)) refuse(`the declaration has no ${key}`);
    const names = value[key];
    if (names === null || typeof names !== 'object' || Array.isArray(names)) refuse(`${key} is no object: ${JSON.stringify(names)}`);
    for (const [name, found] of Object.entries(names)) {
      if (typeof found !== 'string' || found === '') refuse(`${key} names no Debian package for ${name}: ${JSON.stringify(found)}`);
    }
    return new Map(Object.entries(names));
  };
  return { file, commands: packages('commands'), sessionServices: packages('sessionServices'), ibusEngines: packages('ibusEngines') };
}

/**
 * Whether a folder of `path`, a PATH value, holds `command` as a regular file with an execute permission, as the search of execvp
 * finds it. An empty entry of PATH is the current folder.
 */
function onPath(command, path) {
  for (const entry of path.split(delimiter)) {
    let found;
    try {
      found = statSync(join(entry === '' ? '.' : entry, command));
    } catch (error) {
      if (error.code === 'ENOENT' || error.code === 'ENOTDIR' || error.code === 'EACCES') continue;
      throw new Error(`cannot read ${join(entry, command)}: ${error.message}`);
    }
    if (found.isFile() && (found.mode & 0o111) !== 0) return true;
  }
  return false;
}

/**
 * The folders of the service files that `<standard_session_servicedirs/>` of the bus configuration of the display session
 * (session.mjs) names for the environment `env`: $XDG_RUNTIME_DIR/dbus-1/services when it is set, $XDG_DATA_HOME/dbus-1/services
 * (~/.local/share by default), dbus-1/services of each folder of $XDG_DATA_DIRS (/usr/local/share:/usr/share by default), and
 * /usr/share/dbus-1/services, the data folder of the dbus-daemon of Debian, each once.
 */
export function serviceFolders(env) {
  const runtime = env.XDG_RUNTIME_DIR ? [env.XDG_RUNTIME_DIR] : [];
  let home = env.XDG_DATA_HOME;
  if (!home) {
    if (!env.HOME) throw new Error('neither XDG_DATA_HOME nor HOME is set, so the service folder of the user is unknown');
    home = join(env.HOME, '.local', 'share');
  }
  const data = (env.XDG_DATA_DIRS || '/usr/local/share:/usr/share').split(':').filter((entry) => entry !== '');
  return [...new Set([...runtime, home, ...data, '/usr/share'].map((entry) => join(entry, 'dbus-1', 'services')))];
}

/** The names that the service files of `folders` declare with `Name=` in their `[D-BUS Service]` group. */
function declaredServices(folders) {
  const names = new Set();
  for (const folder of folders) {
    let entries;
    try {
      entries = readdirSync(folder);
    } catch (error) {
      if (error.code === 'ENOENT' || error.code === 'ENOTDIR') continue;
      throw new Error(`cannot read the service folder ${folder}: ${error.message}`);
    }
    for (const entry of entries.filter((name) => name.endsWith('.service'))) {
      let group = '';
      for (const line of readFileSync(join(folder, entry), 'utf8').split('\n')) {
        const trimmed = line.trim();
        if (trimmed.startsWith('[')) group = trimmed;
        else if (group === '[D-BUS Service]' && trimmed.startsWith('Name=')) names.add(trimmed.slice('Name='.length).trim());
      }
    }
  }
  return names;
}

/**
 * The lines that name each command of `declaration` that no folder of PATH of `env` holds and each session bus service that no
 * service file of the folders of `env` declares, with its Debian package, in the order of the declaration; empty when none is
 * missing.
 */
export function missingSystemPackages(declaration, env) {
  if (!env.PATH) throw new Error('PATH is not set, so no command can be found');
  const missing = [];
  for (const [command, found] of declaration.commands) {
    if (!onPath(command, env.PATH)) missing.push(`the command ${command} is on no folder of PATH: install the Debian package ${found}`);
  }
  const folders = serviceFolders(env);
  const services = declaredServices(folders);
  for (const [service, found] of declaration.sessionServices) {
    if (!services.has(service)) {
      missing.push(`the session bus service ${service} has no service file in ${folders.join(', ')}: install the Debian package ${found}`);
    }
  }
  return missing;
}

/**
 * The lines that name each IBus engine of `declaration` that is not in `listed`, the engine names that the IBus daemon lists, with
 * its Debian package, in the order of the declaration; empty when none is missing. An engine is a component of IBus that the daemon
 * reads from its component folder, and a component may list its engines only when the daemon runs its program, so the daemon judges
 * which engines exist.
 */
export function missingIbusEngines(declaration, listed) {
  return [...declaration.ibusEngines].filter(([engine]) => !listed.has(engine))
    .map(([engine, found]) => `the IBus engine ${engine} is not installed: install the Debian package ${found}`);
}
