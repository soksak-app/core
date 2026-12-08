// Checks the macOS minimum that the Makefile declares on every system (docs/spec/hosts.md#packagesnative): the Makefile exports it to
// every recipe, the reading of a command finds a missing setting, and the native library and the process identity package compile for
// it and declare it. Go's selected CGO0 profile needs its public internal-linker -macos minimum; a cgo profile needs CGO_CFLAGS and
// -extldflags. Mixed host runs need both. Rust reads MACOSX_DEPLOYMENT_TARGET for its link and its cc crate compiles; the Makefile
// exports it to every recipe, because the make of Windows runs a recipe through cmd.exe, which runs no variable assignment of sh before a
// command (docs/operations/examples.md). The check of every command of every make target is platform/unix/macos-minimum-commands.test.mjs.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, sep } from "node:path";
import test from "node:test";
import { macosMinimum } from "../macos-minimum.mjs";
import { cgoFreeTargets, commandsOf, lines, makeTargets, missing, PROBE, recipeDeployment, root } from "./support/macos-minimum-commands.mjs";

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

// A target that exports CGO_ENABLED=0 to its recipe builds its Go commands without cgo, as a command line that sets it does: the
// internal linker of Go links them, so they need -macos and neither CGO_CFLAGS nor -extldflags.
test("a Go command of a target that exports CGO_ENABLED=0 needs the internal flag of the minimum and no cgo setting", () => {
  assert.ok(cgoFreeTargets().has("create-test-certificates"), "create-test-certificates exports CGO_ENABLED=0");
  assert.ok(!cgoFreeTargets().has("build-wailsv3"));
  const command = 'go run -C scripts/create-test-certificates . "/tmp"';
  assert.deepEqual(missing(command, PROBE, { exported: PROBE, cgoFree: true }).absent, [`-macos=${PROBE}`]);
  assert.deepEqual(missing(`go run -C scripts/create-test-certificates -ldflags "-macos=${PROBE}" . "/tmp"`, PROBE, { exported: PROBE, cgoFree: true }).absent, []);
  assert.deepEqual(missing(command, PROBE, { exported: PROBE }).absent,
    [`CGO_CFLAGS with -mmacosx-version-min=${PROBE}`, `-extldflags=-mmacosx-version-min=${PROBE}`]);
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
