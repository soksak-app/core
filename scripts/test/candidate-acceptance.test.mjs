import assert from 'node:assert/strict';
import { test } from 'node:test';
import { execFileSync } from 'node:child_process';
import { chmod, cp, mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { hashTree } from '../candidate-identity.mjs';
import { candidateAssetNames, candidateFiles, releaseTargetProblems } from '../candidate-acceptance.mjs';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));
const BUNDLES = fileURLToPath(new URL('./fixtures/candidate-bundles/', import.meta.url));
const REFUSAL = 'packages/host/mygo/src/platform/linux/main_thread.go';

/** Writes the Linux layer of the mygo adapter of a root fixture, with or without its declaration of a start refusal. */
async function mygoLinuxLayer(root, refuses) {
  await mkdir(join(root, 'packages/host/mygo/src/platform/linux'), { recursive: true });
  await writeFile(join(root, REFUSAL), refuses
    ? '//go:build linux\n\npackage linux\n\nfunc init() { platform.RefuseStart(ErrNoWorker) }\n'
    : '//go:build linux\n\npackage linux\n\n// A layer that calls platform.RefuseStart( in a comment declares no refusal.\n');
}

async function rootFixture(t) {
  const root = await mkdtemp(join(tmpdir(), 'soksak-acceptance-files-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  for (const [path, name] of [['packages/plugin-api', '@soksak/plugin-api'], ['packages/process-identity', '@soksak/native-process-identity-darwin'],
    ['packages/client', '@soksak/client'], ['packages/log-contract', '@soksak/log-contract'], ['packages/window-check', '@soksak/window-check']]) {
    await mkdir(join(root, path), { recursive: true });
    await writeFile(join(root, path, 'package.json'), JSON.stringify({ name, version: '0.0.39' }));
  }
  await mygoLinuxLayer(root, true);
  return root;
}

// The release files of a run: the zip of each candidate host bundle of macOS, the gzip tar of each candidate host folder of Linux
// except the withheld mygo folder, and the release file of each package, with the tree hash of each application.
async function releaseFiles(t) {
  const root = await rootFixture(t);
  const files = join(root, 'files');
  await mkdir(files);
  const { names } = await candidateAssetNames(root);
  const expected = [];
  for (const host of ['mygo', 'tauriv2', 'wailsv3']) {
    const folder = join(root, 'darwin', host);
    const bundle = join(folder, 'soksak.app');
    await cp(join(BUNDLES, host, 'Contents'), join(bundle, 'Contents'), { recursive: true });
    await chmod(join(bundle, 'Contents/MacOS', `sok-${host}`), 0o755);
    expected.push(['darwin', host, await hashTree(bundle)]);
    execFileSync('zip', ['-q', '-r', join(files, `soksak-0.0.39-darwin-arm64-${host}.zip`), 'soksak.app'], { cwd: folder });
  }
  for (const host of ['tauriv2', 'wailsv3']) {
    const parent = join(root, 'linux', host);
    const folder = join(parent, 'soksak');
    await mkdir(folder, { recursive: true });
    await writeFile(join(folder, 'version'), '0.0.39\n');
    for (const name of [`sok-${host}`, 'sok']) {
      await writeFile(join(folder, name), '#!/bin/sh\n');
      await chmod(join(folder, name), 0o755);
    }
    await writeFile(join(folder, 'libsoksak-linux.so'), 'shared object');
    expected.push(['linux', host, await hashTree(folder)]);
    execFileSync('tar', ['-czf', join(files, `soksak-0.0.39-linux-arm64-${host}.tar.gz`), 'soksak'], { cwd: parent });
  }
  for (const name of names.filter((name) => name.endsWith('.tgz'))) await writeFile(join(files, name), 'packed release bytes');
  assert.deepEqual(names.filter((name) => name.endsWith('.tgz')), ['soksak-client-0.0.39.tgz', 'soksak-log-contract-0.0.39.tgz',
    'soksak-native-process-identity-darwin-0.0.39.tgz', 'soksak-plugin-api-0.0.39.tgz', 'soksak-window-check-0.0.39.tgz']);
  return { root, files, expected };
}

test('candidate publication hashes the exact downloaded files and complete bundle contents', { timeout: 10000 }, async (t) => {
  const { root, files, expected } = await releaseFiles(t);
  const observed = await candidateFiles(root, files);
  assert.equal(observed.assets.length, 10);
  assert.deepEqual(observed.bundles.map((b) => [b.platform, b.app, b.bundleSha256]), expected);
});

test('candidate publication refuses a Linux release whose entries leave the application folder', { timeout: 10000 }, async (t) => {
  const { root, files } = await releaseFiles(t);
  const other = join(root, 'other');
  await mkdir(join(other, 'elsewhere'), { recursive: true });
  await writeFile(join(other, 'elsewhere', 'file'), 'outside');
  const release = join(files, 'soksak-0.0.39-linux-arm64-wailsv3.tar.gz');
  execFileSync('tar', ['-czf', release, 'elsewhere'], { cwd: other });
  await assert.rejects(() => candidateFiles(root, files), new RegExp(`^Error: ${release}: unexpected release member path$`));
});

test('candidate publication refuses a release file set with an extra or a missing file', { timeout: 10000 }, async (t) => {
  const { root, files } = await releaseFiles(t);
  await writeFile(join(files, 'unaccepted.txt'), 'extra');
  await assert.rejects(() => candidateFiles(root, files), /must be exactly/);
  await rm(join(files, 'unaccepted.txt'));
  await rm(join(files, 'soksak-plugin-api-0.0.39.tgz'));
  await assert.rejects(() => candidateFiles(root, files), /must be exactly/);
});

test('the release withholds the application of each host whose platform layer declares a start refusal', { timeout: 1000 }, async () => {
  assert.deepEqual(await releaseTargetProblems(ROOT), []);
});

test('the release targets fail where the withheld applications and the start refusals disagree', { timeout: 1000 }, async (t) => {
  const root = await rootFixture(t);
  const withheld = [{ host: 'mygo', platform: 'linux', reason: 'mygo has no worker on Linux' }];
  assert.deepEqual(await releaseTargetProblems(root, withheld), []);
  assert.deepEqual(await releaseTargetProblems(root, []), [`${REFUSAL} declares a start refusal of mygo on linux, so the release must `
    + 'withhold the linux mygo application, which would refuse to start']);
  await mygoLinuxLayer(root, false);
  assert.deepEqual(await releaseTargetProblems(root, withheld), ['the release withholds the linux mygo application, but no source of '
    + 'packages/host/mygo/src/platform/linux declares a start refusal of mygo']);
  await assert.rejects(() => candidateAssetNames(root), /^Error: the release targets disagree with the start refusals:\nthe release withholds/);
});

test('the release targets fail on a withheld application that names no candidate, states no reason or repeats', { timeout: 1000 }, async (t) => {
  const root = await rootFixture(t);
  const linux = { host: 'mygo', platform: 'linux', reason: 'mygo has no worker on Linux' };
  assert.deepEqual(await releaseTargetProblems(root, [linux, linux, { host: 'gpuikit', platform: 'windows', reason: '' }]), [
    'the withheld application linux mygo is declared twice',
    'the withheld application windows gpuikit names no candidate host',
    'the withheld application windows gpuikit names no candidate platform',
    'the withheld application windows gpuikit states no reason',
    'the release withholds the windows gpuikit application, but no source of packages/host/mygo/src/platform/windows declares a start refusal of gpuikit',
  ]);
});
