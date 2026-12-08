import assert from 'node:assert/strict';
import { test } from 'node:test';
import { execFileSync } from 'node:child_process';
import { nodeProgramCommand } from '@soksak/window-check/platform/platform.mjs';
import { chmodSync, mkdirSync, readdirSync, readFileSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { fileURLToPath } from 'node:url';
import { archiveEntries, extractReleaseFile, installedAddressed, packReleasePackages, writeReleaseFile, RELEASE_PACKAGES, releaseClosure, releaseFileName, releaseManifest } from '../pack-release-packages.mjs';
import { temporaryFolder } from '../temporary-folder.mjs';

const ROOT = fileURLToPath(new URL('../..', import.meta.url));
const CHECK_PACKAGES = ['packages/plugin-api', 'packages/client', 'packages/log-contract', 'packages/window-check'];

// The release file keeps the rule of the tar program that wrote it before: each folder before its contents in the order that the file
// system lists them, with the permission bits and the modification time to the second of the file system, and the bytes of each file.
test('a release file holds the folder package in the order of the file system with its permission bits and modification times', { timeout: 10000 }, (t) => {
  const work = temporaryFolder('soksak-release-file-test-');
  t.after(work.remove);
  const put = (path, text, mode, seconds) => {
    mkdirSync(join(work.path, path, '..'), { recursive: true });
    writeFileSync(join(work.path, path), text);
    chmodSync(join(work.path, path), mode);
    utimesSync(join(work.path, path), seconds, seconds);
  };
  put('package/package.json', '{}\n', 0o644, 499162500);
  put('package/bin/run.mjs', '#!/usr/bin/env node\n', 0o755, 1700000000);
  put('package/node_modules/@soksak/client/index.js', 'export {};\n', 0o644, 1700000001);
  utimesSync(join(work.path, 'package/bin'), 1700000002, 1700000002);
  const expected = [];
  const walk = (path) => {
    const stat = statSync(join(work.path, path));
    // A folder that can be read can be searched: its entry has the search bit of each class that may read it, which Windows, whose
    // folders Node reports as 0o666, lacks.
    const mode = stat.mode & 0o7777;
    expected.push({ path: stat.isDirectory() ? `${path}/` : path, type: stat.isDirectory() ? 'Directory' : 'File', mode: stat.isDirectory() ? mode | ((mode & 0o444) >> 2) : mode,
      mtime: Math.floor(stat.mtimeMs / 1000) * 1000, data: stat.isDirectory() ? '' : readFileSync(join(work.path, path), 'utf8') });
    if (stat.isDirectory()) for (const name of readdirSync(join(work.path, path))) walk(`${path}/${name}`);
  };
  walk('package');
  const file = join(work.path, 'release.tgz');
  writeReleaseFile(work.path, file);
  assert.deepEqual(archiveEntries(file).map(({ path, type, mode, mtime, data }) => ({ path, type, mode, mtime: mtime.getTime(), data: data.toString('utf8') })), expected);
  const extracted = join(work.path, 'extracted');
  mkdirSync(extracted);
  extractReleaseFile(file, extracted);
  assert.equal(readFileSync(join(extracted, 'package/bin/run.mjs'), 'utf8'), '#!/usr/bin/env node\n');
  assert.equal(Math.floor(statSync(join(extracted, 'package/package.json')).mtimeMs / 1000), 499162500);
});

test('a release file is named by its package and version', { timeout: 1000 }, () => {
  assert.equal(releaseFileName('@soksak/window-check', '0.0.41'), 'soksak-window-check-0.0.41.tgz');
});

test('a workspace dependency of a published package is held by the release file of the package', { timeout: 1000 }, () => {
  const source = { name: '@soksak/window-check', version: '0.0.41', dependencies: { '@soksak/client': 'workspace:*', ajv: '^8.0.0' }, devDependencies: { '@soksak/log-contract': 'workspace:*' } };
  const packed = { name: '@soksak/window-check', version: '0.0.41', dependencies: { '@soksak/client': '0.0.41', ajv: '^8.0.0' }, devDependencies: { '@soksak/log-contract': '0.0.41' } };
  const manifest = releaseManifest(packed, source, new Map([['@soksak/window-check', source], ['@soksak/client', { name: '@soksak/client', dependencies: { chalk: '^5.0.0' } }], ['@soksak/log-contract', {}]]));
  assert.deepEqual(manifest.bundleDependencies, ['@soksak/client']);
  assert.deepEqual(manifest.dependencies, { '@soksak/client': '0.0.41', ajv: '^8.0.0', chalk: '^5.0.0' });
  assert.equal(packed.bundleDependencies, undefined, 'the packed manifest is not changed in place');
  assert.throws(() => releaseManifest(packed, source, new Map([['@soksak/window-check', source]])), /dependencies @soksak\/client is a workspace package that the release does not publish/);
  const peer = { name: '@soksak/window-check', version: '0.0.41', peerDependencies: { '@soksak/client': 'workspace:*' } };
  assert.throws(() => releaseManifest(peer, peer, new Map([['@soksak/window-check', peer], ['@soksak/client', {}]])), /peerDependencies @soksak\/client is a workspace package that the release file cannot hold/);
});

// A dependency named by an address, such as the prebuilt release file of a fork, is held as its installed copy, whose version the
// release manifest names, and its registry dependencies become dependencies of the package.
test('a dependency named by an address is held by the release file as its installed copy', { timeout: 1000 }, () => {
  const address = 'https://example.org/releases/watcher-1.0.0-fork.1.tgz';
  const source = { name: '@soksak/window-check', version: '0.0.41', dependencies: { '@parcel/watcher': address } };
  const published = new Map([['@soksak/window-check', source]]);
  const installed = new Map([['@parcel/watcher', { name: '@parcel/watcher', version: '1.0.0-fork.1', dependencies: { 'is-glob': '^4.0.3' } }]]);
  const manifest = releaseManifest(structuredClone(source), source, published, installed);
  assert.deepEqual(manifest.bundleDependencies, ['@parcel/watcher']);
  assert.deepEqual(manifest.dependencies, { '@parcel/watcher': '1.0.0-fork.1', 'is-glob': '^4.0.3' });
  assert.throws(() => releaseManifest(source, source, published), /dependencies @parcel\/watcher names the address https:\/\/example\.org\/releases\/watcher-1\.0\.0-fork\.1\.tgz, and no installed copy of it is given/);
  const optional = { ...source, dependencies: {}, optionalDependencies: { '@parcel/watcher': address } };
  assert.throws(() => releaseManifest(optional, optional, published, installed), /optionalDependencies @parcel\/watcher names an address/);
});

test('every workspace dependency of a release package is a package that the release publishes', { timeout: 1000 }, () => {
  const manifests = RELEASE_PACKAGES.map((folder) => JSON.parse(readFileSync(join(ROOT, folder, 'package.json'), 'utf8')));
  const published = new Map(manifests.map((manifest) => [manifest.name, manifest]));
  for (const [index, manifest] of manifests.entries()) {
    assert.doesNotThrow(() => releaseManifest(manifest, manifest, published, installedAddressed(ROOT, RELEASE_PACKAGES[index], manifest)));
  }
  assert.equal(new Set(manifests.map((manifest) => manifest.version)).size, 1, 'the release packages declare different versions');
});

// The install test packs only the closure of the window check, so it runs on every platform that runs the tests: a release package
// that is restricted to one platform (`os`), such as the macOS process identity package, cannot be packed on another.
test('the release closure of the window check holds no package restricted to a platform', { timeout: 1000 }, () => {
  const closure = releaseClosure(ROOT, 'packages/window-check');
  assert.deepEqual(closure, CHECK_PACKAGES);
  for (const folder of closure) {
    const manifest = JSON.parse(readFileSync(join(ROOT, folder, 'package.json'), 'utf8'));
    assert.equal(manifest.os, undefined, `${folder} is restricted to the platforms ${manifest.os}`);
  }
  assert.throws(() => releaseClosure(ROOT, 'packages/workbench'), /not a package that the release publishes/);
});

// A plugin repository installs @soksak/window-check from the core release, so the packed packages name no workspace version or address
// and hold every module that their exports and bins name.
test('the packed window check packages resolve from the core release and hold their exported modules', { timeout: 60000 }, (t) => {
  const out = temporaryFolder('soksak-release-pack-test-');
  t.after(out.remove);
  const files = packReleasePackages({ root: ROOT, destination: out.path, folders: CHECK_PACKAGES });
  assert.equal(files.length, CHECK_PACKAGES.length);
    for (const file of files) {
    const packed = new Map(archiveEntries(file).map((entry) => [entry.path, entry]));
    const entries = new Set(packed.keys());
    const manifest = JSON.parse(packed.get('package/package.json').data.toString('utf8'));
    assert.equal(file, join(out.path, releaseFileName(manifest.name, manifest.version)));
    for (const field of ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies']) {
      for (const [name, range] of Object.entries(manifest[field] ?? {})) {
        assert.doesNotMatch(range, /^workspace:/, `${manifest.name} ${field} ${name} names a workspace version`);
        assert.doesNotMatch(range, /^(https?|file):/, `${manifest.name} ${field} ${name} names a dependency by an address`);
      }
    }
    const targets = [...Object.values(manifest.exports ?? {}), ...Object.values(manifest.bin ?? {})].flatMap((value) => typeof value === 'string' ? [value] : Object.values(value));
    for (const target of targets) {
      const path = posix.join('package', target);
      const held = target.endsWith('/') ? [...entries].some((entry) => entry.startsWith(path)) : entries.has(path);
      assert.ok(held, `${manifest.name} names ${target} that its release file does not hold`);
    }
    if (manifest.name !== '@soksak/window-check') continue;
    // A plugin repository runs its checks with the bin, the catalog of core, the start state and the start probe of the release.
    for (const path of ['catalog.mjs', 'core-events.json', 'start.mjs', 'test-app.mjs', 'sok-test-app.mjs',
      'fixtures/start-probe/plugin.json', 'fixtures/start-probe/package.json', 'fixtures/start-probe/ui/page.html', 'fixtures/start-probe/ui/app.js']) {
      assert.ok(entries.has(`package/${path}`), `@soksak/window-check does not hold ${path}`);
    }
    assert.equal(packed.get('package/core-events.json').data.toString('utf8'),
      readFileSync(join(ROOT, 'docs/spec/events.json'), 'utf8'), 'the core catalog of @soksak/window-check differs from docs/spec/events.json');
    assert.equal(manifest.bin['sok-test-app'], './sok-test-app.mjs');
    // The file watcher is the prebuilt release file of the fork, which an address names, so the window check holds its installed copy
    // with the platform packages that it holds in turn.
    // The kit release, which an address names too, serves the local releases API of the check registry build of `sok-test-app`.
    assert.deepEqual(manifest.bundleDependencies, ['@soksak/client', '@soksak/log-contract', '@soksak/plugin-api', '@parcel/watcher', '@soksak/kit']);
    assert.ok(entries.has('package/node_modules/@soksak/kit/github-stub.js'), '@soksak/window-check does not hold the releases API of the kit');
    for (const name of manifest.bundleDependencies) {
      assert.ok(entries.has(`package/node_modules/${name}/package.json`), `@soksak/window-check does not hold ${name}`);
    }
    const watcher = JSON.parse(packed.get('package/node_modules/@parcel/watcher/package.json').data.toString('utf8'));
    assert.equal(manifest.dependencies['@parcel/watcher'], watcher.version);
    assert.deepEqual(watcher.scripts, {}, 'the held file watcher runs an install script');
    assert.ok(entries.has('package/node_modules/@parcel/watcher/node_modules/@parcel/watcher-darwin-arm64/watcher.node'), 'the held file watcher holds no macOS addon');
    for (const [name, range] of Object.entries(watcher.dependencies)) assert.equal(manifest.dependencies[name], range, `@soksak/window-check does not depend on ${name} of the held file watcher`);
  }
});

// pnpm 11 refuses a dependency of a dependency that a URL names (blockExoticSubdeps), so a plugin repository with the default
// settings installs the window check release only when the file holds its workspace dependencies itself.
test('a pnpm project with the default settings installs the window check release and imports its modules', { timeout: 300000 }, (t) => {
  const out = temporaryFolder('soksak-release-install-out-');
  const project = temporaryFolder('soksak-release-install-project-');
  t.after(out.remove);
  t.after(project.remove);
  const files = packReleasePackages({ root: ROOT, destination: out.path, folders: releaseClosure(ROOT, 'packages/window-check') });
  const release = files.find((file) => file.endsWith(releaseFileName('@soksak/window-check', JSON.parse(readFileSync(join(ROOT, 'packages/window-check/package.json'), 'utf8')).version)));
  assert.ok(release, 'the window check release file is not packed');
  writeFileSync(join(project.path, 'package.json'), `${JSON.stringify({ name: 'consumer', private: true, type: 'module', devDependencies: { '@soksak/window-check': `file:${release}` } })}\n`);
  // koffi runs no install script, because its package holds the prebuilt binary of each platform, and the held file watcher has none;
  // no security setting is lowered.
  writeFileSync(join(project.path, 'pnpm-workspace.yaml'), "allowBuilds:\n  koffi: false\n");
  const install = nodeProgramCommand('pnpm', ['install', '--prefer-offline']);
  execFileSync(install.file, install.args, { cwd: project.path, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8', env: { ...process.env, npm_config_user_agent: '' } });
  const imported = execFileSync(process.execPath, ['--input-type=module', '-e',
    "for (const m of ['catalog.mjs', 'start.mjs', 'folder-wait.mjs', 'test-app.mjs']) await import(`@soksak/window-check/${m}`); console.log('imported');"], { cwd: project.path, encoding: 'utf8' });
  assert.equal(imported.trim(), 'imported');
});
