import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';
import { applicationArtifact, applicationExecutables, crashReportOf, crashReports, currentSystem, listProcesses, openApplication, openDisplaySession, PlatformOperationNotImplemented,
  executableFile, processExecutable, processFolderRoot, programFile, processServices, processStacks, quitApplication, releaseKey, releasePlatform, removeEndedDisplaySession, runNativeTests,
  systemCommand, temporaryFolderVariables, waitForLockRelease } from '../platform/platform.js';
import { processExecutable as linuxProcessExecutable } from '../platform/linux/process-executable.mjs';

const notImplemented = (operation, platform) => ({ name: 'PlatformOperationNotImplemented', message: `${operation} is not implemented on ${platform}` });

/** Each operation of the common selector with arguments, called for `platform`. */
const OPERATIONS = [
  ['applicationArtifact', (platform) => applicationArtifact('/work/target/debug', 'mygo', { platform })],
  ['applicationExecutables', (platform) => applicationExecutables('/work/artifact', 'mygo', { platform })],
  ['quitApplication', (platform) => quitApplication({ request: async () => { throw new Error('no request is sent'); } }, 'menu', { platform })],
  ['waitForLockRelease', (platform) => waitForLockRelease('/c/process.lock', 60, { platform })],
  ['listProcesses', (platform) => listProcesses({ platform })],
  ['runNativeTests', (platform) => runNativeTests('test-app', { platform })],
  ['crashReports', (platform) => crashReports('mygo', 0, { platform })],
  ['crashReportOf', (platform) => crashReportOf('mygo', 1, 0, { platform })],
  ['openApplication', (platform) => openApplication('/work/sok-mygo', { platform })],
  ['processStacks', (platform) => processStacks(1, '/work/stacks.txt', { platform })],
  ['processServices', (platform) => processServices(1, { platform })],
  ['openDisplaySession', (platform) => openDisplaySession('/work/session', { platform })],
  ['removeEndedDisplaySession', (platform) => removeEndedDisplaySession('/work/session', { platform })],
];

/** The operations of OPERATIONS that the Linux implementation provides; the others reject on Linux with their named error. */
const LINUX_OPERATIONS = new Set(['applicationArtifact', 'applicationExecutables', 'quitApplication', 'waitForLockRelease', 'listProcesses',
  'openDisplaySession', 'removeEndedDisplaySession']);
/** The operations of OPERATIONS that the Windows implementation provides; the others reject on Windows with their named error. */
const WINDOWS_OPERATIONS = new Set(['applicationArtifact', 'applicationExecutables', 'quitApplication', 'waitForLockRelease', 'listProcesses',
  'openDisplaySession', 'removeEndedDisplaySession']);
/** The operations of OPERATIONS that each platform implements. */
const IMPLEMENTED = new Map([['linux', LINUX_OPERATIONS], ['win32', WINDOWS_OPERATIONS]]);
/** The operations of OPERATIONS that `platform` does not implement. */
const unimplemented = (platform) => OPERATIONS.filter(([operation]) => !IMPLEMENTED.get(platform)?.has(operation));

test('application update registry fixtures select the declared release platform without architecture fallback', { timeout: 10000 }, () => {
  for (const fixture of ['operation-chains.test.mjs', 'app-update.test.mjs']) {
    const source = readFileSync(new URL(`../../e2e/${fixture}`, import.meta.url), 'utf8');
    const declaration = source.match(/const key = ([^;]+);/);
    assert.ok(declaration, `${fixture}: missing registry release key`);
    const key = (platform, arch, name) => runInNewContext(declaration[1], {
      process: { platform, arch }, app: { name },
      releasePlatform: () => releasePlatform({ platform, arch }),
      releaseKey: (host) => releaseKey(host, { platform, arch }),
    });
    for (const [platform, os] of [['darwin', 'darwin'], ['linux', 'linux'], ['win32', 'windows']]) {
      for (const arch of ['arm64', 'x64']) {
        for (const host of ['wailsv3', 'tauriv2', 'mygo']) {
          assert.equal(key(platform, arch, host), `${os}-${arch}-${host}`, `${fixture}: ${platform}-${arch}-${host}`);
        }
      }
    }
    assert.throws(() => key('unknown', 'arm64', 'mygo'), /unavailable/, fixture);
    assert.throws(() => key('darwin', 'unknown', 'mygo'), /unavailable/, fixture);
  }
});

