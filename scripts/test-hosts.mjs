// Checks that the hosts (Wails, Tauri, mygo and gpuikit) run the contract cases of the host specification at the same level.
//
// The contract cases are defined by the "Contract cases" table of docs/spec/host-contract.md. The test function of each host declares the case it runs with the line
// `// contract: <id>[, <id>]` right above it. The dynamic check runs the tests of each host in the default, diagnostics and development
// configurations and judges from the results whether the declared tests ran and passed. The static check lists the declared tests from the
// sources without building or running anything. Neither check uses file names or counts to infer coverage.
import { parseArgs } from 'node:util';
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, realpathSync } from 'node:fs';
import { isAbsolute, join, posix, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse as parseToml } from 'smol-toml';
import { cpus } from 'node:os';
import { tableCells } from './markdown-table.mjs';
import { auditStatus, discoverGo, discoverRust, runGoPackageChecks } from './test-discovery.mjs';
import { runTests } from './test-runner.mjs';
import { temporaryFolder } from './temporary-folder.mjs';
import { currentSystem } from './platform/platform.js';

const ROOT = fileURLToPath(new URL('../', import.meta.url));
const SPEC = 'docs/spec/host-contract.md';
const HOSTS = ['wailsv3', 'tauriv2', 'mygo', 'gpuikit'];
// The platforms of a scope, named as the folders platform/<os>/ of the sources.
const PLATFORMS = ['darwin', 'linux', 'windows'];
// The platform of this check, named as a platform of a scope.
const CURRENT_PLATFORM = { darwin: 'darwin', linux: 'linux', win32: 'windows' }[currentSystem()];
// Both Go hosts run the Go language host library, the Go sok and the Go file watch library, so a test of those sources may declare a
// case of either host.
const GO_HOSTS = ['wailsv3', 'mygo'];
const GO_LANGUAGE_OWNER = /^packages\/(host\/go|sok\/go|watch\/go)(\/|$)/;
// Both Rust hosts run the Rust language host library, the Rust sok and the Rust file watch library, so a test of those sources may
// declare a case of either host.
const RUST_HOSTS = ['tauriv2', 'gpuikit'];
const RUST_LANGUAGE_OWNER = /^packages\/(host\/rust|sok\/rust|watch\/rust)(\/|$)/;
const CASE_ID = /^[a-z][a-z0-9-]*(\.[a-z0-9][a-z0-9-]*)+$/;

/**
 * The hosts whose runs hold the tests of the package root: the hosts of the language of a language host library or of a `sok` of
 * one language, and the host of its name for a framework adapter or an application. A root of no host fails.
 */
export function hostsOfPackage(root) {
  if (GO_LANGUAGE_OWNER.test(root)) return GO_HOSTS;
  if (RUST_LANGUAGE_OWNER.test(root)) return RUST_HOSTS;
  const name = root.split('/').at(-1);
  if (!HOSTS.includes(name)) throw new Error(`${root} is the package of no host`);
  return [name];
}
// The host-call tests of the native workbench of a host. A window of the mygo host, and a window of the gpuikit host on Linux, has no
// main page: its workbench calls the handlers of the language host library through its host-call table, which is then the entrance of
// the host calls of the host, so the tests of that table declare the contract cases of that entrance for the host. A test of these files
// that declares no case tests the table alone and is no contract test; the other tests of a workbench declare the workbench cases,
// which this check does not read. `folder` holds the files, `file` selects them, and the gpuikit workbench serves its host on Linux
// only, because a gpuikit window on macOS holds a main page whose bindings are the entrance (docs/spec/host-contract.md#check).
export const WORKBENCH_HOST_CALL_TESTS = Object.freeze({
  mygo: { language: 'go', folder: 'packages/workbench-mygo/src', file: /^packages\/workbench-mygo\/src\/host_calls(?:_[a-z0-9_]+)?_test\.go$/ },
  gpuikit: { language: 'rust', folder: 'packages/workbench-gpuikit/tests', file: /^packages\/workbench-gpuikit\/tests\/(?:host_calls|view_exposure)_test\.rs$/ },
});

/** The workbench host-call tests of WORKBENCH_HOST_CALL_TESTS that hold `file`, or undefined for another file. */
function workbenchHostCallsOf(file) {
  return Object.values(WORKBENCH_HOST_CALL_TESTS).find(({ file: pattern }) => pattern.test(file));
}

/** The contract tests of the parsed declarations of `file`: in a workbench host-call test file, only the tests that declare a case. */
function contractTestsOf(file, parsed) {
  if (workbenchHostCallsOf(file) === undefined) return parsed;
  // A workbench host-call test may also declare a case of the workbench cases, which the test inventory check reads, not this audit.
  return { ...parsed, tests: parsed.tests.filter((test) => test.cases.length > 0).map((test) => ({ ...test, workbench: true })) };
}

/** The files of the workbench host-call tests of `host` under `root`, as paths from the root of the repository. */
function workbenchHostCallFiles(host, root) {
  const { folder, file, language } = WORKBENCH_HOST_CALL_TESTS[host];
  return sources(folder, language === 'go' ? '.go' : '.rs', root).filter((path) => file.test(path));
}

/** The names of the test functions of the workbench host-call tests of `host` under `root` that declare a contract case. */
export function workbenchContractTestNames(host, root = ROOT) {
  const { language } = WORKBENCH_HOST_CALL_TESTS[host];
  return new Set(workbenchHostCallFiles(host, root).flatMap((file) => contractTestsOf(file, parseDeclarations(readFileSync(join(root, file), 'utf8'), language, file)).tests.map((test) => test.name)));
}

/**
 * Reads the case ID, behavior, and scope from the "Contract cases" table of the specification. The scope is `all`, or
 * `<host>[, <host>] only: <reason>`, which names each host of the case and the reason that the other hosts do not have it. A
 * platform part `on <platform>[, <platform>]` after `all` or `only` names the platforms of the case, with the reason that the other
 * platforms do not have it; a scope without it covers every platform.
 */
