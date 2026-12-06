// The check of the system packages of the Linux test targets: it finds each declared command through the PATH that it gets and
// each declared session bus service through the service files of the folders of the session bus, and names each missing one with
// its Debian package. It reads the settings of the kernel that refuse the user namespaces of the read-only volume tests from the
// procfs folder that it gets, and names each refusing one. The folders of PATH, of the services and of procfs are folders of the
// test with real files.
import assert from 'node:assert/strict';
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { DECLARATION, missingIbusEngines, missingSystemPackages, readDeclaration, refusedUserNamespaces, serviceFolders } from '../../../platform/linux/system-packages.mjs';

/** A folder of the test that the test removes at its end. */
function folder(t) {
  const path = mkdtempSync(join(tmpdir(), 'soksak-system-packages-'));
  t.after(() => rmSync(path, { recursive: true }));
  return path;
}

/** Writes the file `name` in `directory` with `mode`. */
function file(directory, name, text, mode) {
  mkdirSync(directory, { recursive: true });
  writeFileSync(join(directory, name), text);
  chmodSync(join(directory, name), mode);
}

const declaration = {
  file: 'system-packages.json',
  commands: new Map([['Xvfb', 'xvfb'], ['gdbus', 'libglib2.0-bin'], ['xfsettingsd', 'xfce4-settings']]),
  // Services that no package of the system declares, because the data folder of dbus-daemon, /usr/share, is a service folder of
  // every environment.
  sessionServices: new Map([['org.soksak.test.Portal', 'soksak-test-portal'], ['org.soksak.test.Backend', 'soksak-test-backend']]),
  ibusEngines: new Map([['xkb:us::eng', 'ibus'], ['hangul', 'ibus-hangul'], ['mozc-jp', 'ibus-mozc']]),
};

test('the tracked declaration names a Debian package for each command, session bus service and IBus engine', () => {
  const read = readDeclaration(DECLARATION);
  for (const command of ['Xvfb', 'dbus-daemon', 'gdbus', 'gnome-keyring-daemon', 'ibus-daemon', 'setpriv', 'xfsettingsd']) assert.ok(read.commands.has(command), command);
  for (const service of ['org.freedesktop.portal.Desktop', 'org.freedesktop.impl.portal.desktop.gtk']) assert.ok(read.sessionServices.has(service), service);
  for (const engine of ['xkb:us::eng', 'hangul', 'mozc-jp']) assert.ok(read.ibusEngines.has(engine), engine);
});

test('a declaration that is not the declared form is refused with the file and what it found', (t) => {
  const path = join(folder(t), 'system-packages.json');
  const refused = (text, message) => {
    writeFileSync(path, text);
    assert.throws(() => readDeclaration(path), { message: `${path}: ${message}` });
  };
  refused('[]', 'the declaration is no object: []');
  refused('{"description":"d","commands":{},"sessionServices":{},"ibusEngines":{},"modules":{}}', 'the declaration has the unknown key modules');
  refused('{"description":"d","sessionServices":{},"ibusEngines":{}}', 'the declaration has no commands');
  refused('{"description":"d","commands":{"Xvfb":1},"sessionServices":{},"ibusEngines":{}}', 'commands names no Debian package for Xvfb: 1');
  refused('{"description":"d","commands":{"Xvfb":""},"sessionServices":{},"ibusEngines":{}}', 'commands names no Debian package for Xvfb: ""');
  refused('{"description":"d","commands":{},"sessionServices":[],"ibusEngines":{}}', 'sessionServices is no object: []');
  refused('{"description":"d","commands":{},"sessionServices":{}}', 'the declaration has no ibusEngines');
  refused('{"description":"d","commands":{},"sessionServices":{},"ibusEngines":{"hangul":null}}', 'ibusEngines names no Debian package for hangul: null');
  assert.throws(() => readDeclaration(join(path, 'missing.json')), { message: new RegExp(`^${join(path, 'missing.json')}: cannot read the declaration: ENOTDIR`) });
});

test('each command that no folder of PATH holds as an executable file and each service without a service file is named with its package', (t) => {
  const root = folder(t);
  const first = join(root, 'first');
  const second = join(root, 'second');
  file(first, 'Xvfb', '', 0o755);
  // A file without the execute permission and a folder of the name of a command are no command.
  file(first, 'gdbus', '', 0o644);
  mkdirSync(join(second, 'xfsettingsd'), { recursive: true });
  file(second, 'gdbus', '', 0o755);
  const services = join(root, 'share');
  const env = { PATH: `${join(root, 'none')}:${first}:${second}`, HOME: root, XDG_DATA_DIRS: services };
  file(join(services, 'dbus-1', 'services'), 'portal.service', '[D-BUS Service]\nName=org.soksak.test.Portal\nExec=/usr/libexec/soksak-test-portal\n', 0o644);
  assert.deepEqual(missingSystemPackages(declaration, env), [
    'the command xfsettingsd is on no folder of PATH: install the Debian package xfce4-settings',
    `the session bus service org.soksak.test.Backend has no service file in ${serviceFolders(env).join(', ')}: install the Debian package soksak-test-backend`,
  ]);
  file(join(root, '.local', 'share', 'dbus-1', 'services'), 'gtk.service', '[D-BUS Service]\nName=org.soksak.test.Backend\n', 0o644);
  file(first, 'xfsettingsd', '', 0o755);
  assert.deepEqual(missingSystemPackages(declaration, env), []);
});

