import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { auditPlatformSelection, auditPlatformSource } from "../check-platform-files.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));

test("platform audit finds no selectors outside platform directories", { timeout: 30000 }, () => {
  const result = spawnSync(process.execPath, ["scripts/check-platform-files.mjs"], { cwd: root, encoding: "utf8" });
  const output = `${result.stdout}\n${result.stderr}`;
  assert.equal(result.status, 0, output);
  assert.match(output, /Platform checks passed: \d+ files/);
});

test("platform audit permits direct runtime metadata but rejects all other selectors", { timeout: 2000 }, () => {
  assert.deepEqual(auditPlatformSource("packages/workbench/benchmark/declared-ui.mjs",
    `function environment() { return { packageVersion, platform: process.platform, arch: process.arch }; }`), []);
  assert.deepEqual(auditPlatformSource("packages/workbench/test/declared-ui-benchmark.test.mjs",
    `assert.equal(result.environment.platform, process.platform);`), []);
  assert.deepEqual(auditPlatformSource("packages/workbench/benchmark/other.mjs",
    `assert.equal(result.environment.platform, process.platform);`), [
    "packages/workbench/benchmark/other.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("packages/workbench/benchmark/other.mjs",
    `function other() { return { platform: process.platform }; }`), [
    "packages/workbench/benchmark/other.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("packages/workbench/benchmark/other.mjs",
    `if (process.platform === 'darwin') useNativePath();`), [
    "packages/workbench/benchmark/other.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("packages/workbench/test/implementation.test.mjs",
    `if (process.platform === 'darwin') useNativePath();`), [
    "packages/workbench/test/implementation.test.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("scripts/test/bundle-preparation.test.mjs",
    `test('darwin case', { skip: process.platform !== 'darwin' });`), [
    "scripts/test/bundle-preparation.test.mjs:1: Node process.platform outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("packages/sok/rust/tests/process_wait_test.rs",
    '#[cfg(target_os = "macos")]'), [
    "packages/sok/rust/tests/process_wait_test.rs:1: Rust OS cfg outside platform/<os>/",
  ]);
  assert.deepEqual(auditPlatformSource("scripts/test/soksak-scripts.test.mjs",
    `const example = '#[cfg(target_os = "macos")] process.platform';`), []);
});

test("platform audit finds a Rust OS condition in every form outside platform directories", { timeout: 2000 }, () => {
  const path = "packages/host/rust/src/watch.rs";
  for (const condition of [
    '#[cfg(any(target_os = "macos", test))]',
    '#[cfg(all(unix, feature = "diagnostics"))]',
    '#[cfg(not(any(target_os = "macos", windows)))]',
    '#[cfg(target_family = "unix")]',
    '#[cfg(target_vendor = "apple")]',
    '#[cfg_attr(windows, allow(dead_code))]',
    '#![cfg(target_os = "linux")]',
    '    if cfg!(any(windows, target_os = "linux")) {',
  ]) {
    assert.deepEqual(auditPlatformSource(path, condition), [`${path}:1: Rust OS cfg outside platform/<os>/`], condition);
  }
  for (const condition of ['#[cfg(feature = "diagnostics")]', '#[cfg(test)]', 'if cfg!(target_arch = "aarch64") {', '// windows',
    '#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]']) {
    assert.deepEqual(auditPlatformSource(path, condition), [], condition);
  }
});

test("platform selection holds an OS condition only on the mod and use items of platform.rs", { timeout: 2000 }, () => {
  const path = "packages/host/rust/src/platform/platform.rs";
  const selection = [
    '#[cfg(target_os = "macos")]',
    '#[path = "darwin/darwin.rs"]',
    "mod darwin;",
    "",
    "#[cfg(windows)]",
    '#[path = "windows/windows.rs"]',
    "pub(crate) mod windows;",
    "",
    '#[cfg(target_os = "linux")]',
    '#[path = "linux/linux.rs"]',
    "mod linux;",
    "",
    "#[cfg(any(windows, test))]",
    '#[path = "windows/show.rs"]',
    "mod show;",
    "",
    '#[cfg(target_os = "macos")]',
    "pub use darwin::{current, end_on_exception};",
    "#[cfg(windows)]",
    "pub use windows::{current, end_on_exception};",
    '#[cfg(target_os = "linux")]',
    "pub(crate) use linux::{current, end_on_exception};",
  ].join("\n");
  assert.deepEqual(auditPlatformSelection(path, selection), []);
  assert.deepEqual(auditPlatformSelection(path, [
    "pub fn current() -> Result<&'static dyn Platform, String> {",
    '    #[cfg(target_os = "macos")]',
    "    return Ok(&darwin::Darwin);",
    '    #[cfg(not(target_os = "macos"))]',
    '    Err("none".into())',
    "}",
    '#[cfg(target_os = "macos")]',
    "impl Drop for WindowFactsRead {",
    "}",
  ].join("\n")), [
    `${path}:2: Rust OS cfg on an item other than mod or use: return Ok(&darwin::Darwin);`,
    `${path}:4: Rust OS cfg on an item other than mod or use: Err("none".into())`,
    `${path}:7: Rust OS cfg on an item other than mod or use: impl Drop for WindowFactsRead {`,
  ]);
  assert.deepEqual(auditPlatformSelection(path, [
    '#[path = "darwin/darwin.rs"]',
    '#[cfg(not(feature = "test-seam"))]',
    "mod darwin;",
    "#[cfg(windows)]",
    "mod linux;",
    '#[cfg(target_os = "macos")]',
    "pub mod windows;",
  ].join("\n")), [
    `${path}:3: mod darwin without the condition of its system`,
    `${path}:5: mod linux without the condition of its system`,
    `${path}:7: mod windows without the condition of its system`,
  ]);
});