export function parseContractCases(markdown) {
  const start = markdown.indexOf('\n## Contract cases\n');
  if (start < 0) throw new Error(`${SPEC} has no "Contract cases" section`);
  const next = markdown.indexOf('\n## ', start + 1);
  const section = markdown.slice(start, next < 0 ? undefined : next);
  const cases = new Map();
  for (const line of section.split('\n')) {
    if (!line.startsWith('|')) continue;
    const [first, ...cells] = tableCells(line);
    const id = /^`([^`]+)`$/.exec(first)?.[1];
    if (id === undefined) continue;
    if (!CASE_ID.test(id)) throw new Error(`contract case id ${id} is not a lowercase dotted identifier`);
    if (cases.has(id)) throw new Error(`contract case ${id} is defined twice`);
    const [behavior, scope] = cells;
    if (!behavior) throw new Error(`contract case ${id} has no behavior`);
    cases.set(id, { behavior, ...scopeParts(id, scope), e2e: e2eScope(scope) });
  }
  if (cases.size === 0) throw new Error(`${SPEC} defines no contract cases`);
  return cases;
}

/** The window check file of a scope `e2e only: <path>`, or null for another scope. */
function e2eScope(scope) {
  return /^e2e only: (\S+?\.mjs)(: .*)?$/.exec(scope ?? '')?.[1] ?? null;
}

/** Returns the hosts and the platforms of the scope of case id. */
function scopeParts(id, scope) {
  if (scope === 'all') return { hosts: HOSTS, platforms: PLATFORMS };
  if (e2eScope(scope)) return { hosts: [], platforms: PLATFORMS };
  const parts = scope?.match(/^(all|([a-z0-9]+(?:,\s*[a-z0-9]+)*) only)(?: on ([a-z0-9]+(?:,\s*[a-z0-9]+)*))?(:\s*\S.*)?$/);
  if (!parts || (parts[1] === 'all' && parts[3] === undefined)) {
    throw new Error(`contract case ${id} has scope "${scope}"; use "all" or "<host>[, <host>] only: <reason>", and "on <platform>[, <platform>]" after "all" or "only" to name its platforms`);
  }
  if (!parts[4]) throw new Error(`contract case ${id} limits its scope without a reason`);
  const hosts = parts[2] === undefined ? HOSTS : namesOf(id, parts[2], HOSTS, 'host');
  const platforms = parts[3] === undefined ? PLATFORMS : namesOf(id, parts[3], PLATFORMS, 'platform');
  return { hosts, platforms };
}

/** The names of a comma-separated list of a scope, each one of `known` and none twice. */
function namesOf(id, list, known, kind) {
  const names = list.split(/,\s*/);
  for (const name of names) if (!known.includes(name)) throw new Error(`contract case ${id} names unknown ${kind} ${name}`);
  if (new Set(names).size !== names.length) throw new Error(`contract case ${id} names a ${kind} twice`);
  return names;
}

/**
 * The platforms that each folder `platform/<name>/` names. `unix` is a bundle of darwin and linux: in this repository it means those
 * two systems, though the Go build tag `unix` also admits systems such as freebsd, which this repository does not build (F1998).
 */
const PLATFORM_FOLDERS = { darwin: ['darwin'], linux: ['linux'], windows: ['windows'], unix: ['darwin', 'linux'] };

/**
 * The platforms of a source in a folder `platform/<name>/`, or null for a source that runs on every platform. A folder whose name
 * names no platform fails, because no run would count its tests.
 */
function platformsOfFile(file) {
  const name = /(?:^|\/)platform\/([^/]+)\//.exec(file)?.[1] ?? null;
  if (name === null) return null;
  if (!Object.hasOwn(PLATFORM_FOLDERS, name)) throw new Error(`${file} is in the folder platform/${name}/, which names no platform of ${Object.keys(PLATFORM_FOLDERS).join(', ')}`);
  return PLATFORM_FOLDERS[name];
}

/**
 * The failures of the sources `files` whose path relative to a folder `platform/unix/` is also a path relative to `platform/darwin/`
 * or `platform/linux/` of the same parent: the file of platform/unix/ already runs there, so the two would both count (F1998).
 */
export function platformFolderErrors(files) {
  const known = new Set(files);
  const errors = [];
  for (const file of files) {
    const match = /^(.*(?:^|\/)platform\/)unix\/(.+)$/.exec(file);
    if (match === null) continue;
    for (const system of PLATFORM_FOLDERS.unix) {
      const other = `${match[1]}${system}/${match[2]}`;
      if (known.has(other)) errors.push(`${file} and ${other} have the same path; platform/unix/ already runs on ${system}`);
    }
  }
  return errors;
}

/**
 * The platforms of a Go test file whose build constraint names only systems, `//go:build darwin || linux`, in the order of PLATFORMS,
 * or null for a file without such a constraint. The name `unix` stands for darwin and linux, as the folder platform/unix/ does. A
 * constraint of another form, with tags or negations, is not evaluated.
 */
export function goBuildPlatforms(source) {
  const line = source.split('\n').find((text) => text.startsWith('//go:build '));
  if (line === undefined) return null;
  const names = line.slice('//go:build '.length).split('||').map((name) => name.trim());
  if (!names.every((name) => Object.hasOwn(PLATFORM_FOLDERS, name))) return null;
  return PLATFORMS.filter((platform) => names.some((name) => PLATFORM_FOLDERS[name].includes(platform)));
}

/** A cfg that admits a test build on every platform of the declaring file: `test`, or `any(...)` that lists `test`. */
const TEST_CFG = /^#\[cfg\((?:test|any\((?:[^()]*,\s*)?test(?:\s*,[^()]*)?\))\)\]$/;

/**
 * The platforms that compile each Rust source for its tests. The static check reads every source without its cfg, so it derives
 * them: a file in a folder `platform/<os>/` compiles on the platforms of `<os>` (platformsOfFile), and another file on every platform. A module that a file declares
 * with a `#[path]` attribute and without a cfg, or with a cfg that admits a test build (TEST_CFG), compiles in the tests on every
 * platform of each declaring file, such as `#[cfg(any(windows, test))] #[path = "windows/show.rs"] mod show;`. A Rust cfg of another
 * form is not evaluated: its module keeps the platform of its folder.
 * sourceFiles: [{ file, source }] with paths from the root of the repository. Returns a Map of each file to its platforms.
 */
