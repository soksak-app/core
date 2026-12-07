// Packs the packages that a core release publishes beside its application zips into a folder (docs/operations/examples.md#release):
//   node scripts/pack-release-packages.mjs <destination>
// `pnpm pack` turns a `workspace:` dependency into the version of the named package, which no registry serves. A published
// package therefore holds every package of this workspace that it depends on inside its own release file: the dependency is a
// `bundleDependencies` entry and the release file holds `node_modules/<name>` with the files of the release file of that package,
// so a plugin repository installs it without core and with the default settings of pnpm, which refuses a dependency of a
// dependency that a URL names (`blockExoticSubdeps`). A dependency that the source manifest names by an address, such as the
// prebuilt release file of a fork, is held the same way: the release file holds its installed copy at `node_modules/<name>`.
import { execFileSync } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, renameSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { create, extract, list } from 'tar';
import { temporaryFolder } from './temporary-folder.mjs';
import { nodeProgramCommand } from '@soksak/window-check/platform/platform.mjs';

// The release files are read and written through the tar library, not the tar program: a shell can put another tar first in PATH,
// such as GNU tar in Git Bash on Windows, which reads a path with a drive letter as a remote host (docs/spec/verification.md#release-files).

/**
 * Writes the gzip tar file `file` of the folder `package` under `folder` by the rule of `tar -czf <file> -C <folder> package`: each
 * folder before its contents in the order that the file system lists them, and each entry with the permission bits and the modification
 * time, to the second, of the file system. The library visits the entries of all folders of one depth before the next depth, so the
 * folder is listed here depth first and the library adds each path without descending into a folder.
 */
export function writeReleaseFile(folder, file) {
  const paths = [];
  const visit = (path) => {
    paths.push(path);
    if (lstatSync(join(folder, path)).isDirectory()) for (const name of readdirSync(join(folder, path))) visit(`${path}/${name}`);
  };
  visit('package');
  create({ gzip: true, file, cwd: folder, sync: true, noDirRecurse: true }, paths);
}

/** Extracts the gzip tar file `file` into the existing folder `folder`. */
export function extractReleaseFile(file, folder) {
  extract({ file, cwd: folder, sync: true });
}

/** The paths of the entries of the gzip tar file `file` in their order, as `tar -tzf` lists them, without reading their bytes. */
export function archivePaths(file) {
  const paths = [];
  list({ file, sync: true, onReadEntry: (entry) => paths.push(entry.path) });
  return paths;
}

/** The entries of the gzip tar file `file` in their order: the path, the type, the permission bits, the modification time and, for a file, its bytes. */
export function archiveEntries(file) {
  const entries = [];
  list({ file, sync: true, onReadEntry: (entry) => {
    const chunks = [];
    entry.on('data', (chunk) => chunks.push(chunk));
    entry.on('end', () => entries.push({ path: entry.path, type: entry.type, mode: entry.mode, mtime: entry.mtime, data: Buffer.concat(chunks) }));
  } });
  return entries;
}

/** The folders of the packages that a core release publishes, in the order they are packed. */
export const RELEASE_PACKAGES = Object.freeze([
  'packages/plugin-api',
  'packages/process-identity',
  'packages/client',
  'packages/log-contract',
  'packages/window-check',
]);

// A consumer installs `dependencies` and never the `devDependencies` of a dependency, so only these fields can name a workspace package that the release file must hold.
const DEPENDENCY_FIELDS = ['dependencies', 'optionalDependencies', 'peerDependencies'];

/** The release file of the package `name` at `version`, as `pnpm pack` names it. */
export function releaseFileName(name, version) {
  return `${name.replace(/^@/, '').replace('/', '-')}-${version}.tgz`;
}

/**
 * The manifest that the release publishes: the packed manifest with each dependency that the source manifest declares as
 * `workspace:` listed in `bundleDependencies`, which the release file holds. A `workspace:` dependency on a package that the
 * release does not publish is an error, because no release file holds it, and so is one in `optionalDependencies` or
 * `peerDependencies`, which a bundled copy does not serve. A `devDependencies` entry is not installed by a consumer and stays.
 * A dependency named by an address (`https:`) is held too: `installed` maps its name to the manifest of its installed copy, whose
 * version the published manifest names, and an address dependency without an installed copy, or outside `dependencies`, is an error.
 */
export function releaseManifest(packed, source, published, installed = new Map()) {
  // `published` maps the name of each published package to its source manifest.
  const manifest = structuredClone(packed);
  const bundled = [];
  const addressed = [];
  for (const field of DEPENDENCY_FIELDS) {
    for (const [name, range] of Object.entries(source[field] ?? {})) {
      if (/^https?:/.test(range)) {
        if (field !== 'dependencies') throw new Error(`${source.name}: ${field} ${name} names an address, which the release file cannot hold outside dependencies`);
        if (!installed.has(name)) throw new Error(`${source.name}: dependencies ${name} names the address ${range}, and no installed copy of it is given`);
        addressed.push(name);
        continue;
      }
      if (!range.startsWith('workspace:')) continue;
      if (!published.has(name)) throw new Error(`${source.name}: ${field} ${name} is a workspace package that the release does not publish`);
      if (field !== 'dependencies') throw new Error(`${source.name}: ${field} ${name} is a workspace package that the release file cannot hold outside dependencies`);
      bundled.push(name);
    }
  }
  for (const name of addressed) manifest.dependencies[name] = installed.get(name).version;
  if (bundled.length + addressed.length > 0) manifest.bundleDependencies = [...bundled, ...addressed];
  // pnpm installs no dependency of a bundled package, so the registry dependencies of each held package become dependencies of this one.
  const heldManifest = (name) => (bundled.includes(name) ? published.get(name) : installed.get(name));
  for (const name of [...bundled, ...addressed]) {
    for (const [dependency, range] of Object.entries(heldManifest(name).dependencies ?? {})) {
      if (range.startsWith('workspace:')) continue;
      if (manifest.dependencies[dependency] !== undefined && manifest.dependencies[dependency] !== range) {
        throw new Error(`${source.name}: dependencies ${dependency} is ${manifest.dependencies[dependency]} and ${range} in ${name}`);
      }
      manifest.dependencies[dependency] = range;
    }
  }
  return manifest;
}

