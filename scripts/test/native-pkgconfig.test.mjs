// Checks the commands that the make files print for the native library and the hosts on every system. The pkg-config files that
// packages/native generates, and the release and Tauri builds of macOS, need sh and pkg-config, which a plain Windows does not provide;
// their checks are platform/unix/native-pkgconfig.test.mjs, which runs on macOS and Linux.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { macosMinimum } from "../macos-minimum.mjs";
import { assertGpuikitFeatures, NO_PLUGIN_REPOSITORY } from "./support/native-make.mjs";

const workspace = fileURLToPath(new URL("../../", import.meta.url));
// The declared macOS minimum as a regular expression.
const minimum = macosMinimum(workspace).replaceAll(".", "\\.");
// The make of Windows prints each line of `make -n` with \r\n and names cargo as cargo.exe, so the checks split the lines at /\r?\n/
// and read a Cargo command of either name (docs/spec/hosts.md#structure-checks).
const CARGO_BUILD = String.raw`\bcargo(?:\.exe)? build\b`;

test("gpuikit app and bundled CLI Cargo commands pass each feature list whole", { timeout: 10000 }, () => {
  assertGpuikitFeatures("build-gpuikit", [], "gpuikit,diagnostics,dev");
});

test("the sok build and workspace lint targets use the tracked Cargo lockfile", { timeout: 10000 }, () => {
  const sok = execFileSync("make", ["-n", "-o", "build-native", "build-sok"], {
    cwd: workspace, encoding: "utf8",
  });
  assert.match(sok, new RegExp(`${CARGO_BUILD} --locked -p soksak-sok`), sok);
  // The native test libraries are prerequisites of the lint, not its subject, as the native library is.
  const clippy = execFileSync("make", ["-n", "-o", "build-native", "-o", "build-native-tests", "-o", "build", "-o", "copy-frontend-tauriv2", "check-rust-clippy"], {
    cwd: workspace, encoding: "utf8",
  });
  const calls = clippy.split(/\r?\n/).filter((line) => /\bcargo(?:\.exe)? clippy\b/.test(line));
  assert.equal(calls.length, 2, clippy);
  for (const call of calls) assert.match(call, /cargo(?:\.exe)? clippy --locked/, call);
});


test("per-host checks build only the selected host and core frontend", { timeout: 10000 }, () => {
  for (const [host, target] of [["wailsv3", "test-wailsv3"], ["tauriv2", "test-tauriv2"]]) {
    // The native test libraries are prerequisites of the host checks, not their subject, as the native library is.
    const output = execFileSync("make", ["-n", "-o", "build-native", "-o", "build-native-tests", "-o", "build", target], {
      cwd: workspace, encoding: "utf8",
    });
    assert.match(output, new RegExp(`sok-copy-frontend src/frontend --diagnostics`), output);
    assert.match(output, new RegExp(`test-hosts\\.mjs --host ${host}`), output);
    assert.doesNotMatch(output, NO_PLUGIN_REPOSITORY, output);
    assert.doesNotMatch(output, new RegExp(`--host ${host === "wailsv3" ? "tauriv2" : "wailsv3"}`), output);
  }
});