export function rustFilePlatforms(sourceFiles) {
  const parents = new Map();
  for (const { file, source } of sourceFiles) {
    let attributes = [];
    for (const line of source.split('\n')) {
      const text = line.trim();
      if (text.startsWith('#[')) {
        attributes.push(text);
        continue;
      }
      if (text === '' || text.startsWith('//')) continue;
      const path = attributes.map((attribute) => /^#\[path\s*=\s*"([^"]+)"\]$/.exec(attribute)?.[1]).find((item) => item !== undefined);
      if (path !== undefined && /^(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*;/.test(text)) {
        const cfgs = attributes.filter((attribute) => attribute.startsWith('#[cfg('));
        if (cfgs.every((cfg) => TEST_CFG.test(cfg))) {
          const child = posix.join(posix.dirname(file), path);
          parents.set(child, [...(parents.get(child) ?? []), file]);
        }
      }
      attributes = [];
    }
  }
  const platforms = new Map();
  const platformsOf = (file, seen) => {
    if (platforms.has(file)) return platforms.get(file);
    if (seen.has(file)) throw new Error(`${file} is a module of its own module through #[path] attributes`);
    seen.add(file);
    // A file that several modules include through #[path] compiles on the platforms of each of them.
    const including = parents.get(file);
    const folder = platformsOfFile(file);
    const result = including === undefined ? (folder ?? PLATFORMS)
      : PLATFORMS.filter((platform) => including.some((parent) => platformsOf(parent, new Set(seen)).includes(platform)));
    platforms.set(file, result);
    return result;
  };
  for (const { file } of sourceFiles) platformsOf(file, new Set());
  return platforms;
}

const TEST_FUNCTION = {
  go: /^func (Test\w+)\(t \*testing\.T\)/,
  rust: /^\s*(?:pub\s+)?(?:async\s+)?fn (\w+)\s*\(/,
  // An Objective-C test of the native library is a top-level function of its file: `static void name(void) {` or `int main(void) {`.
  objc: /^(?:static\s+)?(?:void|int)\s+(\w+)\s*\(void\)\s*\{/,
};

/** The attribute lines that a contract test may carry: the test attribute and the feature selection of its configuration. */
const ALLOWED_ATTRIBUTES = [
  /^#\[test\]$/,
  /^#\[tokio::test\]$/,
  /^#\[cfg\(feature\s*=\s*"[^"]+"\)\]$/,
  /^#\[cfg\(not\(feature\s*=\s*"[^"]+"\)\)\]$/,
];
const TEST_ATTRIBUTE = /^#\[(?:tokio::)?test\b/;
const GO_LIST_TIMEOUT_MS = 120_000;

/** The directory of a file of the repository, as the owner of its declarations (`.` for the root). */
export function ownerOfFile(file) {
  return posix.dirname(file);
}

/**
 * Reads the test functions from the test source and the contract cases that each function declares. `owner` is the package
 * directory (Go) or the crate directory (Rust) that the caller computes from the file; each test carries it, so a result is
 * matched only with items of the same owner.
 */
export function parseDeclarations(source, language, file, owner = ownerOfFile(file), { harnessLess = false } = {}) {
  const pattern = TEST_FUNCTION[language];
  if (!pattern) throw new Error(`unsupported language ${language}`);
  const tests = [];
  const errors = [];
  // A Go file that its build constraint limits to some systems runs only on them.
  const buildPlatforms = language === 'go' ? goBuildPlatforms(source) : null;
  let pending = null;
  // Rust: the attribute lines since the last code line, with their line numbers; a comment or blank line keeps them.
  let attributes = [];
  source.split('\n').forEach((line, index) => {
    // An Objective-C declaration counts only at the top level of its file: one inside a function is a check of that function.
    const declaration = line.match(language === 'objc' ? /^\/\/\s*contract:\s*(.*)$/ : /^\s*\/\/\s*contract:\s*(.*)$/);
    if (declaration) {
      const ids = declaration[1].split(',').map((id) => id.trim()).filter(Boolean);
      if (ids.length === 0) errors.push(`${file}:${index + 1} contract declaration names no case`);
      pending = pending ?? { ids: [], line: index + 1 };
      pending.ids.push(...ids);
      return;
    }
    if (language === 'rust' && /^\s*#\[/.test(line)) {
      attributes.push({ text: line.trim(), line: index + 1 });
      return;
    }
    const match = line.match(pattern);
    // A Rust test target without the test harness lists its tests itself, so a function that carries a contract declaration is
    // one of its tests without a test attribute.
    if (match && (language === 'go' || language === 'objc' || attributes.some((attribute) => TEST_ATTRIBUTE.test(attribute.text)) || (harnessLess && pending))) {
      if (pending) {
        for (const attribute of attributes) {
          if (!ALLOWED_ATTRIBUTES.some((allowed) => allowed.test(attribute.text))) {
            errors.push(`${file}:${attribute.line} attribute ${attribute.text} is not allowed on a contract test`);
          }
        }
      }
      tests.push({ name: match[1], file, line: index + 1, cases: pending?.ids ?? [], owner, ...(buildPlatforms === null ? {} : { buildPlatforms }) });
      pending = null;
      attributes = [];
      return;
    }
    if (/^\s*(\/\/|$)/.test(line)) return;
    if (pending) errors.push(`${file}:${pending.line} contract declaration is not attached to a test function`);
    pending = null;
    attributes = [];
  });
  if (pending) errors.push(`${file}:${pending.line} contract declaration is not attached to a test function`);
  return { tests, errors };
}

/** The leaf name of a result name: the last path segment of a Rust module path, or the name itself. */
export function leafOf(name) {
  return name.split('::').pop();
}

/**
 * The Rust leaf names that several tests of one crate share in one run. A declaration matches one leaf, so such a name
 * fails the audit whatever targets hold the tests. Returns one message per shared leaf.
 */
export function duplicateLeaves(items) {
  const groups = new Map();
  for (const item of items) {
    const key = [item.run, item.owner, leafOf(item.testName)].join('\n');
    groups.set(key, [...(groups.get(key) ?? []), item]);
  }
  return [...groups.values()].filter((group) => group.length > 1).map((group) => {
    const [first] = group;
    const tests = group.map((item) => `${item.target}::${item.testName}`).join(', ');
    return `duplicate leaf ${leafOf(first.testName)} in ${first.owner} of run ${first.run}: ${tests}`;
  });
}

/**
 * A support crate holds no test of its own: its sources are tests of the crate that declares it as a dev-dependency, so the
 * sources of a support crate are owned by that crate.
 */
const SUPPORT_CRATE_OWNERS = Object.freeze({ 'packages/host/rust/tests/support': 'packages/host/rust' });

/** The crate directory of a Rust source: the nearest ancestor of the file (relative to `root`) that holds Cargo.toml. */
export function crateOwnerOf(file, root = ROOT) {
  for (const [support, owner] of Object.entries(SUPPORT_CRATE_OWNERS)) {
    if (file.startsWith(`${support}/`)) return owner;
  }
  let dir = posix.dirname(file);
  for (;;) {
    if (existsSync(join(root, dir, 'Cargo.toml'))) return dir;
    if (dir === '.') throw new Error(`${file} has no Cargo.toml in any ancestor folder`);
    dir = posix.dirname(dir);
  }
}

/**
 * Per run id, the owner, then the test name, to its audit status (`pass`, `fail`, `skip`) from the finished tests. A name that
 * one owner shares in one run keeps a failure, then a pass, then a skip. Owners never merge.
 */
export function groupResults(items, results) {
  const order = { fail: 3, pass: 2, skip: 1 };
  const runs = new Map();
  for (const item of items) {
    const status = auditStatus(results.get(item.name));
    const owners = runs.get(item.run) ?? new Map();
    const named = owners.get(item.owner) ?? new Map();
    if (!named.has(item.testName) || order[status] > order[named.get(item.testName)]) named.set(item.testName, status);
    owners.set(item.owner, named);
    runs.set(item.run, owners);
  }
  return runs;
}

/** The statuses of the results that a declaration matches: the same owner, and the same name or the Rust leaf name. */
function statusOf(test, language, runs) {
  const statuses = [];
  for (const owners of runs) {
    const named = owners.get(test.owner);
    if (!named) continue;
    for (const [name, status] of named) {
      if (name === test.name || (language === 'rust' && leafOf(name) === test.name)) statuses.push(status);
    }
  }
  if (statuses.length === 0) return 'not run';
  if (statuses.includes('fail')) return 'fail';
  if (statuses.every((status) => status === 'skip')) return 'skip';
  return statuses.includes('skip') ? 'skip' : 'pass';
}

/** Whether a test of the language sources that the hosts of one language run declares a case of another host of that language. */
function declaresOfTheOtherLanguageHost(name, test, contract) {
  const shared = (hosts, owner) => hosts.includes(name) && owner.test(test.owner) && contract.hosts.some((host) => hosts.includes(host));
  return shared(GO_HOSTS, GO_LANGUAGE_OWNER) || shared(RUST_HOSTS, RUST_LANGUAGE_OWNER);
}

/**
 * Compares the declarations of each host with the contract cases, without run results: parse errors, tests without a case,
 * undefined cases, cases outside the host scope, cases outside the platforms of the run of a test (its folder `platform/<os>/`,
 * or every platform), and Rust leaf names that several listed tests of one crate share in one run.
 * Returns the errors and, per host, the set of cases its tests declare on `platform`. A test with `platforms`, the platforms that
 * compile its file (rustFilePlatforms), counts only when they include `platform`; a test without them was selected for the current
 * target by `go list` or by the list of a built Rust executable, so it counts.
 * hosts: [{ name, language, tests, errors, items }] — items are the listed tests of a Rust host.
 */
export function auditDeclarations(cases, hosts, platform = CURRENT_PLATFORM) {
  const errors = [];
  const declared = new Map(hosts.map((host) => [host.name, new Set()]));
  for (const host of hosts) {
    errors.push(...host.errors.map((error) => `${host.name}: ${error}`));
    if (host.language === 'rust') errors.push(...duplicateLeaves(host.items ?? []).map((error) => `${host.name}: ${error}`));
    for (const test of host.tests) {
      const where = `${host.name}: ${test.file}:${test.line} ${test.name}`;
      if (test.cases.length === 0) {
        errors.push(`${where} declares no contract case`);
        continue;
      }
      for (const id of test.cases) {
        const contract = cases.get(id);
        // A native test counts for each host of the scope of its case, as a test of a language host library does, and for no other host.
        if (test.native && contract && !contract.hosts.includes(host.name)) continue;
        // A file runs on the platforms of its folder, or on the systems of its Go build constraint, or else on every platform.
        const filePlatforms = platformsOfFile(test.file) ?? test.buildPlatforms ?? null;
        if (!contract) {
          if (!test.workbench) errors.push(`${where} declares undefined contract case ${id}`);
        }
        else if (filePlatforms !== null && filePlatforms.some((item) => !contract.platforms.includes(item))) {
          errors.push(`${where} declares ${id}, which the specification limits to the platform ${contract.platforms.join(', ')}`);
        } else if (filePlatforms === null && PLATFORMS.some((item) => !contract.platforms.includes(item))) {
          errors.push(`${where} declares ${id}, which the specification limits to the platform ${contract.platforms.join(', ')}, and the file runs on every platform`);
        } else if (contract.hosts.includes(host.name)) {
          // A test that runs on platform declares on it only a case of platform: a module test of another system that compiles
          // here, as the Windows module tests of the Go host library do, declares its cases for that system alone.
          const runsHere = test.platforms === undefined || test.platforms.includes(platform);
          if (runsHere && contract.platforms.includes(platform)) declared.get(host.name).add(id);
        }
        else if (!declaresOfTheOtherLanguageHost(host.name, test, contract)) errors.push(`${where} declares ${id}, which the specification limits to ${contract.hosts.join(', ')}`);
      }
    }
  }
  return { errors, declared };
}

/**
 * The errors of each contract case of `platform` that a host in its scope has no test declaring. `declared` is the result of
 * auditDeclarations.
 */
export function uncoveredCases(cases, declared, platform = CURRENT_PLATFORM) {
  const errors = [];
  for (const [id, contract] of cases) {
    if (!contract.platforms.includes(platform)) continue;
    for (const name of contract.hosts) {
      if (!declared.get(name)?.has(id)) errors.push(`${name} declares no test for contract case ${id}`);
    }
  }
  return errors;
}

/**
 * The errors of each case of the scope `e2e only: <path>`: the window check file that the scope names must exist and declare the case
 * with a line `// contract: <id>`. The window checks run only locally (docs/operations/examples.md#test-kinds), so this check reads the
 * declaration and does not run the file. read(path) returns the text of a repository file, or null when it does not exist.
 */
export function e2eDeclarationErrors(cases, read) {
  const errors = [];
  for (const [id, contract] of cases) {
    if (!contract.e2e) continue;
    const text = read(contract.e2e);
    if (text === null) errors.push(`contract case ${id} names the window check ${contract.e2e}, which does not exist`);
    else if (!text.split('\n').some((line) => /^\s*\/\/\s*contract:/.test(line) && line.split(/[:,]/).slice(1).map((item) => item.trim()).includes(id))) {
      errors.push(`${contract.e2e} declares no contract case ${id}`);
    }
  }
  return errors;
}

/**
 * Compares the contract cases with the declarations and the run results of each host; a case needs a passing test only on a
 * platform of its scope. hosts: [{ name, language, tests, errors, runs }] — runs maps the test name to its result for each configuration.
 */
export function auditHostContract(cases, hosts, { selectedHosts = HOSTS, platform = CURRENT_PLATFORM } = {}) {
  if (!Array.isArray(selectedHosts) || selectedHosts.length === 0 || new Set(selectedHosts).size !== selectedHosts.length) {
    throw new Error('selectedHosts must contain unique known hosts');
  }
  for (const name of selectedHosts) if (!HOSTS.includes(name)) throw new Error(`unknown host ${JSON.stringify(name)}`);
  const { errors, declared } = auditDeclarations(cases, hosts);
  const covered = new Map(hosts.map((host) => [host.name, new Set()]));
  for (const host of hosts) {
    if (host.runs.every((owners) => [...owners.values()].every((named) => named.size === 0))) errors.push(`${host.name}: the test run reported zero tests`);
    for (const test of host.tests) {
      if (test.cases.length === 0) continue;
      const where = `${host.name}: ${test.file}:${test.line} ${test.name}`;
      const status = statusOf(test, host.language, host.runs);
      if (status !== 'pass') errors.push(`${where} (${test.cases.join(', ')}) ${status === 'not run' ? 'did not run' : `reported ${status}`}`);
      if (status === 'pass') {
        for (const id of test.cases) if (declared.get(host.name).has(id) && cases.get(id).platforms.includes(platform)) covered.get(host.name).add(id);
      }
    }
  }
  for (const [id, contract] of cases) {
    if (!contract.platforms.includes(platform)) continue;
    for (const name of contract.hosts.filter((host) => selectedHosts.includes(host))) {
      const host = hosts.find((item) => item.name === name);
      if (!host) errors.push(`contract case ${id} requires host ${name}, which was not checked`);
      else if (!covered.get(name).has(id)) errors.push(`${name} runs no passing test for contract case ${id}`);
    }
  }
  return { errors, covered };
}

/** The files with `extension` in `directory` and its folders, as paths from `root`. */
function sources(directory, extension, root) {
  const result = [];
  const walk = (path) => {
    for (const entry of readdirSync(join(root, path), { withFileTypes: true })) {
      const child = `${path}/${entry.name}`;
      if (entry.isDirectory()) walk(child);
      else if (entry.name.endsWith(extension)) result.push(child);
    }
  };
  // A root without the directory, as a fixture root of the audit, holds no source of it.
  if (existsSync(join(root, directory))) walk(directory);
  return result.sort();
}

/** Parses the concatenated top-level JSON records emitted by `go list -json`. */
function goListJsonRecords(output, id) {
  const starts = [...output.matchAll(/^\{/gm)].map((match) => match.index);
  const records = [];
  if (starts.length > 0 && output.slice(0, starts[0]).trim()) {
    throw new Error(`go list returned malformed JSON for ${id}: unexpected data before the first package`);
  }
  for (let index = 0; index < starts.length; index += 1) {
    const text = output.slice(starts[index], starts[index + 1]).trim();
    try {
      records.push(JSON.parse(text));
    } catch (error) {
      throw new Error(`go list returned malformed JSON for ${id}: ${error.message}`);
    }
  }
  if (records.length === 0 && output.trim()) throw new Error(`go list returned malformed JSON for ${id}: no package records`);
  return records;
}

/** The Go test sources selected by one host-contract run configuration on the current target. */
export function goTestSourceFilesForRun({ cwd, patterns, tags, env = process.env, id = 'Go host-contract run', timeoutMs = GO_LIST_TIMEOUT_MS, write = (line) => process.stdout.write(`${line}\n`) }) {
  const args = ['list', '-test', '-json'];
  if (tags) args.push('-tags', tags);
  args.push(...patterns);
  const started = process.hrtime.bigint();
  const target = `${env.GOOS ?? 'current GOOS'}/${env.GOARCH ?? 'current GOARCH'}`;
  const config = tags || 'default';
  write(`RUN  go list test-source inventory ${id} (${target}, tags ${config}; limit ${timeoutMs / 1000}s)`);
  const elapsed = () => (Number(process.hrtime.bigint() - started) / 1e9).toFixed(3);
  const fail = (message) => {
    const detail = `go list test-source inventory failed for ${id} (${target}, tags ${config}) after ${elapsed()}s: ${message}`;
    write(`FAIL ${detail}`);
    throw new Error(detail);
  };
  const result = spawnSync('go', args, {
    cwd,
    env,
    encoding: 'utf8',
    maxBuffer: 16 * 1024 * 1024,
    timeout: timeoutMs,
  });
  if (result.error?.code === 'ETIMEDOUT') fail(`timed out after ${timeoutMs / 1000}s`);
  if (result.error || result.status !== 0) {
    fail(result.error?.message || result.stderr?.trim() || `exit status ${result.status}`);
  }

  let packages;
  try {
    packages = goListJsonRecords(result.stdout, id);
  } catch (error) {
    fail(error.message);
  }
  if (packages.length === 0) fail('found no packages');
  const canonicalCwd = realpathSync(cwd);
  const roots = patterns.map((pattern) => {
    const recursive = pattern.endsWith('/...');
    const directory = pattern === './...' ? '.' : pattern.replace(/^\.\//, '').replace(/\/\.\.\.$/, '');
    return { directory, recursive };
  });
  const files = new Set();
  for (const item of packages) {
    if (typeof item.Dir !== 'string' || !Array.isArray(item.TestGoFiles ?? []) || !Array.isArray(item.XTestGoFiles ?? [])) {
      fail(`returned a malformed package record: ${JSON.stringify(item)}`);
    }
    const directory = relative(canonicalCwd, item.Dir).split('\\').join('/') || '.';
    if (directory === '..' || directory.startsWith('../') || directory.startsWith('/')) {
      fail(`returned package directory outside ${canonicalCwd}: ${item.Dir}`);
    }
    const inPattern = roots.some(({ directory: root, recursive }) => directory === root
      || (recursive && (root === '.' || directory.startsWith(`${root}/`))));
    if (!inPattern) continue;
    const fileNames = [...(item.TestGoFiles ?? []), ...(item.XTestGoFiles ?? [])];
    if (fileNames.some((fileName) => typeof fileName !== 'string')) {
      fail(`returned a non-string test filename for ${item.Dir}`);
    }
    for (const fileName of fileNames) {
      files.add(directory === '.' ? fileName : `${directory}/${fileName}`);
    }
  }
  if (files.size === 0) fail('selected no test source files');
  write(`PASS go list test-source inventory ${id}: ${files.size} files in ${elapsed()}s`);
  return [...files].sort();
}

/** The union of Go contract declarations selected by every runtime configuration, as paths from `root`. */
function goTestSourceInventory(runs, root) {
  const files = new Set();
  const errors = [];
  for (const run of runs) {
    try {
      // A run of the host-call tests of a workbench reads only those files of its package (WORKBENCH_HOST_CALL_TESTS).
      for (const file of goTestSourceFilesForRun({ cwd: root, ...run })) if (run.files === undefined || run.files.test(file)) files.add(file);
    } catch (error) {
      errors.push(error.message);
    }
  }
  return { files: [...files].sort(), errors };
}

/**
 * The Go hosts run their contract on darwin, and the window tests of the Go host library import the darwin test package, so the
 * inventory lists the test sources of the darwin target on any system, and those of the system that the check runs on, whose
 * cases the check judges, as the Rust declarations are read from every target. Each target lists with the cgo setting of its
 * builds: on darwin the Wails host builds with cgo and the mygo host without it, and the runs of the current system keep theirs.
 * auditDeclarations counts a test only for the cases of the platform of its file.
 */
const listedRuns = (host, runs) => {
  const darwin = runs.map((run) => ({ ...run, env: { ...run.env, GOOS: 'darwin', CGO_ENABLED: host === 'mygo' ? '0' : '1' } }));
  if (CURRENT_PLATFORM === 'darwin') return darwin;
  return [...darwin, ...runs.map((run) => ({ ...run, env: { ...run.env, GOOS: CURRENT_PLATFORM } }))];
};

const HOST_SOURCES = {
  wailsv3: { language: 'go', files: (root) => goTestSourceInventory(listedRuns('wailsv3', GO_RUNS.wailsv3()), root) },
  mygo: { language: 'go', files: (root) => goTestSourceInventory(listedRuns('mygo', GO_RUNS.mygo()), root) },
};

/**
 * The pattern of `-test.list` of the test binaries of the Go run `run`: every test, or for a run of the host-call tests of a workbench
 * only its tests that declare a case, so the other tests of the package of the workbench do not run in the contract run.
 */
export function goTestList(run, root = ROOT) {
  if (run.workbench === undefined) return '.';
  return `^(${[...workbenchContractTestNames(run.workbench, root)].sort().join('|')})$`;
}

/** The limit of one contract test. A test that needs more is reported by the run and gets its own limit with its reason. */
const TEST_TIMEOUT_MS = 120_000;

/** The Go runs of each Go host: its framework adapter with the Go language host library, the Go sok and the Go file watch library. */
const goRuns = (host, adapter, tag) => (options = {}) => {
  if (options === null || typeof options !== 'object' || Array.isArray(options)) throw new Error('Go run options must be an object');
  const { ldflags = '', cgoLdflags = '' } = options;
  const cgoEnabled = host === 'mygo' || CURRENT_PLATFORM === 'linux' ? '0' : '1';
  const env = { ...process.env, CGO_ENABLED: cgoEnabled };
  const selectedFlags = [ldflags, ...(cgoEnabled === '1' ? [cgoLdflags] : [])].filter(Boolean).join(' ');
  const tags = (...names) => ({ ...([...names, ...tag].length > 0 ? { tags: [...names, ...tag].join(' ') } : {}) });
  const library = ['./packages/host/go/...', adapter];
  const sok = ['./packages/sok/go/...'];
  // The host-call table of a workbench holds no row that a tag selects, so its tests run in one configuration.
  const workbench = WORKBENCH_HOST_CALL_TESTS[host];
  const workbenchRuns = workbench === undefined ? [] : [{ id: `${host}-workbench-tests`, patterns: [`./${workbench.folder}`], files: workbench.file, workbench: host, ...tags(), ldflags: selectedFlags, env }];
  const watch = ['./packages/watch/go/...'];
  return [
    ...workbenchRuns,
    { id: `${host}-tests`, patterns: library, ...tags(), ldflags: selectedFlags, env },
    { id: `${host}-diagnostics-tests`, patterns: library, ...tags('diagnostics'), ldflags: selectedFlags, env },
    { id: `${host}-sok-tests`, patterns: sok, ...tags(), ldflags: selectedFlags, env },
    { id: `${host}-sok-diagnostics-tests`, patterns: sok, ...tags('diagnostics'), ldflags: selectedFlags, env },
    { id: `${host}-sok-dev-tests`, patterns: sok, ...tags('diagnostics', 'dev'), ldflags: selectedFlags, env },
    { id: `${host}-watch-tests`, patterns: watch, ...tags(), ldflags: selectedFlags, env },
  ];
};

// On Linux the Wails framework adapter builds without cgo with the tags purego and gtk3, because it runs the purego GTK 3 backend of
// the Wails fork through the main-thread protocol of the native library (docs/spec/hosts.md#main-thread-of-the-wails-host).
// On macOS and Windows Wails builds with cgo.
export const GO_RUNS = {
  wailsv3: goRuns('wailsv3', './packages/host/wailsv3/...', CURRENT_PLATFORM === 'linux' ? ['purego', 'gtk3'] : []),
  mygo: goRuns('mygo', './packages/host/mygo/...', ['mygo']),
};

// The feature host-test links the native host test library into the tests that start a child whose crash exception they serve.
// hosts names the hosts whose contract a run serves: the Rust language host library and the Rust sok serve both Rust hosts, and
// each framework adapter serves its own host.
export const RUST_RUNS = [
  { id: 'rust-tests', packageName: 'soksak-host', features: 'host-test', hosts: RUST_HOSTS },
  { id: 'rust-diagnostics-tests', packageName: 'soksak-host', features: 'diagnostics,host-test', hosts: RUST_HOSTS },
  { id: 'tauriv2-adapter-tests', packageName: 'soksak-host-tauriv2', hosts: ['tauriv2'] },
  { id: 'tauriv2-adapter-diagnostics-tests', packageName: 'soksak-host-tauriv2', features: 'diagnostics', hosts: ['tauriv2'] },
  // test-seam exposes the window pointer of a view to the main-thread window test of the adapter (packages/host/gpuikit/Cargo.toml).
  { id: 'gpuikit-adapter-tests', packageName: 'soksak-host-gpuikit', features: 'test-seam', hosts: ['gpuikit'] },
  { id: 'gpuikit-adapter-diagnostics-tests', packageName: 'soksak-host-gpuikit', features: 'diagnostics,test-seam', hosts: ['gpuikit'] },
  // The host-call tests of the gpuikit workbench (WORKBENCH_HOST_CALL_TESTS) run on every platform: the workbench is platform-neutral Rust,
  // and the darwin cargo runs build its test targets. The run keeps only the tests that declare a case.
  { id: 'gpuikit-workbench-tests', packageName: 'soksak-workbench-gpuikit', workbench: 'gpuikit', hosts: ['gpuikit'] },
  { id: 'rust-sok-tests', packageName: 'soksak-sok', hosts: RUST_HOSTS },
  { id: 'rust-sok-diagnostics-tests', packageName: 'soksak-sok', features: 'diagnostics', hosts: RUST_HOSTS },
  { id: 'rust-sok-dev-tests', packageName: 'soksak-sok', features: 'diagnostics,dev', hosts: RUST_HOSTS },
  { id: 'rust-watch-tests', packageName: 'soksak-watch', hosts: RUST_HOSTS },
];

/** The hosts of the Rust run whose id is `id`. */
function runHosts(id) {
  const run = RUST_RUNS.find((entry) => entry.id === id);
  if (!run) throw new Error(`unknown Rust run ${id}`);
  return run.hosts;
}

/**
 * The source files in the Rust host and CLI crates under `root`, including files excluded by this target's cfg, and the host-call tests
 * of the Rust workbenches.
 */
function rustSourceFiles(root) {
  const workbenches = Object.entries(WORKBENCH_HOST_CALL_TESTS).filter(([, { language }]) => language === 'rust').flatMap(([host]) => workbenchHostCallFiles(host, root));
  return [...RUST_CRATES.flatMap((crate) => [...sources(`${crate}/tests`, '.rs', root), ...sources(`${crate}/src`, '.rs', root)]), ...workbenches];
}

/**
 * Matches only tests listed by the compiler-selected executables to their source declarations. The test leaf must have one
 * declaration in its crate. When files of several folders declare the leaf, the files in a folder `platform/<os>/` of another system
 * than `platform` are no candidates: a module of such a folder can still compile on `platform`, so a single declaration stays. A target source file disambiguates an integration-test
 * leaf when possible. Leaves that stay ambiguous fail explicitly instead of assigning an annotation by directory name.
 */
export function selectRustDeclarations(items, sourceFiles, platform = CURRENT_PLATFORM) {
  const parsedFiles = sourceFiles.map(({ file, owner, source, harnessLess = false }) => ({ file, parsed: contractTestsOf(file, parseDeclarations(source, 'rust', file, owner, { harnessLess })) }));
  const parsed = parsedFiles.flatMap(({ parsed: source }) => source.tests);
  const byOwnerAndName = new Map();
  for (const declaration of parsed) {
    const key = `${declaration.owner}\n${declaration.name}`;
    byOwnerAndName.set(key, [...(byOwnerAndName.get(key) ?? []), declaration]);
  }
  const selected = new Map();
  const selectedFiles = new Set();
  const errors = [];
  for (const item of items) {
    const leaf = item.testName.split('::').pop();
    const named = byOwnerAndName.get(`${item.owner}\n${leaf}`) ?? [];
    // A module of platform/<os>/ can compile on every system, as the Windows modules of the Rust host that its unit tests include
    // through #[path], so the folder only decides between declarations of the same leaf.
    const ofThisSystem = named.filter((candidate) => {
      const systems = platformsOfFile(candidate.file);
      return systems === null || systems.includes(platform);
    });
    const candidates = named.length > 1 ? ofThisSystem : named;
    if (typeof item.sourcePath !== 'string' || !isAbsolute(item.sourcePath)) {
      errors.push(`${item.run} ${item.target}::${item.testName} has no absolute Cargo target source path`);
      continue;
    }
    const targetSource = relative(ROOT, item.sourcePath).split('\\').join('/');
    if (targetSource === '..' || targetSource.startsWith('../') || targetSource.startsWith('/')) {
      errors.push(`${item.run} ${item.target}::${item.testName} has a target source outside the repository: ${item.sourcePath}`);
      continue;
    }
    if (!existsSync(join(ROOT, targetSource))) {
      errors.push(`${item.run} ${item.target}::${item.testName} has a missing target source: ${targetSource}`);
      continue;
    }
    if (crateOwnerOf(targetSource) !== item.owner) {
      errors.push(`${item.run} ${item.target}::${item.testName} target source belongs to another crate: ${targetSource}`);
      continue;
    }
    const targetCandidates = targetSource ? candidates.filter((candidate) => candidate.file === targetSource) : [];
    const matches = targetCandidates.length === 1 ? targetCandidates : candidates;
    if (matches.length !== 1) {
      const paths = matches.map((candidate) => candidate.file).join(', ') || '(none)';
      errors.push(`${item.run} ${item.target}::${item.testName} has ${matches.length === 0 ? 'no' : 'ambiguous'} source declaration in ${item.owner}: ${paths}`);
      continue;
    }
    const declaration = matches[0];
    selectedFiles.add(declaration.file);
    const key = `${declaration.file}\n${declaration.line}`;
    if (!selected.has(key)) selected.set(key, declaration);
  }
  for (const { file, parsed: source } of parsedFiles) {
    if (selectedFiles.has(file)) errors.push(...source.errors);
  }
  return { tests: [...selected.values()], errors };
}

function rustSourceDeclarations(root = ROOT) {
  const harnessLess = harnessLessTestFiles(root);
  return rustSourceFiles(root).map((file) => ({
    file,
    owner: crateOwnerOf(file, root),
    source: readFileSync(join(root, file), 'utf8'),
    harnessLess: harnessLess.has(file),
  }));
}

/**
 * The declarations of the Objective-C tests of the native library on darwin. A test of the native library runs on macOS only, so its
 * platform is the folder platform/darwin, and each host whose scope holds its case counts it (auditDeclarations).
 */
function nativeTests(root = ROOT) {
  // A function without a declaration is no contract test of the audit, as in the Rust and Go sources, so only the declaring ones count.
  return sources('packages/native/tests/platform/darwin', '.m', root).flatMap((file) => parseDeclarations(readFileSync(join(root, file), 'utf8'), 'objc', file, ownerOfFile(file)).tests
    .filter((test) => test.cases.length > 0).map((test) => ({ ...test, native: true })));
}

/** The Rust crates of the hosts and the CLI, whose manifests declare their test targets. */
const RUST_CRATES = ['packages/host/rust', 'packages/host/tauriv2', 'packages/host/gpuikit', 'packages/sok/rust', 'packages/watch/rust'];

/**
 * The source files of the test targets that the manifests of the Rust crates declare with `harness = false`, as paths from the
 * root of the repository, and the modules that such a target names with a `#[path]` attribute: the runner of the target calls the
 * test functions of those modules, so their functions with a contract declaration are tests of the target. Rust resolves the path
 * of a module of the crate root from the folder of that root.
 */
export function harnessLessTestFiles(root = ROOT, crates = RUST_CRATES) {
  const files = new Set();
  for (const crate of crates) {
    const manifest = parseToml(readFileSync(join(root, crate, 'Cargo.toml'), 'utf8'));
    for (const target of manifest.test ?? []) {
      if (target.harness !== false) continue;
      const file = posix.join(crate, target.path ?? `tests/${target.name}.rs`);
      files.add(file);
      const source = readFileSync(join(root, file), 'utf8');
      for (const path of pathModules(file, source)) files.add(path);
      for (const module of supportCrateModules(root, crate, manifest, source)) {
        files.add(module);
        for (const path of pathModules(module, readFileSync(join(root, module), 'utf8'))) files.add(path);
      }
    }
  }
  return files;
}

/** The files that the `#[path]` attributes of a Rust source name, as paths from the root of the repository. */
function pathModules(file, source) {
  return [...source.matchAll(/^\s*#\[path\s*=\s*"([^"]+)"\]/gm)].map(([, path]) => posix.join(posix.dirname(file), path));
}

/**
 * The modules that a target without the test harness imports from a support crate, as files. A support crate is a dev-dependency
 * whose name ends in `-test-support`; `use <crate>::<module>` names a module that the crate's `src/lib.rs` declares, with its
 * `#[path`] or the default file, or re-exports under another name with `pub use <module> as <name>`.
 */
function supportCrateModules(root, crate, manifest, source) {
  const found = [];
  for (const [, ident, item] of source.matchAll(/^\s*use\s+([a-z][a-z0-9_]*)::(\w+)/gm)) {
    const name = ident.replace(/_/g, '-');
    if (!name.endsWith('-test-support')) continue;
    const directory = dependencyDirectory(root, crate, manifest, name);
    const libFile = directory === undefined ? undefined : libraryRoot(root, directory);
    if (libFile === undefined) continue;
    const file = libraryModuleFile(root, libFile, item);
    if (file !== undefined) found.push(file);
  }
  return found;
}

/** The directory of a dev-dependency declared with a path, or of a workspace dependency whose path the root manifest declares. */
function dependencyDirectory(root, crate, manifest, name) {
  const declared = manifest['dev-dependencies']?.[name];
  if (declared?.path !== undefined) return posix.join(crate, declared.path);
  if (declared?.workspace === true) {
    const path = parseToml(readFileSync(join(root, 'Cargo.toml'), 'utf8')).workspace?.dependencies?.[name]?.path;
    return path === undefined ? undefined : posix.normalize(path);
  }
  return undefined;
}

/** The root file of a support crate, as a path from the root of the repository: its `[lib] path`, `src/lib.rs` when it names none. */
function libraryRoot(root, directory) {
  const manifest = parseToml(readFileSync(join(root, directory, 'Cargo.toml'), 'utf8'));
  const file = posix.join(directory, manifest.lib?.path ?? 'src/lib.rs');
  return existsSync(join(root, file)) ? file : undefined;
}

/** The file of a module that a support crate declares in its root file, as a path from the root of the repository. */
function libraryModuleFile(root, libFile, name) {
  const lib = readFileSync(join(root, libFile), 'utf8');
  for (const [, path, module] of lib.matchAll(/(?:#\[path\s*=\s*"([^"]+)"\]\s*)?pub mod (\w+);/g)) {
    if (module === name) return posix.join(posix.dirname(libFile), path ?? `${name}.rs`);
  }
  const alias = lib.match(new RegExp(`pub use (\\w+) as ${name};`));
  return alias === null ? undefined : libraryModuleFile(root, libFile, alias[1]);
}

/** The declarations of the test sources of one host, read without running test bodies. */
function parseHostSources(name, rustItems = [], root = ROOT) {
  if (RUST_HOSTS.includes(name)) {
    const selected = selectRustDeclarations(rustItems, rustSourceDeclarations(root));
    return { language: 'rust', tests: selected.tests, errors: selected.errors };
  }
  const { language, files: sourceInventory } = HOST_SOURCES[name];
  const tests = [];
  const inventory = sourceInventory(root);
  const files = Array.isArray(inventory) ? inventory : inventory.files;
  const errors = Array.isArray(inventory) ? [] : [...inventory.errors];
  for (const file of files) {
    const parsed = contractTestsOf(file, parseDeclarations(readFileSync(join(root, file), 'utf8'), language, file, language === 'rust' ? crateOwnerOf(file, root) : ownerOfFile(file)));
    tests.push(...parsed.tests);
    errors.push(...parsed.errors);
  }
  return { language, tests, errors };
}

/**
 * Audits the declarations of `hosts` against `cases`, writes the count of each host with `write` and the failures with `writeError`,
 * and returns 0 when no failure was found, else 1. The window check files of the cases are read under `root`.
 */
function checkDeclarations(cases, hosts, write, { root, writeError, platform, structureErrors = [] }) {
  const { errors, declared } = auditDeclarations(cases, hosts, platform);
  errors.push(...structureErrors);
  errors.push(...uncoveredCases(cases, declared, platform));
  errors.push(...e2eDeclarationErrors(cases, (path) => existsSync(join(root, path)) ? readFileSync(join(root, path), 'utf8') : null));
  for (const host of hosts) {
    const required = [...cases.values()].filter((contract) => contract.hosts.includes(host.name) && contract.platforms.includes(platform)).length;
    write(`${host.name}: ${declared.get(host.name).size} of ${required} contract cases declared; ${host.tests.length} tests\n`);
  }
  if (errors.length > 0) {
    writeError(`Host contract declarations failed: ${errors.length} issue(s)\n${errors.map((error) => `- ${error}`).join('\n')}\n`);
    return 1;
  }
  write(`Host contract declarations passed: ${cases.size} contract cases\n`);
  return 0;
}

/**
 * The static check lists the contract cases that the test sources declare. It builds nothing and runs nothing: no cargo and no test
 * binary starts, and the Go sources are listed by `go list`, which compiles nothing. A Rust test is declared by its source, so a test
 * behind a cfg of another target is listed too, and its declaration counts only on the platforms that compile its file
 * (rustFilePlatforms); the dynamic check builds each target and judges whether each declared test ran. `root` is the repository whose
 * sources it reads, `platform` the platform whose cases it requires, and `writeError` receives the failures. Returns 0 when it found
 * no failure, else 1.
 */
export function staticCheck(cases, write, { root = ROOT, platform = CURRENT_PLATFORM, writeError = (text) => process.stderr.write(text) } = {}) {
  const rust = staticRustDeclarations(root);
  const native = nativeTests(root);
  const hosts = HOSTS.map((name) => (RUST_HOSTS.includes(name)
    ? { name, language: 'rust', tests: [...rust.tests.filter((test) => test.hosts.includes(name)), ...native], errors: rust.errors.filter((error) => error.hosts.includes(name)).map((error) => error.text), items: [] }
    : { name, ...parseHostSources(name, [], root), items: [] }));
  for (const host of hosts) if (!RUST_HOSTS.includes(host.name)) host.tests.push(...native);
  return checkDeclarations(cases, hosts, write, { root, writeError, platform, structureErrors: platformFolderErrors(platformFolderFiles(root)) });
}

/** The folders that hold no source of the repository: dependencies, build output and the folders of tools. */
const NO_SOURCE_FOLDERS = new Set(['node_modules', 'target', 'build', 'dist']);

/** The files of every folder `platform/unix/`, `platform/darwin/` and `platform/linux/` under `root`, with paths from `root`. */
function platformFolderFiles(root) {
  const result = [];
  const walk = (path, inPlatform) => {
    for (const entry of readdirSync(join(root, path), { withFileTypes: true })) {
      const child = path === '' ? entry.name : `${path}/${entry.name}`;
      if (entry.isDirectory()) {
        if (entry.name.startsWith('.') || NO_SOURCE_FOLDERS.has(entry.name)) continue;
        walk(child, inPlatform || /(?:^|\/)platform\/(?:unix|darwin|linux)$/.test(child));
      } else if (inPlatform) result.push(child);
    }
  };
  walk('', false);
  return result.sort();
}

/** The Rust test declarations of the sources under `root`, each with the hosts that the runs of its crate's package serve. */
function staticRustDeclarations(root) {
  const hostsOfOwner = new Map();
  const hostsOf = (owner) => {
    if (!hostsOfOwner.has(owner)) {
      const { name } = parseToml(readFileSync(join(root, owner, 'Cargo.toml'), 'utf8')).package;
      hostsOfOwner.set(owner, [...new Set(RUST_RUNS.filter((run) => run.packageName === name).flatMap((run) => run.hosts))]);
    }
    return hostsOfOwner.get(owner);
  };
  const tests = [];
  const errors = [];
  const sources = rustSourceDeclarations(root);
  const platforms = rustFilePlatforms(sources);
  for (const { file, owner, source, harnessLess } of sources) {
    const hosts = hostsOf(owner);
    const parsed = contractTestsOf(file, parseDeclarations(source, 'rust', file, owner, { harnessLess }));
    // default: a file of the host and CLI crates counts on the platforms that compile it; a workbench host-call test on those of its host.
    const filePlatforms = workbenchHostCallsOf(file)?.platforms ?? platforms.get(file);
    tests.push(...parsed.tests.map((test) => ({ ...test, hosts, platforms: filePlatforms })));
    errors.push(...parsed.errors.map((text) => ({ text, hosts })));
  }
  return { tests, errors };
}

async function main(argv) {
  // The Go link flags start with a dash, so they are given as --go-ldflags=<flags>.
  const { values } = parseArgs({
    args: argv, strict: true,
    options: { 'go-ldflags': { type: 'string' }, 'cgo-ldflags': { type: 'string' }, host: { type: 'string' }, run: { type: 'string' }, only: { type: 'string' }, static: { type: 'boolean' } },
  });
  const cases = parseContractCases(readFileSync(join(ROOT, SPEC), 'utf8'));
  if (values.host !== undefined && !HOSTS.includes(values.host)) throw new Error('--host must be wailsv3, tauriv2, mygo or gpuikit');
  if (values.host !== undefined && values.static) throw new Error('--host cannot be combined with --static');
  // --static checks the Go declarations of the darwin target and the Rust declarations of every target. Rust test executables are
  // built and listed, but never run; each is removed once listed, so the seven runs hold one run of executables on the disk at a time.
  if (values.static) return staticCheck(cases, (line) => process.stdout.write(`${line}\n`));
  const write = (line) => process.stdout.write(`${line}\n`);
  const concurrency = Math.max(2, cpus().length - 2);
  const build = temporaryFolder('host-contract-');
  try {
    return await runContract(values, cases, build.path, write, concurrency);
  } finally {
    build.remove();
  }
}

/**
 * Waits until every promise of `promises` has ended, then resolves with their values in order, or rejects with the reason of the first
 * one that rejected. Promise.all rejects at the first rejection while the other builds still write into the build folder, which the
 * caller then removes; the builds that ended later filled the removed folder again and left it in the temporary folder.
 */
export async function allEnded(promises) {
  const settled = await Promise.allSettled(promises);
  const failed = settled.find((result) => result.status === 'rejected');
  if (failed !== undefined) throw failed.reason;
  return settled.map((result) => result.value);
}

/**
 * Builds each Rust run and runs its tests that `selected` accepts before the next run builds. The runs build in one target folder of
 * cargo, where a build places each binary of a package at one path, such as the `sok` that the tests of soksak-sok run through
 * `CARGO_BIN_EXE_sok`; the build of the next feature set replaces that binary, so a test that ran after it would run the binary of
 * another run. Returns the discovery of each run and the results of the tests that ran.
 */
export async function runRustRuns({ runs, cwd, env, write, concurrency, timeoutMs, selected }) {
  const found = [];
  const results = new Map();
  for (const run of runs) {
    const discovered = await discoverRust({ ...run, cwd, env, write, timeoutMs });
    // A run with `contractTests` keeps only the listed tests whose name is in that set, the declared tests of a workbench host-call test.
    const listed = run.contractTests === undefined ? discovered.tests : discovered.tests.filter((item) => run.contractTests.has(leafOf(item.testName)));
    found.push({ ...discovered, tests: listed, id: run.id });
    const tests = listed.filter(selected);
    if (tests.length === 0) continue;
    write(`RUN  ${tests.length} tests of ${run.id} with ${concurrency} at once, each limited to ${timeoutMs / 1000}s`);
    for (const [name, result] of (await runTests({ tests, concurrency, write })).results) results.set(name, result);
  }
  return { found, results };
}

/** Builds and runs the selected tests in `buildDir` and audits the contract cases. */
async function runContract(values, cases, buildDir, write, concurrency) {
  // Go builds run together; the Rust builds share one cargo lock, so they follow one another, each with its tests (runRustRuns).
  // Both languages build at once. A scoped run builds only the runs whose id contains the text of --run.
  if (values.run === '') throw new Error('--run needs a text that the id of a run contains');
  // default: without --run every run builds, because every id contains the empty text.
  const runText = values.run ?? '';
  // default: without --only every test runs.
  const only = values.only ?? null;
  if (only === '') throw new Error('--only needs a text that the name of a test contains');
  const selected = (item) => only === null || item.name.includes(only);
  const selectedHosts = values.host === undefined ? HOSTS : [values.host];
  const discoverRuns = (name) => (selectedHosts.includes(name)
    ? allEnded(GO_RUNS[name]({ ldflags: values['go-ldflags'], cgoLdflags: values['cgo-ldflags'] }).filter((run) => run.id.includes(runText)).map((run) => discoverGo({ ...run, list: goTestList(run), cwd: ROOT, buildDir, write, concurrency, timeoutMs: TEST_TIMEOUT_MS })))
    : Promise.resolve([]));
  // The Rust runs of the selected Rust hosts; a run that serves both builds and runs once.
  // A run of a workbench runs on the platforms of its host and runs only the declared tests of its host-call test target.
  const rustSelected = RUST_RUNS.filter((entry) => entry.id.includes(runText) && entry.hosts.some((host) => selectedHosts.includes(host))
    && (entry.platforms === undefined || entry.platforms.includes(CURRENT_PLATFORM)))
    .map((entry) => (entry.workbench === undefined ? entry : { ...entry, contractTests: workbenchContractTestNames(entry.workbench) }));
  const rustRuns = rustSelected.length > 0
    ? runRustRuns({ runs: rustSelected, cwd: ROOT, write, concurrency, timeoutMs: TEST_TIMEOUT_MS, selected })
    : Promise.resolve({ found: [], results: new Map() });
  const [wailsFound, mygoFound, rust] = await allEnded([discoverRuns('wailsv3'), discoverRuns('mygo'), rustRuns]);
  const rustOf = (host) => rust.found.filter((entry) => runHosts(entry.id).includes(host));
  const found = { wailsv3: wailsFound, mygo: mygoFound, tauriv2: rustOf('tauriv2'), gpuikit: rustOf('gpuikit') };
  const goItems = [...wailsFound, ...mygoFound].flatMap((entry) => entry.tests).filter(selected);
  // A scoped run shows the tests it ran; the contract audit needs every test, so it belongs to the full run.
  if (only !== null && goItems.length + rust.results.size === 0) throw new Error(`no test name contains ${JSON.stringify(only)}`);
  const results = new Map(rust.results);
  if (goItems.length > 0) {
    const scope = only === null ? '' : ` (scoped by ${JSON.stringify(only)}; no contract audit)`;
    write(`RUN  ${goItems.length} Go tests with ${concurrency} at once, each limited to ${TEST_TIMEOUT_MS / 1000}s${scope}`);
    for (const [name, result] of (await runTests({ tests: goItems, concurrency, write })).results) results.set(name, result);
  }
  if (only !== null) {
    write(`SKIP the checks of the Go packages after their tests: a run scoped by ${JSON.stringify(only)} does not run every test`);
    return [...results.values()].every((result) => result.status === 'pass') ? 0 : 1;
  }
  // The check of each Go test package runs once after its tests (runGoPackageChecks of test-discovery.mjs).
  const checked = {};
  for (const name of ['wailsv3', 'mygo'].filter((host) => selectedHosts.includes(host))) {
    checked[name] = await runGoPackageChecks({ checks: found[name].flatMap((entry) => entry.checks), results, concurrency, write });
  }
  const hosts = [];
  for (const name of selectedHosts) {
    const own = found[name].flatMap((entry) => entry.tests);
    const { language, tests, errors: sourceErrors } = parseHostSources(name, RUST_HOSTS.includes(name) ? own : []);
    // default: the Rust runs have no package checks.
    const errors = [...found[name].flatMap((entry) => entry.failures), ...sourceErrors, ...(checked[name] ?? [])];
    for (const item of own) {
      if (results.get(item.name).status === 'timeout') errors.push(`${item.name} exceeded its limit of ${TEST_TIMEOUT_MS / 1000}s`);
    }
    hosts.push({ name, language, tests: [...tests, ...nativeTests()], errors, items: own, runs: [...groupResults(own, results).values()] });
  }
  const selectedForAudit = values.host === undefined ? HOSTS : selectedHosts;
  const { errors, covered } = auditHostContract(cases, hosts, { selectedHosts: selectedForAudit });
  for (const host of hosts) {
    const required = [...cases.values()].filter((contract) => contract.hosts.includes(host.name) && contract.platforms.includes(CURRENT_PLATFORM)).length;
    process.stdout.write(`${host.name}: ${covered.get(host.name).size} of ${required} contract cases pass; ${host.tests.length} tests\n`);
  }
  if (errors.length > 0) {
    process.stderr.write(`Host contract check failed: ${errors.length} issue(s)\n${errors.map((error) => `- ${error}`).join('\n')}\n`);
    return 1;
  }
  if (values.host !== undefined) process.stdout.write(`Host contract check passed: ${covered.get(values.host).size} ${values.host} contract cases; cross-host parity was not run\n`);
  else process.stdout.write(`Host contract check passed: ${cases.size} contract cases\n`);
  return 0;
}

if (import.meta.main) {
  main(process.argv.slice(2)).then((code) => { process.exitCode = code; }, (error) => {
    process.stderr.write(`${error.message}\n`);
    process.exitCode = 1;
  });
}
