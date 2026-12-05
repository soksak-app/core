import { execFileSync } from 'node:child_process';
import { isDeepStrictEqual } from 'node:util';
import { existsSync } from 'node:fs';
import { mkdtemp, readFile, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { applicationExecutables, releaseKey } from './platform/platform.js';
import { hashFile, hashTree } from './candidate-identity.mjs';
import { RELEASE_PACKAGES, releaseFileName } from './pack-release-packages.mjs';

/** The hosts of a candidate in sorted order: each has its applications in the window checks and a release job and a release artifact on each candidate platform where the release does not withhold its application. */
export const CANDIDATE_HOSTS = Object.freeze(['mygo', 'tauriv2', 'wailsv3']);

/**
 * The platforms of the candidate release artifacts (docs/spec/installation.md#application-forms): each names the platform operations
 * of its release keys, the extension of its release file, the application that the release holds, and the command that lists the
 * entries of a release and the command that extracts it into a folder.
 */
export const CANDIDATE_PLATFORMS = Object.freeze([
  Object.freeze({ platform: 'darwin', arch: 'arm64', extension: 'zip', application: 'soksak.app',
    list: (path) => ['unzip', ['-Z1', path]], extract: (path, folder) => ['unzip', ['-q', path, '-d', folder]],
    accepted: (entry) => entry.startsWith('soksak.app/') || entry.startsWith('__MACOSX/') }),
  Object.freeze({ platform: 'linux', arch: 'arm64', extension: 'tar.gz', application: 'soksak',
    list: (path) => ['tar', ['-tzf', path]], extract: (path, folder) => ['tar', ['-xzf', path, '-C', folder]],
    accepted: (entry) => entry === 'soksak/' || entry.startsWith('soksak/') }),
]);

/**
 * The applications that a release withholds, each a candidate host on a candidate platform with the reason: the framework adapter of
 * the host declares a start refusal on that platform, so its application would refuse to start (docs/spec/installation.md#application-forms).
 * `releaseTargetProblems` requires this declaration to equal the start refusals that the platform layers declare.
 */
export const WITHHELD_APPLICATIONS = Object.freeze([
  // The Linux layer of the mygo adapter refuses the start until mygo runs its GTK handlers on a worker (F1798-328-6).
  Object.freeze({ host: 'mygo', platform: 'linux',
    reason: 'the mygo host refuses to start on Linux, since mygo runs its GTK handlers as Go code on the main thread and has no worker' }),
]);

/**
 * The folder of the platform layers of the mygo framework adapter: the layer of a system on which mygo does not run calls
 * `platform.RefuseStart` in a source of its folder `<platform>/` (docs/spec/hosts.md#mygo-on-linux). No other adapter declares a
 * start refusal.
 */
const MYGO_PLATFORM_LAYERS = 'packages/host/mygo/src/platform';
const START_REFUSAL = /^\s*[^/\s].*\bplatform\.RefuseStart\(/m;

/** The candidate platforms on which the mygo adapter declares a start refusal, each with the source that declares it. */
async function startRefusals(root) {
  const refusals = [];
  for (const { platform } of CANDIDATE_PLATFORMS) {
    const folder = join(MYGO_PLATFORM_LAYERS, platform);
    if (!existsSync(join(root, folder))) continue;
    for (const name of (await readdir(join(root, folder))).filter((entry) => entry.endsWith('.go') && !entry.endsWith('_test.go')).sort()) {
      if (START_REFUSAL.test(await readFile(join(root, folder, name), 'utf8'))) refusals.push({ host: 'mygo', platform, file: join(folder, name) });
    }
  }
  return refusals;
}

/**
 * The disagreements of the declaration of withheld applications with itself, with the candidates and with the start refusals of the
 * platform layers: a release publishes an application on every candidate platform except where the adapter of its host refuses to
 * start, so a refusal without a withheld application and a withheld application without a refusal are each a problem.
 */
export async function releaseTargetProblems(root, withheld = WITHHELD_APPLICATIONS) {
  const problems = [];
  const keys = new Set();
  for (const entry of withheld) {
    const key = `${entry.platform} ${entry.host}`;
    if (!CANDIDATE_HOSTS.includes(entry.host)) problems.push(`the withheld application ${key} names no candidate host`);
    if (!CANDIDATE_PLATFORMS.some((target) => target.platform === entry.platform)) problems.push(`the withheld application ${key} names no candidate platform`);
    if (typeof entry.reason !== 'string' || entry.reason === '') problems.push(`the withheld application ${key} states no reason`);
    if (keys.has(key)) problems.push(`the withheld application ${key} is declared twice`);
    keys.add(key);
  }
  const refusals = await startRefusals(root);
  for (const { host, platform, file } of refusals) {
    if (!keys.has(`${platform} ${host}`)) problems.push(`${file} declares a start refusal of ${host} on ${platform}, so the release must withhold the ${platform} ${host} application, which would refuse to start`);
  }
  for (const { host, platform } of withheld) {
    if (!refusals.some((refusal) => refusal.host === host && refusal.platform === platform)) {
      problems.push(`the release withholds the ${platform} ${host} application, but no source of ${MYGO_PLATFORM_LAYERS}/${platform} declares a start refusal of ${host}`);
    }
  }
  return problems;
}

/** The applications that a release publishes: each candidate host on each candidate platform, except the withheld applications. */
export const candidateApplications = (withheld = WITHHELD_APPLICATIONS) => CANDIDATE_PLATFORMS.flatMap((target) => CANDIDATE_HOSTS
  .filter((host) => !withheld.some((entry) => entry.host === host && entry.platform === target.platform)).map((host) => ({ host, target })));

/** Rejects with every problem of `releaseTargetProblems`. */
async function requireReleaseTargets(root) {
  const problems = await releaseTargetProblems(root);
  if (problems.length) throw new Error(`the release targets disagree with the start refusals:\n${problems.join('\n')}`);
}

const sorted = (values) => [...values].sort();
const sameSet = (actual, expected) => Array.isArray(actual) && new Set(actual).size === actual.length
  && isDeepStrictEqual(sorted(actual), sorted(expected));

async function jsonFile(path) { return JSON.parse(await readFile(path, 'utf8')); }

/** The release file of the application of `host` on the candidate platform `target` for `version`. */
const applicationFile = (version, host, target) => `soksak-${version}-${releaseKey(host, target)}.${target.extension}`;

/** The exact published release filenames, one file of each published application and the packages, derived from the candidate's own package declarations. */
export async function candidateAssetNames(root) {
  await requireReleaseTargets(root);
  const manifests = await Promise.all(RELEASE_PACKAGES.map((folder) => jsonFile(join(root, folder, 'package.json'))));
  const version = manifests[0].version;
  if (!/^\d+\.\d+\.\d+$/.test(version) || manifests.some((m) => m.version !== version)) throw new Error('candidate package versions differ');
  return { version, names: [...candidateApplications().map(({ host, target }) => applicationFile(version, host, target)),
    ...manifests.map((m) => releaseFileName(m.name, version))].sort() };
}

/** Hashes the downloaded files and their complete extracted applications; no candidate is rebuilt for publication. */
export async function candidateFiles(root, directory) {
  const { version, names } = await candidateAssetNames(root);
  const actual = (await readdir(directory)).sort();
  if (!sameSet(actual, names)) throw new Error(`candidate release files must be exactly ${names.join(', ')}`);
  const assets = await Promise.all(names.map(async (name) => ({ name, sha256: await hashFile(join(directory, name)) })));
  const bundles = [];
  for (const { host: app, target } of candidateApplications()) {
    const path = join(directory, applicationFile(version, app, target));
    const [list, listArgs] = target.list(path);
    const entries = execFileSync(list, listArgs, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 }).split('\n').filter(Boolean);
    if (!entries.length || entries.some((entry) => entry.startsWith('/') || entry.includes('\\') || entry.split('/').includes('..')
      || !target.accepted(entry))) throw new Error(`${path}: unexpected release member path`);
    const temporary = await mkdtemp(join(tmpdir(), 'soksak-publish-bundle-'));
    try {
      const [extract, extractArgs] = target.extract(path, temporary);
      execFileSync(extract, extractArgs, { stdio: 'pipe' });
      const bundle = join(temporary, target.application);
      bundles.push({ platform: target.platform, app, bundleSha256: await hashTree(bundle),
        executableSha256: await hashFile((await applicationExecutables(bundle, app, target)).application) });
    } finally { await rm(temporary, { recursive: true, force: true }); }
  }
  return { assets, bundles };
}

/**
 * `targets`: the gate of a release requires the withheld applications to equal the start refusals of the platform layers and lists
 * each published application and each withheld one with its reason.
 * `files RELEASE_FILES`: the release job requires the downloaded files of its run to be exactly the release files of the checkout.
 */
async function main(argv) {
  const [command, ...rest] = argv;
  const root = resolve(fileURLToPath(new URL('../', import.meta.url)));
  if (command === 'targets' && !rest.length) {
    await requireReleaseTargets(root);
    const lines = [...candidateApplications().map(({ host, target }) => `publishes ${releaseKey(host, target)}`),
      ...WITHHELD_APPLICATIONS.map(({ host, platform, reason }) => `withholds the ${platform} ${host} application: ${reason}`)];
    process.stdout.write(`${lines.join('\n')}\n`);
    return;
  }
  if (command !== 'files' || rest.length !== 1) throw new Error('usage: candidate-acceptance.mjs targets | files RELEASE_FILES');
  await candidateFiles(root, resolve(rest[0]));
  process.stdout.write('The release files are exactly the release files of the checkout.\n');
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2)).catch((error) => {
  process.stderr.write(`${error.message}\n`);
  process.exitCode = 1;
});