test('operation chains take the registry release key from the platform declaration, never from a platform literal', { timeout: 10000 }, () => {
  for (const fixture of ['operation-chains.test.mjs', 'app-update.test.mjs']) {
    const source = readFileSync(new URL(`../../e2e/${fixture}`, import.meta.url), 'utf8');
    assert.equal(source.match(/const key = ([^;]+);/)?.[1], 'releaseKey(app.name)', fixture);
    assert.match(source, /import \{ releaseKey \} from "\.\.\/scripts\/platform\/platform\.js";/, fixture);
    assert.doesNotMatch(source, /darwin|linux|win32|macos/i, fixture);
  }
});

test('release platform keys match declared operating systems and architectures', { timeout: 10000 }, () => {
  for (const [platform, os] of [['darwin', 'darwin'], ['linux', 'linux'], ['win32', 'windows']]) {
    for (const arch of ['arm64', 'x64']) assert.equal(releasePlatform({ platform, arch }), `${os}-${arch}`);
  }
  assert.throws(() => releasePlatform({ platform: 'unknown', arch: 'arm64' }), /unavailable/);
  assert.throws(() => releasePlatform({ platform: 'darwin', arch: 'unknown' }), /unavailable/);
});

test('the current system is the process platform that the selector receives', { timeout: 10000 }, () => {
  for (const platform of ['darwin', 'linux', 'win32']) assert.equal(currentSystem({ platform }), platform);
  assert.ok(['darwin', 'linux', 'win32'].includes(currentSystem()));
});

test('the macOS application artifact gives neutral executables and its release key', { timeout: 10000 }, async () => {
  const artifact = await applicationArtifact('/work/target/debug', 'mygo', { platform: 'darwin' });
  assert.equal(artifact, '/work/target/debug/sok-mygo.app');
  assert.deepEqual(await applicationExecutables(artifact, 'mygo', { platform: 'darwin' }),
    { application: '/work/target/debug/sok-mygo.app/Contents/MacOS/sok-mygo', sok: '/work/target/debug/sok-mygo.app/Contents/MacOS/sok' });
  assert.equal(releaseKey('wailsv3', { platform: 'darwin', arch: 'arm64' }), 'darwin-arm64-wailsv3');
  assert.deepEqual(await crashReports('mygo', 0, { platform: 'darwin', folder: '/nonexistent/soksak-crash-reports' }), []);
});

test('the Linux application artifact is the application folder of the build output, which holds the application and sok', { timeout: 10000 }, async () => {
  const artifact = await applicationArtifact('/work/target/debug', 'tauriv2', { platform: 'linux' });
  assert.equal(artifact, '/work/target/debug/tauriv2/soksak');
  assert.deepEqual(await applicationExecutables(artifact, 'tauriv2', { platform: 'linux' }),
    { application: '/work/target/debug/tauriv2/soksak/sok-tauriv2', sok: '/work/target/debug/tauriv2/soksak/sok' });
  assert.equal(releaseKey('tauriv2', { platform: 'linux', arch: 'x64' }), 'linux-x64-tauriv2');
});

