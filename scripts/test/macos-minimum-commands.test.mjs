// Checks that every Go and Rust command of the make targets compiles and links for the one macOS minimum that `MACOS_MINIMUM`
// of the Makefile declares, and that the native library reads that declaration (docs/spec/hosts.md#packagesnative). `make -n`
// expands each target with every other target taken as up to date, so the check reads the commands that the target itself runs,
// and a minimum given on the command line replaces the declared one, so a command that writes a version of its own is found.
// Go's selected CGO0 profile needs its public internal-linker -macos minimum;
// a cgo profile needs CGO_CFLAGS and -extldflags. Mixed host runs need both.
// Rust reads MACOSX_DEPLOYMENT_TARGET for its link and its cc crate compiles; the Makefile exports it to every recipe, because the make
// of Windows runs a recipe through cmd.exe, which runs no variable assignment of sh before a command (docs/operations/examples.md).
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, sep } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { macosMinimum } from "../macos-minimum.mjs";
import { currentSystem } from "../platform/platform.js";

const root = fileURLToPath(new URL("../../", import.meta.url));
// A version that no file declares, so a command that carries it takes it from the variable.
const PROBE = "99.7";

/** The targets of the rules of the Makefile, in the order of the file. */
function makeTargets() {
  const names = [];
  for (const line of readFileSync(join(root, "Makefile"), "utf8").split("\n")) {
    const match = /^([A-Za-z0-9][A-Za-z0-9_.-]*):(?![=])/.exec(line);
    if (match && !names.includes(match[1])) names.push(match[1]);
  }
  return names;
}

/**
 * The commands that `make -n` prints for `target` on macOS, each continued line joined. `-i` keeps a recipe line that make runs
 * under -n, a line that calls $(MAKE), from ending the expansion when it fails. `SYSTEM=Darwin` selects the Go flags of macOS on
 * every system that runs the check.
 */
function commandsOf(target, targets, variables) {
  const others = targets.filter((name) => name !== target).flatMap((name) => ["-o", name]);
  const result = spawnSync("make", ["-n", "-i", ...others, "SYSTEM=Darwin", ...variables, target], { cwd: root, encoding: "utf8", timeout: 30000 });
  assert.ifError(result.error);
  return lines(result.stdout);
}

/** The lines of the output of `make -n`, each continued line joined; the make of Windows ends each line with \r\n. */
function lines(output) {
  return output.replace(/\\\r?\n/g, " ").split(/\r?\n/);
}

// The make file of macOS finds cargo with `command -v` of sh while make reads it, which the make of Windows cannot run, so a Cargo
// command of macOS that make prints on Windows names no program; the check of every command runs on macOS and Linux.
const NO_MACOS_CARGO = currentSystem() === "win32" && "the make file of macOS finds cargo with command -v of sh, which the make of Windows does not run";

