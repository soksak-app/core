// The audit of the build environment, which `make check-tools` runs before an install or a build on every system. It runs with Node
// alone, before the dependencies of the workspace are installed, and prints
// `BUILD_ENVIRONMENT_READY node=<version> pnpm=<version> runtime=<system>/<processor> lockSHA256=<hash>`, or exits with 78 and
// BUILD_DECLARATION_INVALID for a declaration of the repository that is not valid or TOOLCHAIN_MISMATCH for a toolchain that does not
// match it.
//
// Each fact has one owner. .node-version holds the Node version that CI installs, the packageManager field holds the pnpm version
// that CI installs, and pnpm-lock.yaml holds the dependencies. A build needs the major version of each tool, so only the major
// version is compared. engines.node of package.json sets the range that a consumer must satisfy, which is a different fact, and pnpm
// enforces it at install time.
//
//   node scripts/check-tools.mjs
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { currentSystem, hostArchitecture, nodeProgramCommand } from './platform/platform.js';

const ROOT = fileURLToPath(new URL('../', import.meta.url));
const SUPPORTED_SYSTEMS = new Set(['darwin', 'linux', 'win32']);

/** Ends the audit with exit status 78 and `message` on standard error. */
function stop(message) {
  process.stderr.write(`${message}\n`);
  process.exit(78);
}

/** The one line of .node-version that holds text, or undefined when the file is missing or holds another number of such lines. */
function declaredNode() {
  const file = join(ROOT, '.node-version');
  if (!existsSync(file)) return undefined;
  const lines = readFileSync(file, 'utf8').split(/\r?\n/).filter((line) => line.trim() !== '');
  return lines.length === 1 ? lines[0] : undefined;
}

/** The pnpm version that the packageManager field of package.json names, or undefined when it names no pnpm version. */
function declaredPnpm() {
  let manifest;
  try {
    manifest = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8'));
  } catch {
    return undefined;
  }
  const field = manifest.packageManager;
  if (typeof field !== 'string' || !field.startsWith('pnpm@') || field.length === 'pnpm@'.length) return undefined;
  return field.slice('pnpm@'.length);
}

/** The version that the pnpm of PATH reports, or undefined when no pnpm runs. */
async function installedPnpm() {
  try {
    const { file, args } = await nodeProgramCommand('pnpm', ['--version']);
    return execFileSync(file, args, { cwd: ROOT, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim() || undefined;
  } catch {
    return undefined;
  }
}

const major = (version) => version.replace(/^v/, '').split('.')[0];

async function main() {
  if (process.argv.length > 2) stop('BUILD_DECLARATION_INVALID: usage: check-tools.mjs');
  const nodeExpected = declaredNode();
  const pnpmExpected = declaredPnpm();
  if (nodeExpected === undefined) stop('BUILD_DECLARATION_INVALID: .node-version must hold one Node version');
  if (pnpmExpected === undefined) stop('BUILD_DECLARATION_INVALID: package.json packageManager must name one pnpm version');
  if (!existsSync(join(ROOT, 'pnpm-lock.yaml'))) stop('BUILD_DECLARATION_INVALID: pnpm-lock.yaml is missing');
  // The computer: its system, which is the system that Node runs on, and its processor, which a Node translated for another processor
  // does not report.
  const system = currentSystem();
  const architecture = SUPPORTED_SYSTEMS.has(system) ? await hostArchitecture() : null;
  if (architecture === null) stop('TOOLCHAIN_MISMATCH: unsupported host');
  // Fault injection point checkToolsVersions: SOKSAK_FAULT_NODE_VERSION and SOKSAK_FAULT_PNPM_VERSION replace the versions that node and
  // pnpm --version report, so a test reaches the version comparison for a version that the installed tools do not have.
  const nodeActual = process.env.SOKSAK_FAULT_NODE_VERSION || process.version;
  const pnpmActual = process.env.SOKSAK_FAULT_PNPM_VERSION || await installedPnpm();
  const nodeMajor = major(nodeActual);
  if (nodeMajor !== major(nodeExpected) || process.arch !== architecture || pnpmActual === undefined || major(pnpmActual) !== major(pnpmExpected)) {
    stop(`TOOLCHAIN_MISMATCH: expected node=v${major(nodeExpected)}.x pnpm=${major(pnpmExpected)}.x runtime=${system}/${architecture}; `
      + `actual node=${nodeActual} pnpm=${pnpmActual ?? 'missing'} runtime=${system}/${process.arch}`);
  }
  const lock = createHash('sha256').update(readFileSync(join(ROOT, 'pnpm-lock.yaml'))).digest('hex');
  process.stdout.write(`BUILD_ENVIRONMENT_READY node=${nodeActual} pnpm=${pnpmActual} runtime=${system}/${process.arch} lockSHA256=${lock}\n`);
}

await main();