test('the Windows application artifact is the application folder of the build output, which holds the application and sok', { timeout: 10000 }, async () => {
  const artifact = await applicationArtifact('C:\\work\\target\\debug', 'tauriv2', { platform: 'win32' });
  assert.equal(artifact, 'C:\\work\\target\\debug\\tauriv2\\soksak');
  assert.deepEqual(await applicationExecutables(artifact, 'tauriv2', { platform: 'win32' }),
    { application: 'C:\\work\\target\\debug\\tauriv2\\soksak\\sok-tauriv2.exe', sok: 'C:\\work\\target\\debug\\tauriv2\\soksak\\sok.exe' });
  assert.equal(releaseKey('tauriv2', { platform: 'win32', arch: 'x64' }), 'windows-x64-tauriv2');
});

test('on Windows a quit by the menu or the key sends the quit request host.quit, and the display session is the desktop of the logon', { timeout: 10000 }, async () => {
  const requests = [];
  let reply = null;
  const client = { async request(method, params) {
    requests.push([method, params]);
    return reply;
  } };
  // The Windows hosts have no application menu, whose Quit item has the key equivalent cmd+q, so both paths quit by the request.
  for (const by of ['menu', 'key']) assert.equal(await quitApplication(client, by, { platform: 'win32' }), 'the quit request host.quit');
  assert.deepEqual(requests, [['command.run', { window: 'main', name: 'host.quit', params: {} }],
    ['command.run', { window: 'main', name: 'host.quit', params: {} }]]);
  reply = { refused: true };
  await assert.rejects(() => quitApplication(client, 'key', { platform: 'win32' }), /^Error: host\.quit returned \{"refused":true\}, expected null$/);
  await assert.rejects(() => quitApplication(client, 'shortcut', { platform: 'win32' }), /^Error: unknown quit path "shortcut"$/);
  const session = await openDisplaySession('C:\\work\\target\\e2e\\run\\session', { platform: 'win32' });
  assert.deepEqual(session.env, {});
  await session.end();
  assert.deepEqual(await removeEndedDisplaySession('C:\\work\\target\\e2e\\run\\session', { platform: 'win32' }), []);
});

test('on Linux a quit by the key sends Control+Q, and a quit by the menu selects the item whose key equivalent is cmd+q', { timeout: 10000 }, async () => {
  const requests = [];
  const client = { async request(method, params) {
    requests.push([method, params]);
    if (method === 'status.get') return { menus: [{ title: 'soksak', items: [{ title: 'Quit soksak', key: 'cmd+q' }] }] };
    if (method === 'windows.list') return [{ window: 'main' }];
    return null;
  } };
  assert.equal(await quitApplication(client, 'key', { platform: 'linux' }), 'Control+Q');
  assert.deepEqual(requests.slice(1).map(([, params]) => params), [
    { window: 'main', key: 'q', text: 'q', modifiers: ['control'], phase: 'down' },
    { window: 'main', key: 'q', text: 'q', modifiers: ['control'], phase: 'up' }]);
  assert.equal(await quitApplication(client, 'menu', { platform: 'linux' }), 'the item Quit soksak');
  assert.deepEqual(requests.at(-1), ['command.run', { window: 'main', name: 'host.menu.select', params: { menu: 'soksak', title: 'Quit soksak' } }]);
});

test('a quit asks the application through the endpoint and returns the name of the action, on the menu and on the key', { timeout: 10000 }, async () => {
  const requests = [];
  const client = { async request(method, params) {
    requests.push([method, params]);
    if (method === 'status.get') return { menus: [{ title: 'soksak', items: [{ title: 'Quit soksak', key: 'cmd+q' }] }] };
    if (method === 'windows.list') return [{ window: 'w1' }];
    return null;
  } };
  assert.equal(await quitApplication(client, 'menu', { platform: 'darwin' }), 'the item Quit soksak');
  assert.equal(await quitApplication(client, 'key', { platform: 'darwin' }), 'Command+Q');
  assert.deepEqual(requests.map(([method]) => method), ['status.get', 'command.run', 'windows.list', 'input.key', 'input.key']);
  await assert.rejects(() => quitApplication(client, 'shortcut', { platform: 'darwin' }), /unknown quit path "shortcut"/);
});