test("the mygo application stages its view root, not a main page", { timeout: 10000 }, () => {
  // The release of the mygo application is a macOS bundle, and the make file of Windows states no release of a Windows executable, so
  // `SYSTEM=Darwin` selects the release build on every system that runs the check.
  for (const [target, flags, system] of [["copy-frontend-mygo", /sok-copy-frontend src\/frontend --no-main-page --diagnostics\r?$/m, []], ["build-mygo", /sok-copy-frontend src\/frontend --no-main-page --diagnostics\r?$/m, []], ["build-mygo-release", /sok-copy-frontend src\/frontend --no-main-page/, ["SYSTEM=Darwin"]]]) {
    const output = execFileSync("make", ["-n", "-o", "build-native", "-o", "build", ...system, target], { cwd: workspace, encoding: "utf8" });
    assert.match(output, flags, output);
  }
  const builds = (output, release = false) => {
    const commands = output.split(/\r?\n/).filter((line) => /\bgo build -C (?:apps\/mygo|packages\/sok\/go)\s/.test(line));
    assert.equal(commands.length, 2, `one application and one bundled CLI build are required:\n${output}`);
    for (const command of commands) {
      assert.match(command, new RegExp(`^CGO_ENABLED=0 MACOSX_DEPLOYMENT_TARGET=${minimum} go build `), command);
      assert.doesNotMatch(command, /-extldflags|CGO_CFLAGS|CGO_LDFLAGS/, command);
      const linkerArguments = [...command.matchAll(/(?:^|\s)-ldflags "([^"]*)"/g)];
      assert.equal(linkerArguments.length, 1, `the internal linker must receive the declared minimum: ${command}`);
      assert.equal((command.match(/(?:^|\s)-ldflags(?:=|\s)/g) ?? []).length, 1, command);
      const flags = linkerArguments[0][1].trim().split(/\s+/).sort();
      const expected = [`-macos=${macosMinimum(workspace)}`, ...(release ? ['-s', '-w'] : [])].sort();
      assert.deepEqual(flags, expected, `the cgo-free internal linker flags must preserve the minimum and release mode without an SDK override: ${command}`);
    }
    // Linker flags have their own exact assertions; keep the existing tag, source and bundle-path assertions independent of argument position.
    return commands.map((command) => command.replace(/(?:^|\s)-ldflags "[^"]*"/, ''));
  };
  // The mygo application bundle is built on macOS, so `SYSTEM=Darwin` selects the Go flags of macOS on every system that runs the check.
  const build = execFileSync("make", ["-n", "-o", "build-native", "-o", "build", "SYSTEM=Darwin", "build-mygo"], { cwd: workspace, encoding: "utf8" });
  const debug = builds(build);
  assert.match(debug[0], /go build -C apps\/mygo -tags "diagnostics dev" -o \S+\/Contents\/MacOS\/sok-mygo \.\/src$/, debug[0]);
  assert.match(debug[1], /go build -C packages\/sok\/go\s+-tags "diagnostics dev mygo" -o \S+\/Contents\/MacOS\/sok \.\/src\/cmd\/sok$/, debug[1]);
  for (const diagnostics of ["", "1"]) {
    const release = execFileSync("make", ["-n", "-o", "build-native", "-o", "build", "SYSTEM=Darwin", `DIAGNOSTIC_RELEASE=${diagnostics}`, "build-mygo-release"], { cwd: workspace, encoding: "utf8" });
    const commands = builds(release, true);
    const appTags = diagnostics ? String.raw`-tags diagnostics\s+` : '';
    const cliTags = diagnostics ? 'diagnostics mygo' : 'mygo';
    assert.match(commands[0], new RegExp(String.raw`go build -C apps/mygo -trimpath\s+${appTags}-o \S+/Contents/MacOS/sok-mygo \./src$`), commands[0]);
    assert.match(commands[1], new RegExp(String.raw`go build -C packages/sok/go -trimpath -tags "${cliTags}" -o \S+/Contents/MacOS/sok \./src/cmd/sok$`), commands[1]);
    if (!diagnostics) assert.doesNotMatch(commands[0], /-tags/, commands[0]);
  }
});

test("Rust clippy stages only the core frontend and builds no plugin repository", { timeout: 10000 }, () => {
  const output = execFileSync("make", ["-n", "-o", "build-native", "-o", "build-native-tests", "-o", "build", "check-rust-clippy"], {
    cwd: workspace, encoding: "utf8",
  });
  assert.match(output, /sok-copy-frontend src\/frontend --diagnostics/, output);
  assert.match(output, /cargo(?:\.exe)? clippy --locked/, output);
  assert.doesNotMatch(output, NO_PLUGIN_REPOSITORY, output);
});

test("native and paired host contract checks use core-only frontend stages", { timeout: 10000 }, () => {
  // The native contract checks of test-native are the case of platform/unix/native-pkgconfig.test.mjs, because test-native builds the
  // native test libraries that the make file of Windows does not build.
  const output = execFileSync("make", ["-n", "-o", "build-native", "-o", "build-native-tests", "-o", "build-native-mygo", "-o", "build", "test-hosts"], {
    cwd: workspace, encoding: "utf8",
  });
  assert.match(output, /sok-copy-frontend src\/frontend --diagnostics/, output);
  assert.match(output, /test-hosts\.mjs/, output);
  assert.doesNotMatch(output, NO_PLUGIN_REPOSITORY, output);
});

test("release host checks audit only their own optimized bundle", { timeout: 10000 }, () => {
  for (const [host, target, bundle] of [
    ["wailsv3", "check-release-wailsv3", "--wailsv3-bundle \"target/release/wailsv3/soksak.app\""],
    ["tauriv2", "check-release-tauriv2", "--tauriv2-bundle \"target/release/tauriv2/soksak.app\""],
    ["mygo", "check-release-mygo", "--mygo-bundle \"target/release/mygo/soksak.app\""],
  ]) {
    // The release checks read the macOS bundles and refuse Linux, so `SYSTEM=Darwin` selects them on every system that runs the check.
    const output = execFileSync("make", ["-n", "-o", "build-native", "-o", "build", "SYSTEM=Darwin", target], {
      cwd: workspace, encoding: "utf8",
    });
    assert.ok(output.includes(`check-release.mjs --host ${host} --macos-minimum ${macosMinimum(workspace)} ${bundle}`), output);
    for (const other of ["wailsv3", "tauriv2", "mygo"].filter((name) => name !== host)) {
      assert.doesNotMatch(output, new RegExp(`--${other}-bundle`), output);
    }
    assert.doesNotMatch(output, NO_PLUGIN_REPOSITORY, output);
  }
});
