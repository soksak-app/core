// The reading of the make targets and their commands for the declared macOS minimum that the macOS minimum tests share
// (docs/spec/hosts.md#packagesnative): `make -n` expands each target with every other target taken as up to date, and a minimum given on
// the command line replaces the declared one, so a command that writes a version of its own is found.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../../../", import.meta.url));
// A version that no file declares, so a command that carries it takes it from the variable.
export const PROBE = "99.7";

/** The targets of the rules of the Makefile, in the order of the file. */
export function makeTargets() {
  const names = [];
  for (const line of readFileSync(join(root, "Makefile"), "utf8").split("\n")) {
    const match = /^([A-Za-z0-9][A-Za-z0-9_.-]*):(?![=])/.exec(line);
    if (match && !names.includes(match[1])) names.push(match[1]);
  }
  return names;
}

/** The targets of the Makefile whose rules export CGO_ENABLED=0 to their recipes, so their Go commands build without cgo. */
export function cgoFreeTargets() {
  const names = new Set();
  for (const line of readFileSync(join(root, "Makefile"), "utf8").split(/\r?\n/)) {
    const match = /^([A-Za-z0-9][A-Za-z0-9_. -]*):\s*export\s+CGO_ENABLED\s*:?=\s*0\s*$/.exec(line);
    if (match) for (const name of match[1].trim().split(/\s+/)) names.add(name);
  }
  return names;
}

/**
 * The commands that `make -n` prints for `target` on macOS, each continued line joined. `-i` keeps a recipe line that make runs
 * under -n, a line that calls $(MAKE), from ending the expansion when it fails. `SYSTEM=Darwin` selects the Go flags of macOS on
 * every system that runs the check.
 */
export function commandsOf(target, targets, variables) {
  const others = targets.filter((name) => name !== target).flatMap((name) => ["-o", name]);
  const result = spawnSync("make", ["-n", "-i", ...others, "SYSTEM=Darwin", ...variables, target], { cwd: root, encoding: "utf8", timeout: 30000 });
  assert.ifError(result.error);
  return lines(result.stdout);
}

/** The lines of the output of `make -n`, each continued line joined; the make of Windows ends each line with \r\n. */
export function lines(output) {
  return output.replace(/\\\r?\n/g, " ").split(/\r?\n/);
}

const GO_COMMAND = /(?:^|[\s;&|(])go(?: -C \S+)? (build|test|run|vet)\b/;
const RUST_COMMAND = /(?:^|[\s;&|(])(?:\S*\/)?cargo (build|test|check|clippy|bench|run|doc)\b/;

/** The toolchains that a command line runs, and whether its Go programs link: a go command or a runner script of the repository. */
function toolchains(line, exportedCgoFree = false) {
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
  const cgoFree = /\bCGO_ENABLED=0\b/.test(line) || exportedCgoFree || mygo;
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
export function recipeDeployment(variables) {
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
 * the environment of every recipe, which a command line then does not set itself; `cgoFree` tells that the target of the line exports
 * CGO_ENABLED=0 to its recipe.
 */
export function missing(line, version, { exported, cgoFree = false } = {}) {
  const uses = toolchains(line, cgoFree);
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