// The key down of Command+Q starts the quit, which closes the window and may end the process before the key up arrives, so an up that
// finds the window gone or the connection closed completes the press; any other failure of the up still fails the quit.
test('a quit by the key completes when the quit that the key down started closed the window before the key up', { timeout: 10000 }, async () => {
  const keyClient = (upFailure) => {
    const client = { closed: false, async request(method, params) {
      if (method === 'windows.list') return [{ window: 'main' }];
      if (params.phase === 'up') {
        const error = new Error(upFailure.message);
        error.code = upFailure.code;
        if (upFailure.closes) client.closed = true;
        throw error;
      }
      return null;
    } };
    return client;
  };
  assert.equal(await quitApplication(keyClient({ code: 1003, message: 'window "main" does not exist' }), 'key', { platform: 'darwin' }),
    'Command+Q');
  assert.equal(await quitApplication(keyClient({ message: 'endpoint connection closed', closes: true }), 'key', { platform: 'darwin' }),
    'Command+Q');
  await assert.rejects(() => quitApplication(keyClient({ code: 1005, message: 'late' }), 'key', { platform: 'darwin' }), /late/);
});

for (const platform of ['linux', 'win32']) {
  test(`${platform}: the common selector imports, and each operation that ${platform} does not implement rejects with its named error when called`, { timeout: 10000 }, () => {
    const selector = new URL('../platform/platform.js', import.meta.url).href;
    const script = `Object.defineProperty(process, 'platform', { value: ${JSON.stringify(platform)} });
const selected = await import(${JSON.stringify(selector)});
const calls = {
  applicationArtifact: () => selected.applicationArtifact('/work/target/debug', 'mygo'),
  applicationExecutables: () => selected.applicationExecutables('/work/artifact', 'mygo'),
  quitApplication: () => selected.quitApplication({ request: async () => { throw Error('no request is sent'); } }, 'menu'),
  waitForLockRelease: () => selected.waitForLockRelease('/c/process.lock', 60),
  listProcesses: () => selected.listProcesses(),
  runNativeTests: () => selected.runNativeTests('test-app'),
  crashReports: () => selected.crashReports('mygo', 0),
  crashReportOf: () => selected.crashReportOf('mygo', 1, 0),
  openApplication: () => selected.openApplication('/work/sok-mygo'),
  processStacks: () => selected.processStacks(1, '/work/stacks.txt'),
  processServices: () => selected.processServices(1),
  openDisplaySession: () => selected.openDisplaySession('/work/session'),
  removeEndedDisplaySession: () => selected.removeEndedDisplaySession('/work/session'),
};
const names = ${JSON.stringify(unimplemented(platform).map(([operation]) => operation))};
const results = {};
for (const name of names) {
  const call = calls[name];
  try { await call(); results[name] = 'passed'; }
  catch (error) { results[name] = (error instanceof selected.PlatformOperationNotImplemented ? 'named ' : 'other ') + error.message; }
}
process.stdout.write(JSON.stringify(results));`;
    const result = spawnSync(process.execPath, ['--input-type=module', '-e', script], { encoding: 'utf8', timeout: 10000 });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(JSON.parse(result.stdout), Object.fromEntries(unimplemented(platform).map(([operation]) =>
      [operation, `named ${operation} is not implemented on ${platform}`])));
  });
}

// The command table of a system returns the command of a tool and runs nothing (docs/spec/hosts.md#structure-checks).
test('a tool command is the program and the arguments of the selected system, and a system without it fails with its name', { timeout: 10000 }, () => {
  assert.deepEqual(systemCommand('applicationVersionRead', ['/a/soksak.app'], { platform: 'darwin' }),
    ['plutil', ['-extract', 'CFBundleShortVersionString', 'raw', '/a/soksak.app/Contents/Info.plist']]);
  for (const platform of ['linux', 'win32', 'unknown', '__proto__']) {
    assert.throws(() => systemCommand('applicationVersionRead', ['/a/soksak.app'], { platform }), notImplemented('applicationVersionRead', platform));
  }
  assert.throws(() => systemCommand('noSuchCommand', [], { platform: 'darwin' }), PlatformOperationNotImplemented);
});