function readJson(path) { return JSON.parse(readFileSync(path, 'utf8')); }

/** Puts the files of the release file of the package `name`, packed into `destination` before this one, at `node_modules/<name>` of the package in `work`. */
function holdDependency(destination, work, name, version) {
  const target = join(work, 'package', 'node_modules', name);
  const extracted = join(work, `held-${name.replace('/', '-')}`);
  mkdirSync(extracted, { recursive: true });
  const file = join(destination, releaseFileName(name, version));
  if (!existsSync(file)) throw new Error(`${file}: the release file of ${name} is not packed before the package that holds it`);
  extractReleaseFile(file, extracted);
  mkdirSync(dirname(target), { recursive: true });
  renameSync(join(extracted, 'package'), target);
}

/** The manifests of the installed copies of the dependencies that the manifest `source` of the package in `folder` names by an address. */
export function installedAddressed(root, folder, source) {
  const installed = new Map();
  for (const [name, range] of Object.entries(source.dependencies ?? {})) {
    if (!/^https?:/.test(range)) continue;
    const path = join(root, folder, 'node_modules', name, 'package.json');
    if (!existsSync(path)) throw new Error(`${path}: ${source.name} names ${name} by the address ${range}, which is not installed`);
    installed.set(name, readJson(path));
  }
  return installed;
}

/**
 * The folders of the release package in `folder` and of the release packages that its `workspace:` dependencies name, transitively,
 * in the order of `RELEASE_PACKAGES`: the packages whose release files a consumer of that package needs.
 */
export function releaseClosure(root, folder) {
  const manifests = new Map(RELEASE_PACKAGES.map((entry) => [entry, readJson(join(root, entry, 'package.json'))]));
  const folderOf = new Map([...manifests].map(([entry, manifest]) => [manifest.name, entry]));
  if (!manifests.has(folder)) throw new Error(`${folder}: not a package that the release publishes`);
  const needed = new Set();
  const visit = (entry) => {
    if (needed.has(entry)) return;
    needed.add(entry);
    for (const [name, range] of Object.entries(manifests.get(entry).dependencies ?? {})) {
      if (range.startsWith('workspace:')) visit(folderOf.get(name));
    }
  };
  visit(folder);
  return RELEASE_PACKAGES.filter((entry) => needed.has(entry));
}

/** Packs each folder of `folders` into `destination` and returns the paths of the release files. */
export function packReleasePackages({ root, destination, folders = RELEASE_PACKAGES }) {
  const published = new Map(RELEASE_PACKAGES.map((folder) => readJson(join(root, folder, 'package.json'))).map((manifest) => [manifest.name, manifest]));
  mkdirSync(destination, { recursive: true });
  const files = [];
  for (const folder of folders) {
    const source = readJson(join(root, folder, 'package.json'));
    const name = releaseFileName(source.name, source.version);
    const work = temporaryFolder('soksak-release-pack-');
    try {
      const pnpm = nodeProgramCommand('pnpm', ['-C', join(root, folder), 'pack', '--pack-destination', work.path]);
      execFileSync(pnpm.file, pnpm.args, { stdio: ['ignore', 'ignore', 'inherit'] });
      const packed = join(work.path, name);
      extractReleaseFile(packed, work.path);
      const manifestPath = join(work.path, 'package', 'package.json');
      const before = readJson(manifestPath);
      const installed = installedAddressed(root, folder, source);
      const after = releaseManifest(before, source, published, installed);
      if (JSON.stringify(after) === JSON.stringify(before)) {
        copyFileSync(packed, join(destination, name));
      } else {
        writeFileSync(manifestPath, `${JSON.stringify(after, null, 2)}\n`);
        for (const dependency of after.bundleDependencies) {
          if (installed.has(dependency)) {
            cpSync(realpathSync(join(root, folder, 'node_modules', dependency)), join(work.path, 'package', 'node_modules', dependency), { recursive: true });
          } else {
            holdDependency(destination, work.path, dependency, source.version);
          }
        }
        // `pnpm pack` refuses `bundleDependencies` with the isolated linker of this workspace (ERR_PNPM_BUNDLED_DEPENDENCIES_WITHOUT_HOISTED),
        // so the release file is the tar file of the folder that `pnpm pack` packed, with the held packages added.
        writeReleaseFile(work.path, join(destination, name));
      }
      files.push(join(destination, name));
    } finally {
      work.remove();
    }
  }
  return files;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const destination = process.argv[2];
  if (!destination || process.argv.length !== 3) {
    process.stderr.write('usage: node scripts/pack-release-packages.mjs <destination>\n');
    process.exit(2);
  }
  const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
  for (const file of packReleasePackages({ root, destination: resolve(destination) })) process.stdout.write(`${file}\n`);
}
