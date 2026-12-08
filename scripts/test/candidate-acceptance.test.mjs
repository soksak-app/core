import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createWriteStream } from 'node:fs';
import { chmod, cp, mkdir, mkdtemp, readdir, rm, stat, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { create } from 'tar';
import yazl from 'yazl';
import { hashTree } from '../candidate-identity.mjs';
import { candidateAssetNames, candidateFiles } from '../candidate-acceptance.mjs';

const BUNDLES = fileURLToPath(new URL('./fixtures/candidate-bundles/', import.meta.url));

/**
 * Writes the zip file `file` of the folder `name` under `folder` as `zip -r <file> <name>` in `folder` writes it: each folder before its
 * contents, with the permission bits of the file system. The zip is written through the yazl library, because Windows has no zip program.
 */
async function writeZip(folder, name, file) {
  const zip = new yazl.ZipFile();
  const add = async (path) => {
    const full = join(folder, path);
    if ((await stat(full)).isDirectory()) {
      zip.addEmptyDirectory(path);
      for (const entry of await readdir(full)) await add(`${path}/${entry}`);
    } else {
      zip.addFile(full, path);
    }
  };
  await add(name);
  zip.end();
  await new Promise((resolve, reject) => zip.outputStream.pipe(createWriteStream(file)).on('close', resolve).on('error', reject));
}

async function rootFixture(t) {
  const root = await mkdtemp(join(tmpdir(), 'soksak-acceptance-files-'));
  t.after(() => rm(root, { recursive: true, force: true }));
  for (const [path, name] of [['packages/plugin-api', '@soksak/plugin-api'], ['packages/process-identity', '@soksak/native-process-identity-darwin'],
    ['packages/client', '@soksak/client'], ['packages/log-contract', '@soksak/log-contract'], ['packages/window-check', '@soksak/window-check']]) {
    await mkdir(join(root, path), { recursive: true });
    await writeFile(join(root, path, 'package.json'), JSON.stringify({ name, version: '0.0.39' }));
  }
  return root;
}

// The release files of a run: the zip of each candidate host bundle of macOS, gpuikit among them, the gzip tar of each candidate host
// folder of Linux and the release file of each package, with the tree hash of each application.
async function releaseFiles(t) {
  const root = await rootFixture(t);
  const files = join(root, 'files');
  await mkdir(files);
  const { names } = await candidateAssetNames(root);
  const expected = [];
  for (const host of ['gpuikit', 'mygo', 'tauriv2', 'wailsv3']) {
    const folder = join(root, 'darwin', host);
    const bundle = join(folder, 'soksak.app');
    await cp(join(BUNDLES, host, 'Contents'), join(bundle, 'Contents'), { recursive: true });
    await chmod(join(bundle, 'Contents/MacOS', `sok-${host}`), 0o755);
    expected.push(['darwin', host, await hashTree(bundle)]);
    await writeZip(folder, 'soksak.app', join(files, `soksak-0.0.39-darwin-arm64-${host}.zip`));
  }
  for (const host of ['mygo', 'tauriv2', 'wailsv3']) {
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
    create({ gzip: true, file: join(files, `soksak-0.0.39-linux-arm64-${host}.tar.gz`), cwd: parent, sync: true }, ['soksak']);
  }
  for (const name of names.filter((name) => name.endsWith('.tgz'))) await writeFile(join(files, name), 'packed release bytes');
  assert.deepEqual(names.filter((name) => name.endsWith('.tgz')), ['soksak-client-0.0.39.tgz', 'soksak-log-contract-0.0.39.tgz',
    'soksak-native-process-identity-darwin-0.0.39.tgz', 'soksak-plugin-api-0.0.39.tgz', 'soksak-window-check-0.0.39.tgz']);
  return { root, files, expected };
}

test('candidate publication hashes the exact downloaded files and complete bundle contents', { timeout: 10000 }, async (t) => {
  const { root, files, expected } = await releaseFiles(t);
  const observed = await candidateFiles(root, files);
  assert.equal(observed.assets.length, 12);
  assert.deepEqual(observed.bundles.map((b) => [b.platform, b.app, b.bundleSha256]), expected);
});

test('candidate publication refuses a Linux release whose entries leave the application folder', { timeout: 10000 }, async (t) => {
  const { root, files } = await releaseFiles(t);
  const other = join(root, 'other');
  await mkdir(join(other, 'elsewhere'), { recursive: true });
  await writeFile(join(other, 'elsewhere', 'file'), 'outside');
  const release = join(files, 'soksak-0.0.39-linux-arm64-mygo.tar.gz');
  create({ gzip: true, file: release, cwd: other, sync: true }, ['elsewhere']);
  // The message is compared as text: a Windows path holds backslashes, which a regular expression reads as escapes.
  await assert.rejects(() => candidateFiles(root, files), { message: `${release}: unexpected release member path` });
});

test('candidate publication refuses a release file set with an extra or a missing file', { timeout: 10000 }, async (t) => {
  const { root, files } = await releaseFiles(t);
  await writeFile(join(files, 'unaccepted.txt'), 'extra');
  await assert.rejects(() => candidateFiles(root, files), /must be exactly/);
  await rm(join(files, 'unaccepted.txt'));
  await rm(join(files, 'soksak-plugin-api-0.0.39.tgz'));
  await assert.rejects(() => candidateFiles(root, files), /must be exactly/);
});