test('an unimplemented platform operation rejects with its named error when it is called', { timeout: 10000 }, async () => {
  for (const platform of ['linux', 'win32', 'unknown', '__proto__']) {
    for (const [operation, call] of unimplemented(platform)) {
      await assert.rejects(() => call(platform), notImplemented(operation, platform), `${operation} on ${platform}`);
      await assert.rejects(() => call(platform), PlatformOperationNotImplemented);
    }
  }
});

// The folder of the temporary folders of macOS and Linux is the /tmp of the computer with its links resolved, which a Windows computer
// does not have, so the case runs on a unix system only.
const NO_TMP = currentSystem() === 'win32' && 'the folder of the temporary folders of macOS and Linux is /tmp of the computer, which Windows does not have';

test('the temporary folders of a test run lie in /tmp on a unix system', { timeout: 10000, skip: NO_TMP }, async () => {
  for (const platform of ['darwin', 'linux']) assert.equal(await processFolderRoot({ platform }), realpathSync('/tmp'), platform);
});

test('the temporary folders of a test run lie in the temporary folder on Windows', { timeout: 10000 }, async () => {
  assert.equal(await processFolderRoot({ platform: 'win32' }), tmpdir());
  await assert.rejects(() => processFolderRoot({ platform: 'unknown' }), notImplemented('processFolderRoot', 'unknown'));
});

test('a test process gets its temporary folder in the variables that the libraries of its system read', { timeout: 10000 }, async () => {
  // Node reads TMPDIR on macOS and Linux; on Windows Node reads TEMP and then TMP, and GetTempPath2W, which Go and Rust call, reads TMP
  // and then TEMP (docs/operations/examples.md#temporary-folders).
  for (const platform of ['darwin', 'linux']) {
    assert.deepEqual((await temporaryFolderVariables({ platform }))('/tmp/soksak-a/1'), { TMPDIR: '/tmp/soksak-a/1/' }, platform);
  }
  const windows = 'C:\\Temp\\soksak-a\\1';
  assert.deepEqual((await temporaryFolderVariables({ platform: 'win32' }))(windows), { TMPDIR: `${windows}\\`, TEMP: windows, TMP: windows });
  await assert.rejects(() => temporaryFolderVariables({ platform: 'unknown' }), notImplemented('temporaryFolderVariables', 'unknown'));
});

test('the program file of a path is the path on macOS and Linux and the path with .exe on Windows', { timeout: 10000 }, async () => {
  // docs/spec/sidecars.md#executable-file: a declared executable names the program without the extension of Windows.
  for (const platform of ['darwin', 'linux']) assert.equal(await programFile('/work/bin/worker', { platform }), '/work/bin/worker', platform);
  const windows = 'C:\\work\\bin\\worker';
  assert.equal(await programFile(windows, { platform: 'win32' }), `${windows}.exe`);
  await assert.rejects(() => programFile('/work/bin/worker', { platform: 'unknown' }), notImplemented('programFile', 'unknown'));
});