const GO_COMMAND = /(?:^|[\s;&|(])go(?: -C \S+)? (build|test|run|vet)\b/;
const RUST_COMMAND = /(?:^|[\s;&|(])(?:\S*\/)?cargo (build|test|check|clippy|bench|run|doc)\b/;

/** The toolchains that a command line runs, and whether its Go programs link: a go command or a runner script of the repository. */
function toolchains(line) {
  // A line that prints the name of a step runs no command.
  if (/^\s*echo /.test(line)) return { go: false, goLink: false, rust: false };
  // The static check of the host contracts reads the test sources and lists the Go packages; it compiles and links nothing.
  if (/scripts\/test-hosts\.mjs\b.*--static\b/.test(line)) return { go: false, goLink: false, rust: false };
  const go = GO_COMMAND.exec(line);
  const goRunner = /scripts\/(?:go-tests\.mjs|benchmarks\.mjs go )/.test(line) || (/scripts\/test-hosts\.mjs/.test(line) && !/--host (?:tauriv2|gpuikit)/.test(line));
  const rustRunner = /scripts\/(?:rust-tests\.mjs|benchmarks\.mjs cargo )/.test(line)
    || (/scripts\/test-hosts\.mjs/.test(line) && !/--host (?:wailsv3|mygo)/.test(line));
  const languages = /scripts\/language-test-adapters\.mjs/.test(line);
  // A Go build whose GOOS names Windows or Linux compiles and links nothing for macOS, so the macOS minimum does not apply to it.
  const otherSystem = /\bGOOS=(?:windows|linux)\b/.test(line);
  const hostRunner = /scripts\/test-hosts\.mjs/.test(line);
  const mygo = hostRunner && /--host(?:=|\s+)mygo\b/.test(line);
  const wails = hostRunner && /--host(?:=|\s+)wailsv3\b/.test(line);
  const mixed = hostRunner && !/--host(?:=|\s+)(?:wailsv3|mygo|tauriv2|gpuikit)\b/.test(line);
  const cgoFree = /\bCGO_ENABLED=0\b/.test(line) || mygo;
  const linksGo = !otherSystem && ((go !== null && go[1] !== "vet") || goRunner);
  return {
    go: !otherSystem && (go !== null || goRunner || languages),
    // The Go case of the language test cases is a package without cgo, which the Go linker links itself.
    goLink: linksGo,
    goInternal: linksGo && (mixed || cgoFree && !wails),
    goCgo: !otherSystem && !languages && (go !== null || goRunner) && (mixed || wails || !cgoFree),
    rust: RUST_COMMAND.test(line) || rustRunner || languages,
  };
}

/**
 * The value of MACOSX_DEPLOYMENT_TARGET in the environment of a recipe of the Makefile with the make variables `variables`, while the
 * caller's environment holds 10.9; `undefined` when the recipe receives none.
 */
function recipeDeployment(variables) {
  // The probe is a makefile read after the Makefile, because the make of macOS, GNU Make 3.81, takes no --eval; the Makefile stays
  // the first makefile, whose folder make/platform/platform.mk reads.
  const probe = mkdtempSync(join(tmpdir(), "macos-minimum-probe-"));
  writeFileSync(join(probe, "probe.mk"), "print-deployment: ; @node -p process.env.MACOSX_DEPLOYMENT_TARGET\n");
  let result;
  try {
    result = spawnSync("make", ["-s", "--no-print-directory", "-f", "Makefile", "-f", join(probe, "probe.mk"), "SYSTEM=Darwin", ...variables, "print-deployment"],
      { cwd: root, encoding: "utf8", timeout: 30000, env: { ...process.env, MACOSX_DEPLOYMENT_TARGET: "10.9" } });
  } finally {
    rmSync(probe, { recursive: true, force: true });
  }
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}

/**
 * The missing settings of a command line for the minimum `version`. `exported` is the deployment target that the Makefile exports to
 * the environment of every recipe, which a command line then does not set itself.
 */
function missing(line, version, { exported } = {}) {
  const uses = toolchains(line);
  const absent = [];
  const deployment = `MACOSX_DEPLOYMENT_TARGET=${version} `;
  if ((uses.go || uses.rust) && exported !== version && !line.includes(deployment)) absent.push(deployment.trim());
  if (uses.goCgo && !new RegExp(`CGO_CFLAGS="[^"]*-mmacosx-version-min=${version.replace(".", "\\.")}[ "]`).test(line)) {
    absent.push(`CGO_CFLAGS with -mmacosx-version-min=${version}`);
  }
  if (uses.goLink && uses.goCgo && !line.includes(`-extldflags=-mmacosx-version-min=${version}`)) absent.push(`-extldflags=-mmacosx-version-min=${version}`);
  if (uses.goInternal && !new RegExp(`(?:^|[\\s'"=])-macos=${version.replace(".", "\\.")}(?=$|[\\s'"])`).test(line)) absent.push(`-macos=${version}`);
  return { uses, absent };
}

test("every Go and Rust command of a make target compiles and links for the declared macOS minimum", { timeout: 300000, skip: NO_MACOS_CARGO }, () => {
  const targets = makeTargets();
  const failures = [];
  const seen = new Set();
  const exported = recipeDeployment([`MACOS_MINIMUM=${PROBE}`]);
  for (const target of targets) {
    for (const line of commandsOf(target, targets, [`MACOS_MINIMUM=${PROBE}`])) {
      const { uses, absent } = missing(line, PROBE, { exported });
      if (uses.go) seen.add(`${target} go`);
      if (uses.rust) seen.add(`${target} rust`);
      if (absent.length > 0) failures.push(`${target}: ${line.trim()}\n    lacks ${absent.join(", ")}`);
      // A Cargo command takes the exported deployment target and sets no variable before itself, which cmd.exe would not run.
      if (uses.rust && !uses.go && /(?:^|[\s;&|(@])MACOSX_DEPLOYMENT_TARGET=/.test(line)) {
        failures.push(`${target}: ${line.trim()}\n    sets MACOSX_DEPLOYMENT_TARGET before its command`);
      }
    }
  }
  // The expansion reads the commands: the application builds, the host contract run and the language cases run Go and Rust.
  for (const entry of ["build-wailsv3 go", "build-mygo go", "build-tauriv2 rust", "test-hosts go", "test-hosts rust", "test-mygo go", "repeat-go go", "repeat-rust rust", "test-language rust"]) {
    assert.ok(seen.has(entry), `the expansion found no command of ${entry}: ${[...seen].join(", ")}`);
  }
  assert.deepEqual(failures, [], `commands that do not apply MACOS_MINIMUM=${PROBE}:\n${failures.join("\n")}`);
});

test("the Makefile exports the declared macOS minimum to the environment of every recipe over the caller's value", { timeout: 60000 }, () => {
  assert.equal(recipeDeployment([]), macosMinimum());
  assert.equal(recipeDeployment([`MACOS_MINIMUM=${PROBE}`]), PROBE);
});

test("a command needs no deployment assignment of its own when the Makefile exports the minimum", () => {
  assert.deepEqual(missing("cargo build --locked -p soksak-sok", PROBE, { exported: PROBE }).absent, []);
  assert.ok(missing("cargo build --locked -p soksak-sok", PROBE, { exported: "14.4" }).absent.includes(`MACOSX_DEPLOYMENT_TARGET=${PROBE}`));
});

test("a Go build whose GOOS names another system than macOS needs no macOS minimum", () => {
  assert.deepEqual(missing("GOOS=linux go build -tags diagnostics ./src/...", PROBE).absent, []);
  assert.deepEqual(missing("CGO_ENABLED=0 GOOS=linux go build -C apps/mygo -o /dev/null ./src", PROBE).absent, []);
  assert.deepEqual(missing("GOOS=windows go build ./src/...", PROBE).absent, []);
  assert.ok(missing("go build -C apps/wailsv3 -o /dev/null ./src", PROBE).absent.includes(`MACOSX_DEPLOYMENT_TARGET=${PROBE}`));
  assert.ok(missing("GOOS=darwin go build ./src/...", PROBE).absent.includes(`MACOSX_DEPLOYMENT_TARGET=${PROBE}`));
});

test("CGO0 minimum verification requires the exact internal flag rather than cgo settings or an arbitrary generic flag", () => {
  const command = `CGO_ENABLED=0 MACOSX_DEPLOYMENT_TARGET=${PROBE} go build -ldflags`;
  assert.deepEqual(missing(`${command} "-macos=${PROBE}" ./src`, PROBE).absent, []);
  for (const flags of ["-s -w", "-macos=13.0", `-extldflags=-mmacosx-version-min=${PROBE}`]) {
    assert.ok(missing(`${command} "${flags}" ./src`, PROBE).absent.includes(`-macos=${PROBE}`), flags);
  }
  const mygo = `MACOSX_DEPLOYMENT_TARGET=${PROBE} node scripts/test-hosts.mjs --host mygo`;
  assert.deepEqual(missing(`${mygo} --go-ldflags="-macos=${PROBE}"`, PROBE).absent, []);
  assert.ok(missing(`${mygo} --go-ldflags="-macos=13.0"`, PROBE).absent.includes(`-macos=${PROBE}`));
});

test("mixed host minimum verification requires both internal and external linker profiles", () => {
  const command = `MACOSX_DEPLOYMENT_TARGET=${PROBE} CGO_CFLAGS="-mmacosx-version-min=${PROBE}" node scripts/test-hosts.mjs`;
  const internal = `--go-ldflags="-macos=${PROBE}"`;
  const external = `--cgo-ldflags="-extldflags=-mmacosx-version-min=${PROBE}"`;
  assert.deepEqual(missing(`${command} ${internal} ${external}`, PROBE).absent, []);
  assert.ok(missing(`${command} ${external}`, PROBE).absent.includes(`-macos=${PROBE}`));
  assert.ok(missing(`${command} ${internal}`, PROBE).absent.includes(`-extldflags=-mmacosx-version-min=${PROBE}`));
});

test("portable repeat-go forwards the explicitly selected internal macOS minimum", { timeout: 30000 }, () => {
  const lines = commandsOf("repeat-go", makeTargets(), [`MACOS_MINIMUM=${PROBE}`, "GO_LDFLAGS=$(GO_INTERNAL_LINK)", "PACKAGE=./packages/host/mygo/tests", "COUNT=1"]);
  const command = lines.find((line) => line.includes("node scripts/go-tests.mjs"));
  assert.ok(command, "repeat-go declares no maintained Go runner command");
  assert.match(command, /--ldflags=['"]-macos=99\.7['"]/);
});

test("the native library compiles and declares in its pkg-config file the macOS minimum of the Makefile", { timeout: 60000 }, () => {
  const expand = (variables) => {
    // SYSTEM=Darwin selects the macOS build target on any system that runs the check.
    const result = spawnSync("make", ["-n", "-B", "-C", "packages/native", "SYSTEM=Darwin", ...variables, "build"], { cwd: root, encoding: "utf8", timeout: 30000 });
    assert.ifError(result.error);
    assert.equal(result.status, 0, result.stderr);
    return lines(result.stdout);
  };
  for (const [variables, version] of [[[], macosMinimum(root)], [[`MACOS_MINIMUM=${PROBE}`], PROBE]]) {
    const lines = expand(variables);
    const clang = lines.filter((line) => /^clang /.test(line));
    assert.ok(clang.length > 0, lines.join("\n"));
    for (const line of clang) assert.ok(line.includes(` -mmacosx-version-min=${version} `), `${line}\n  does not compile for ${version}`);
    const pkgconfig = lines.filter((line) => line.includes("soksak-darwin.pc"));
    assert.ok(pkgconfig.some((line) => line.includes(`-mmacosx-version-min=${version}`)), `the pkg-config file does not declare ${version}:\n${pkgconfig.join("\n")}`);
  }
});

/**
 * The clang lines and the pkg-config lines that `make -n -B build` prints in `folder` for macOS, which must succeed. `SYSTEM=Darwin`
 * selects the macOS build of the package on every system that runs the check.
 */
function processIdentityBuild(folder, variables) {
  const result = spawnSync("make", ["-n", "-B", "-C", folder, "SYSTEM=Darwin", ...variables, "build"], { cwd: root, encoding: "utf8", timeout: 30000 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  const printed = lines(result.stdout);
  const clang = printed.filter((line) => /^clang /.test(line));
  assert.ok(clang.length > 0, printed.join("\n"));
  return { clang, pkgconfig: printed.filter((line) => line.includes("Cflags:")) };
}

function assertBuildsFor({ clang, pkgconfig }, version) {
  for (const line of clang) assert.ok(line.includes(` -mmacosx-version-min=${version}`), `${line}\n  does not compile for ${version}`);
  assert.ok(pkgconfig.length === 1 && pkgconfig[0].includes(`-mmacosx-version-min=${version}`), `the pkg-config file does not declare ${version}:\n${pkgconfig.join("\n")}`);
}

/**
 * A copy of the process identity package in `<folder>/packages/process-identity` below a Makefile of the repository with `makefile`
 * and the make file make/platform/platform.mk of the repository, which selects the make file of the system of the package.
 */
function processIdentityCopy(t, makefile) {
  const folder = mkdtempSync(join(tmpdir(), "soksak-process-identity-minimum-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  const copy = join(folder, "packages/process-identity");
  for (const part of ["Makefile", "include", "make", "src"]) cpSync(join(root, "packages/process-identity", part), join(copy, part), { recursive: true });
  cpSync(join(root, "make/platform/platform.mk"), join(folder, "make/platform/platform.mk"));
  writeFileSync(join(folder, "Makefile"), makefile);
  return copy;
}

test("the process identity package compiles and declares the macOS minimum that its caller passes, and alone the one of the Makefile of the repository", { timeout: 60000 }, (t) => {
  assertBuildsFor(processIdentityBuild("packages/process-identity", []), macosMinimum(root));
  assertBuildsFor(processIdentityBuild("packages/process-identity", [`MACOS_MINIMUM=${PROBE}`]), PROBE);
  // Alone, below a Makefile of the repository that declares another version, the package reads that version.
  assertBuildsFor(processIdentityBuild(processIdentityCopy(t, "MACOS_MINIMUM = 98.6\n"), []), "98.6");
  const undeclared = processIdentityCopy(t, "# no minimum\n");
  const result = spawnSync("make", ["-n", "-C", undeclared, "SYSTEM=Darwin", "build"], { cwd: root, encoding: "utf8", timeout: 30000 });
  assert.notEqual(result.status, 0, result.stdout);
  assert.match(result.stderr, /Makefile declares no MACOS_MINIMUM = <macOS version>/, result.stderr);
});

test("the native library passes its macOS minimum to the build of the process identity package", { timeout: 60000 }, () => {
  // `make -n` runs the recipe line of $(MAKE), so the expansion holds the commands of the package build. The sub-make receives
  // SYSTEM=Darwin of the command line, so both Makefiles select their macOS build on every system that runs the check. The rule
  // names the library with $(abspath), whose separator is / on every system, the make of Windows included, so the goal is written
  // with / as well.
  const library = join(root, "packages/process-identity/lib/libsoksak-process-identity.a").replaceAll(sep, "/");
  const result = spawnSync("make", ["-n", "-B", "-C", "packages/native", "SYSTEM=Darwin", `MACOS_MINIMUM=${PROBE}`, library], { cwd: root, encoding: "utf8", timeout: 30000 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, result.stderr);
  const printed = lines(result.stdout);
  const clang = printed.filter((line) => /^clang /.test(line) && line.includes("process_identity"));
  assert.ok(clang.length > 0, printed.join("\n"));
  assertBuildsFor({ clang, pkgconfig: printed.filter((line) => line.includes("Cflags:")) }, PROBE);
});
