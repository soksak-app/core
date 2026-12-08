// Checks of the make files of macOS that need sh and pkg-config, which macOS and Linux have and a plain Windows does not provide: the
// pkg-config files that packages/native generates follow a moved workspace and are not rewritten when their content is the same, and
// the Cargo commands of the release builds and of the Tauri builds of macOS, whose make file finds cargo with `command -v` of sh while
// make reads it, and the native contract checks of test-native, which build the native test libraries that the make file of Windows
// does not build. The make file of Windows refuses the release builds, because no Windows release executable is specified
// (make/platform/windows/windows.mk). Its folder declares this test for macOS and Linux.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { assertGpuikitFeatures, NO_PLUGIN_REPOSITORY } from "../../support/native-make.mjs";

const makefile = fileURLToPath(new URL("../../../../packages/native/Makefile", import.meta.url));
const workspace = fileURLToPath(new URL("../../../../", import.meta.url));

function pkgconfigFixture(t) {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "soksak-pkgconfig-")));
  t.after(() => rmSync(dir, { recursive: true }));
  const before = join(dir, "before/packages/native");
  mkdirSync(join(before, "include"), { recursive: true });
  copyFileSync(makefile, join(before, "Makefile"));
  // The native Makefile reads the macOS minimum from the Makefile of the repository, and make/platform/platform.mk of the
  // repository selects the make file of the system of the native library.
  copyFileSync(join(workspace, "Makefile"), join(dir, "before/Makefile"));
  cpSync(join(workspace, "make/platform/platform.mk"), join(dir, "before/make/platform/platform.mk"));
  cpSync(join(workspace, "packages/native/make"), join(before, "make"), { recursive: true });
  // The pkg-config files soksak-darwin and soksak-host-test describe the macOS artifacts, so `SYSTEM=Darwin` selects their rules on
  // every system that runs the check.
  const generate = (directory, packages = ["soksak-darwin"]) => execFileSync("make", ["-C", directory, "SYSTEM=Darwin",
    ...packages.map((name) => join(directory, `build/${name}.pc`))], { encoding: "utf8" });
  return { dir, before, generate };
}

test("generated pkg-config file follows a relocated workspace", { timeout: 10000 }, (t) => {
  const { dir, before, generate } = pkgconfigFixture(t);
  generate(before);

  renameSync(join(dir, "before"), join(dir, "after"));
  const after = join(dir, "after/packages/native");
  const pc = join(after, "build/soksak-darwin.pc");
  generate(after);
  const written = statSync(pc).mtimeMs;
  const flags = execFileSync("pkg-config", ["--cflags", "--libs", "soksak-darwin"], {
    encoding: "utf8",
    env: { ...process.env, PKG_CONFIG_PATH: join(after, "build") },
  });
  const paths = (option) => flags.trim().split(/\s+/).filter((flag) => flag.startsWith(option)).map((flag) => flag.slice(2));
  assert.deepEqual(paths("-I"), [join(after, "include")], flags);
  assert.deepEqual(paths("-L"), [join(after, "build")], flags);
  assert.doesNotMatch(readFileSync(pc, "utf8"), /pcfiledir/);

  generate(after);
  assert.equal(statSync(pc).mtimeMs, written, "an unchanged pkg-config file was rewritten");
});

test("gpuikit release app and bundled CLI Cargo commands pass each feature list whole", { timeout: 10000 }, () => {
  assertGpuikitFeatures("build-gpuikit-release", ["DIAGNOSTIC_RELEASE=0.0.1"], "gpuikit,diagnostics");
  assertGpuikitFeatures("build-gpuikit-release", ["DIAGNOSTIC_RELEASE="], "gpuikit");
});