test('an executable file is a regular file with an execute bit on unix and a regular file of a program extension on Windows', { timeout: 10000 }, async (t) => {
  const folder = mkdtempSync(join(tmpdir(), 'platform-executable-'));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const program = join(folder, 'worker.exe');
  const plain = join(folder, 'worker');
  writeFileSync(program, '');
  writeFileSync(plain, '');
  // Windows keeps no execute bit, and the command processor runs a file by an extension of PATHEXT, as ExecutableFile of the Go
  // platform of sok judges it; its default list names .COM, .EXE, .BAT and .CMD.
  assert.equal(await executableFile(program, { platform: 'win32' }), true);
  assert.equal(await executableFile(plain, { platform: 'win32' }), false);
  assert.equal(await executableFile(folder, { platform: 'win32' }), false);
  assert.equal(await executableFile(join(folder, 'missing.exe'), { platform: 'win32' }), false);
  await assert.rejects(() => executableFile(plain, { platform: 'unknown' }), notImplemented('executableFile', 'unknown'));
  // The execute bit is a file mode of unix, which a Windows computer does not keep.
  if (currentSystem() === 'win32') return;
  chmodSync(plain, 0o755);
  chmodSync(program, 0o644);
  for (const platform of ['darwin', 'linux']) {
    assert.deepEqual(await Promise.all([plain, program, folder].map((path) => executableFile(path, { platform }))), [true, false, false], platform);
  }
});

test('the common platform modules name no macOS mechanism', { timeout: 10000 }, () => {
  const forbidden = /bundle|shortcut|\bcmd\b|command\+|lockf|flock|Xvfb|dbus|\bps\b|Library|\.app\b|keylayout|inputmethod|\bTIS|Contents\/MacOS|Command\+Q|Control\+Q/;
  for (const path of ['../platform/platform.js', '../../e2e/platform/platform.js', '../test-app.mjs']) {
    const lines = readFileSync(new URL(path, import.meta.url), 'utf8').split('\n')
      // `item.app` and `host.app` are the application name of a step and of a host entry, not an application bundle.
      .map((line) => line.replace(/\b(item|host)\.app\b/g, '$1.name'))
      // The candidate and ordinary artifact contexts name the artifact of each host in their declared field `bundle`
      // (docs/operations/examples.md); only that field access and its validation message are allowed.
      .map((line) => line.replace(/\bhost\.bundle\b|\bbundle: `\/candidate\/\$\{app\}`|\$\{host\.name\} bundle must be absolute|\)\.bundle;/g, ''));
    const named = lines.flatMap((line, index) => (forbidden.test(line) ? [`${path}:${index + 1}: ${line.trim()}`] : []));
    assert.deepEqual(named, [], path);
  }
});

test('evidence dispatch refuses unsupported and unknown process platforms explicitly', { timeout: 10000 }, async () => {
  for (const platform of ['win32', 'unknown', '__proto__']) {
    await assert.rejects(() => processExecutable(1, { platform }), notImplemented('processExecutable', platform));
  }
});

test('linux process identity reads the executable link of the live PID', { timeout: 10000 }, async () => {
  const links = [];
  const readLink = async (path) => { links.push(path); return '/opt/soksak/sok-mygo '; };
  assert.equal(await processExecutable(4242, { platform: 'linux', readLink }), '/opt/soksak/sok-mygo ');
  assert.deepEqual(links, ['/proc/4242/exe']);
  await assert.rejects(() => linuxProcessExecutable(7, { readLink: async () => { throw new Error('ENOENT: no such file or directory'); } }),
    /^Error: process executable identity unavailable for PID 7: ENOENT: no such file or directory$/);
});

test('metadata-only evidence remains importable on a platform without process lookup', { timeout: 10000 }, () => {
  const selector = new URL('../platform/platform.js', import.meta.url).href;
  const evidence = new URL('../test-evidence.mjs', import.meta.url).href;
  const script = `Object.defineProperty(process, 'platform', { value: 'win32' });
const selected = await import(${JSON.stringify(selector)});
const evidence = await import(${JSON.stringify(evidence)});
if (typeof evidence.collectEvidence !== 'function') throw Error('missing metadata collector');
if (selected.releasePlatform() !== 'windows-' + process.arch) throw Error('incorrect runtime release platform');
try { await selected.processExecutable(process.pid); throw Error('unsupported lookup passed'); }
catch (error) { if (error.message !== 'processExecutable is not implemented on win32') throw error; }`;
  const result = spawnSync(process.execPath, ['--input-type=module', '-e', script], { encoding: 'utf8', timeout: 5000 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
});
