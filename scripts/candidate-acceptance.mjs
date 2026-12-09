import { execFileSync } from 'node:child_process';
import { isDeepStrictEqual } from 'node:util';
import { mkdtemp, readFile, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { applicationExecutables, releaseKey } from './platform/platform.js';
import { hashFile, hashTree } from './candidate-identity.mjs';
import { archivePaths, extractReleaseFile, RELEASE_PACKAGES, releaseFileName } from './pack-release-packages.mjs';
import { isProgram } from "./program.mjs";

/**
 * The platforms of the candidate release artifacts (docs/spec/installation.md#application-forms): each names the platform operations
 * of its release keys, the hosts whose applications the release holds on it in sorted order, each with a release job and its
 * applications in the window checks, the extension of its release file, the application that the release holds, the function that lists the
 * entries of a release and the function that extracts it into a folder. A zip file is read with unzip, and a gzip tar file through the tar
 * library (docs/spec/verification.md#release-files). The gpuikit application is released on macOS, where its window checks pass;
 * its Linux run is F1798-1-25.
 */
export const CANDIDATE_PLATFORMS = Object.freeze([
  Object.freeze({ platform: 'darwin', arch: 'arm64', hosts: Object.freeze(['gpuikit', 'mygo', 'tauriv2', 'wailsv3']), extension: 'zip', application: 'soksak.app',
    list: (path) => execFileSync('unzip', ['-Z1', path], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 }).split('\n').filter(Boolean),
    extract: (path, folder) => { execFileSync('unzip', ['-q', path, '-d', folder], { stdio: 'pipe' }); },
    accepted: (entry) => entry.startsWith('soksak.app/') || entry.startsWith('__MACOSX/') }),
  Object.freeze({ platform: 'linux', arch: 'arm64', hosts: Object.freeze(['mygo', 'tauriv2', 'wailsv3']), extension: 'tar.gz', application: 'soksak',
    list: archivePaths, extract: extractReleaseFile,
    accepted: (entry) => entry === 'soksak/' || entry.startsWith('soksak/') }),
]);

const sorted = (values) => [...values].sort();
const sameSet = (actual, expected) => Array.isArray(actual) && new Set(actual).size === actual.length
  && isDeepStrictEqual(sorted(actual), sorted(expected));

async function jsonFile(path) { return JSON.parse(await readFile(path, 'utf8')); }

/** The release file of the application of `host` on the candidate platform `target` for `version`. */
const applicationFile = (version, host, target) => `soksak-${version}-${releaseKey(host, target)}.${target.extension}`;

/** The exact published release filenames, one application of each host of each candidate platform and the packages, derived from the candidate's own package declarations. */
export async function candidateAssetNames(root) {
  const manifests = await Promise.all(RELEASE_PACKAGES.map((folder) => jsonFile(join(root, folder, 'package.json'))));
  const version = manifests[0].version;
  if (!/^\d+\.\d+\.\d+$/.test(version) || manifests.some((m) => m.version !== version)) throw new Error('candidate package versions differ');
  return { version, names: [...CANDIDATE_PLATFORMS.flatMap((target) => target.hosts.map((host) => applicationFile(version, host, target))),
    ...manifests.map((m) => releaseFileName(m.name, version))].sort() };
}

/** Hashes the downloaded files and their complete extracted applications; no candidate is rebuilt for publication. */
export async function candidateFiles(root, directory) {
  const { version, names } = await candidateAssetNames(root);
  const actual = (await readdir(directory)).sort();
  if (!sameSet(actual, names)) throw new Error(`candidate release files must be exactly ${names.join(', ')}`);
  const assets = await Promise.all(names.map(async (name) => ({ name, sha256: await hashFile(join(directory, name)) })));
  const bundles = [];
  for (const target of CANDIDATE_PLATFORMS) {
    for (const app of target.hosts) {
      const path = join(directory, applicationFile(version, app, target));
      const entries = target.list(path);
      if (!entries.length || entries.some((entry) => entry.startsWith('/') || entry.includes('\\') || entry.split('/').includes('..')
        || !target.accepted(entry))) throw new Error(`${path}: unexpected release member path`);
      const temporary = await mkdtemp(join(tmpdir(), 'soksak-publish-bundle-'));
      try {
        target.extract(path, temporary);
        const bundle = join(temporary, target.application);
        bundles.push({ platform: target.platform, app, bundleSha256: await hashTree(bundle),
          executableSha256: await hashFile((await applicationExecutables(bundle, app, target)).application) });
      } finally { await rm(temporary, { recursive: true, force: true }); }
    }
  }
  return { assets, bundles };
}

/** `files RELEASE_FILES`: the release job requires the downloaded files of its run to be exactly the release files of the checkout. */
async function main(argv) {
  const [command, directory, ...rest] = argv;
  if (command !== 'files' || !directory || rest.length) throw new Error('usage: candidate-acceptance.mjs files RELEASE_FILES');
  const root = resolve(fileURLToPath(new URL('../', import.meta.url)));
  await candidateFiles(root, resolve(directory));
  process.stdout.write('The release files are exactly the release files of the checkout.\n');
}

if (isProgram(import.meta.url)) main(process.argv.slice(2)).catch((error) => {
  process.stderr.write(`${error.message}\n`);
  process.exitCode = 1;
});