test('the service folders are those of the standard session service folders of dbus-daemon', () => {
  assert.deepEqual(serviceFolders({ HOME: '/home/a', XDG_RUNTIME_DIR: '/run/user/1' }), [
    '/run/user/1/dbus-1/services', '/home/a/.local/share/dbus-1/services', '/usr/local/share/dbus-1/services', '/usr/share/dbus-1/services',
  ]);
  assert.deepEqual(serviceFolders({ HOME: '/home/a', XDG_DATA_HOME: '/data', XDG_DATA_DIRS: '/one:/two' }), [
    '/data/dbus-1/services', '/one/dbus-1/services', '/two/dbus-1/services', '/usr/share/dbus-1/services',
  ]);
});

test('a PATH without folders and an environment without a home are refused', () => {
  assert.throws(() => missingSystemPackages(declaration, { HOME: '/home/a' }), { message: 'PATH is not set, so no command can be found' });
  assert.throws(() => serviceFolders({}), { message: 'neither XDG_DATA_HOME nor HOME is set, so the service folder of the user is unknown' });
});

test('each IBus engine that the daemon does not list is named with its package', () => {
  assert.deepEqual(missingIbusEngines(declaration, new Set(['xkb:us::eng', 'xkb:de::ger'])), [
    'the IBus engine hangul is not installed: install the Debian package ibus-hangul',
    'the IBus engine mozc-jp is not installed: install the Debian package ibus-mozc',
  ]);
  assert.deepEqual(missingIbusEngines(declaration, new Set(['mozc-jp', 'hangul', 'xkb:us::eng'])), []);
});

/**
 * Writes a procfs folder of the test under `root`: `self/status` with the effective capabilities `capEff`, and each setting of
 * `settings`, a path under `sys` and its value, as the kernel writes it, with a newline.
 */
function proc(root, capEff, settings) {
  file(join(root, 'self'), 'status', `Name:\tnode\nCapInh:\t0000000000000000\nCapEff:\t${capEff}\nCapBnd:\t000001ffffffffff\n`, 0o644);
  for (const [path, value] of Object.entries(settings)) {
    const setting = join(root, 'sys', path);
    file(dirname(setting), setting.slice(dirname(setting).length + 1), `${value}\n`, 0o644);
  }
  return root;
}

/** The effective capabilities of a process without privileges and of a process with CAP_SYS_ADMIN, bit 21. */
const UNPRIVILEGED = '0000000000000000';
const SYS_ADMIN = '0000000000200000';

const REFUSALS = {
  limit: 'the setting user.max_user_namespaces is 0, so the kernel creates no user namespace, which the Linux tests of a read-only volume need: set it above 0 (docs/spec/verification.md#user-namespaces)',
  apparmor: 'the setting kernel.apparmor_restrict_unprivileged_userns is 1, so AppArmor confines a user namespace that a process without CAP_SYS_ADMIN creates with the profile unprivileged_userns, which denies the mount that the Linux tests of a read-only volume need: set it to 0 (docs/spec/verification.md#user-namespaces)',
  debian: 'the setting kernel.unprivileged_userns_clone is 0, so the kernel creates no user namespace for a process without CAP_SYS_ADMIN, which the Linux tests of a read-only volume need: set it to 1 (docs/spec/verification.md#user-namespaces)',
};

test('each setting of the kernel that refuses the user namespaces of the read-only volume tests is named', (t) => {
  const refusing = { 'user/max_user_namespaces': 0, 'kernel/apparmor_restrict_unprivileged_userns': 1, 'kernel/unprivileged_userns_clone': 0 };
  assert.deepEqual(refusedUserNamespaces(proc(folder(t), UNPRIVILEGED, refusing)), [REFUSALS.limit, REFUSALS.apparmor, REFUSALS.debian]);
  // CAP_SYS_ADMIN passes the AppArmor restriction and the setting of the Debian kernels, and no capability passes a limit of 0.
  assert.deepEqual(refusedUserNamespaces(proc(folder(t), SYS_ADMIN, refusing)), [REFUSALS.limit]);
  const allowing = { 'user/max_user_namespaces': 63000, 'kernel/apparmor_restrict_unprivileged_userns': 0, 'kernel/unprivileged_userns_clone': 1 };
  assert.deepEqual(refusedUserNamespaces(proc(folder(t), UNPRIVILEGED, allowing)), []);
});

test('a setting that the kernel does not have refuses nothing', (t) => {
  // A kernel without AppArmor and without the setting of the Debian kernels has only the limit of the user namespaces.
  assert.deepEqual(refusedUserNamespaces(proc(folder(t), UNPRIVILEGED, { 'user/max_user_namespaces': 15000 })), []);
});

test('a setting or a status that is not the form of the kernel is refused with the file and what it found', (t) => {
  const setting = proc(folder(t), UNPRIVILEGED, { 'user/max_user_namespaces': 'many' });
  assert.throws(() => refusedUserNamespaces(setting), { message: `${join(setting, 'sys/user/max_user_namespaces')}: the setting is no number: "many\\n"` });
  const capabilities = proc(folder(t), 'xyz', { 'user/max_user_namespaces': 15000, 'kernel/apparmor_restrict_unprivileged_userns': 1 });
  assert.throws(() => refusedUserNamespaces(capabilities), { message: `${join(capabilities, 'self/status')}: CapEff is no hexadecimal number: "xyz"` });
  const status = folder(t);
  file(join(status, 'self'), 'status', 'Name:\tnode\n', 0o644);
  file(join(status, 'sys', 'kernel'), 'unprivileged_userns_clone', '0\n', 0o644);
  assert.throws(() => refusedUserNamespaces(status), { message: `${join(status, 'self/status')}: the status has no CapEff line` });
});