test("Tauri app and bundled CLI Cargo commands use the declared deployment target", { timeout: 10000 }, () => {
  // The deployment target is the macOS minimum of the bundles, so `SYSTEM=Darwin` selects the macOS builds on every system that
  // runs the check.
  for (const target of ["build-tauriv2", "build-tauriv2-release"]) {
    const output = execFileSync("make", ["-n", "-o", "build-native", "-o", "build", "-o", "copy-frontend-tauriv2", "SYSTEM=Darwin", target], {
      cwd: workspace,
      encoding: "utf8",
      env: { ...process.env, MACOSX_DEPLOYMENT_TARGET: "13.0" },
    });
    const cargo = output.split(/\r?\n/).filter((line) => /\bcargo(?:\.exe)? build\b.*-p (?:sok-tauriv2|soksak-sok)(?:\s|$)/.test(line));
    assert.equal(cargo.length, 2, `${target} must expand to one app build and one bundled CLI build:\n${output}`);
    // Each Cargo command takes the deployment target that the Makefile exports and sets no variable before itself
    // (docs/operations/examples.md).
    assert.match(cargo[0], /^(?:\S*\/)?cargo(?:\.exe)? build\b.*-p sok-tauriv2(?:\s|$)/, `${target} app build: ${cargo[0]}`);
    assert.match(cargo[1], /^(?:\S*\/)?cargo(?:\.exe)? build\b.*-p soksak-sok(?:\s|$)/, `${target} bundled CLI build: ${cargo[1]}`);
    for (const command of cargo) assert.match(command, /--locked/, `${target} does not preserve the Cargo.lock: ${command}`);
  }
  // The probe is a makefile read after the Makefile, because the make of macOS, GNU Make 3.81, takes no --eval; the Makefile stays
  // the first makefile, whose folder make/platform/platform.mk reads.
  const probe = mkdtempSync(join(tmpdir(), "native-pkgconfig-probe-"));
  writeFileSync(join(probe, "probe.mk"), "print-deployment: ; @node -p process.env.MACOSX_DEPLOYMENT_TARGET\n");
  let exported;
  try {
    exported = execFileSync("make", ["-s", "--no-print-directory", "-f", "Makefile", "-f", join(probe, "probe.mk"), "SYSTEM=Darwin", "print-deployment"], {
      cwd: workspace,
      encoding: "utf8",
      env: { ...process.env, MACOSX_DEPLOYMENT_TARGET: "13.0" },
    });
  } finally {
    rmSync(probe, { recursive: true, force: true });
  }
  assert.equal(exported.trim(), "14.4", "the Makefile exports no declared deployment target to its recipes");
});

test("native artifact variables follow relocation and preserve unchanged pkg-config files", { timeout: 10000 }, (t) => {
  const fixture = pkgconfigFixture(t);
  const { dir, before } = fixture;
  const generate = (directory) => fixture.generate(directory, ["soksak-darwin", "soksak-host-test"]);
  const artifacts = (directory) => {
    const result = {};
    for (const [pkg, variables] of [
      ["soksak-darwin", ["static_library", "dynamic_library"]],
      ["soksak-host-test", ["static_library", "dynamic_library", "callback_abi_library", "callback_worker_library"]],
    ]) {
      result[pkg] = {};
      for (const variable of variables) result[pkg][variable] = execFileSync("pkg-config", [`--variable=${variable}`, pkg], {
        encoding: "utf8", env: { ...process.env, PKG_CONFIG_PATH: join(directory, "build") },
      }).trim();
    }
    return result;
  };
  const expected = (directory) => ({
    "soksak-darwin": {
      static_library: join(directory, "build/libsoksak-darwin.a"),
      dynamic_library: join(directory, "build/mygo/libsoksak-darwin.dylib"),
    },
    "soksak-host-test": {
      static_library: join(directory, "build/host-tests/libhost_test.a"),
      dynamic_library: join(directory, "build/host-tests/dynamic/libhost_test.dylib"),
      callback_abi_library: join(directory, "build/libhost_callback_abi.dylib"),
      callback_worker_library: join(directory, "build/libhost_callback_worker.dylib"),
    },
  });
  generate(before);
  assert.deepEqual(artifacts(before), expected(before));
  renameSync(join(dir, "before"), join(dir, "after"));
  const after = join(dir, "after/packages/native");
  generate(after);
  assert.deepEqual(artifacts(after), expected(after));
  const files = ["soksak-darwin", "soksak-host-test"].map((name) => join(after, `build/${name}.pc`));
  const modified = files.map((file) => statSync(file).mtimeMs);
  for (const file of files) assert.ok(!readFileSync(file, "utf8").includes(before), `${file} retained the old workspace path`);
  generate(after);
  assert.deepEqual(files.map((file) => statSync(file).mtimeMs), modified, "unchanged artifact declarations were rewritten");
});

test("native contract checks use core-only frontend stages", { timeout: 10000 }, () => {
  // test-native runs the checks of packages/native in make processes of their own, which build the native test libraries.
  const output = execFileSync("make", ["-n", "-o", "build-native", "-o", "build-native-tests", "-o", "build-native-mygo", "-o", "build", "test-native"], {
    cwd: workspace, encoding: "utf8",
  });
  assert.match(output, /sok-copy-frontend src\/frontend --diagnostics/, output);
  assert.match(output, /test-hosts\.mjs/, output);
  assert.doesNotMatch(output, NO_PLUGIN_REPOSITORY, output);
});

test("native and host contract tests stage the frontend without resetting an application bundle", { timeout: 60000 }, () => {
  // A test run must not remove the executable of the debug app that window checks use. It only reads the plan and does not run it.
  // Both targets build the native test libraries, which the make file of Windows does not build.
  for (const target of ["test-native", "test-hosts"]) {
    const plan = execFileSync("make", ["-n", target], { cwd: workspace, encoding: "utf8" });
    assert.deepEqual(plan.split(/\r?\n/).filter((line) => /rm -rf \S*\.app\/Contents/.test(line)), [], `${target} removes an application bundle`);
  }
});
