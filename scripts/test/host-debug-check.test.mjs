// Verifies that the check of the debug build compiles what the debug apps compile, and its connection to check-host-files.
import test from "node:test";
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { spawnSync } from "node:child_process";

const root = resolve(import.meta.dirname, "../..");
// SYSTEM selects the commands of a system on any host, so each system's debug configuration is checked on every system.
const systems = ["Darwin", "Linux"];
const frontends = ["copy-frontend-wailsv3", "copy-frontend-tauriv2", "copy-frontend-mygo", "copy-frontend-gpuikit"];

function dryRun(system, target, ...skipped) {
  const options = ["build-native", ...skipped].flatMap((name) => ["-o", name]);
  const result = spawnSync("make", ["-n", ...options, `SYSTEM=${system}`, target], { cwd: root, encoding: "utf8", timeout: 20000 });
  assert.ifError(result.error);
  assert.equal(result.status, 0, `${system} ${target}:\n${result.stderr}`);
  return result.stdout;
}

// The Go configuration of the build command of `module` in `output`: whether it disables cgo, and its build tags.
function goBuild(output, module) {
  const line = output.split("\n").find((text) => text.includes(`go build -C ${module} `));
  assert.ok(line, `${module} has no go build command:\n${output}`);
  const tags = line.match(/ -tags "([^"]+)"/);
  assert.ok(tags, `the go build command of ${module} names no tags: ${line}`);
  return { cgo: !/(^|\s)CGO_ENABLED=0\s/.test(line), tags: tags[1] };
}

function debugConfiguration(system) {
  const tauri = dryRun(system, "build-tauriv2", "copy-frontend-tauriv2").match(/cargo build --locked -p sok-tauriv2 --features (\S+)/);
  const gpuikit = dryRun(system, "build-gpuikit", "copy-frontend-gpuikit").match(/cargo build --locked -p sok-gpuikit --features (\S+)/);
  assert.ok(tauri, "build-tauriv2 names its features");
  assert.ok(gpuikit, "build-gpuikit names its features");
  const wails = dryRun(system, "build-wailsv3", "copy-frontend-wailsv3");
  const mygo = dryRun(system, "build-mygo", "copy-frontend-mygo");
  const wailsApplication = goBuild(wails, "apps/wailsv3");
  const mygoApplication = goBuild(mygo, "apps/mygo");
  // The Go host library and the Wails framework adapter compile into the Wails application, the mygo framework adapter into the mygo
  // application, and the sok command line as the Wails application folder builds it.
  const modules = {
    "apps/wailsv3": wailsApplication, "packages/host/go": wailsApplication, "packages/host/wailsv3": wailsApplication,
    "apps/mygo": mygoApplication, "packages/host/mygo": mygoApplication, "packages/sok/go": goBuild(wails, "packages/sok/go"),
  };
  return { features: tauri[1], gpuikitFeatures: gpuikit[1], modules };
}

function assertCompilesDebugConfiguration(system, output) {
  const { features, gpuikitFeatures, modules } = debugConfiguration(system);
  assert.ok(
    output.includes(`cargo check --locked --tests -p soksak-sok -p soksak-host -p soksak-host-tauriv2 -p sok-tauriv2 --features ${features}`),
    output,
  );
  // F1136-6: the GPUI framework adapter and the gpuikit application compile with the features of the gpuikit debug bundle.
  assert.ok(
    output.includes(`cargo check --locked --tests -p soksak-sok -p soksak-host-gpuikit -p sok-gpuikit --features ${gpuikitFeatures}`),
    output,
  );
  for (const [module, { cgo, tags }] of Object.entries(modules)) {
    const line = output.split("\n").find((text) => text.includes(`go vet -C ${module} `));
    assert.ok(line, `${system}: ${module} has no go vet command:\n${output}`);
    assert.ok(line.includes(`go vet -C ${module} -tags "${tags}" ./src/...`), `${system}: ${module} is not vetted with the tags "${tags}": ${line}`);
    assert.equal(!/(^|\s)CGO_ENABLED=0\s/.test(line), cgo, `${system}: ${module} is not vetted ${cgo ? "with" : "without"} cgo: ${line}`);
  }
}

test("the debug check compiles the features and tags of the debug apps", { timeout: 60000 }, () => {
  for (const system of systems) assertCompilesDebugConfiguration(system, dryRun(system, "check-host-debug", ...frontends));
});

test("check-host-files runs the debug check", { timeout: 60000 }, () => {
  for (const system of systems) assertCompilesDebugConfiguration(system, dryRun(system, "check-host-files", ...frontends));
});

test("the debug check builds the native test library that the compiled tests link", { timeout: 60000 }, () => {
  // On macOS the Go host tests also load the callback fixtures, which exist only for macOS.
  assert.match(dryRun("Darwin", "check-host-debug", ...frontends), /build-host-test build-host-callback-abi build-host-callback-worker$/m);
  assert.match(dryRun("Linux", "check-host-debug", ...frontends), /^(?:\S*\/)?make -C packages\/native \S+ build-host-test$/m);
});
