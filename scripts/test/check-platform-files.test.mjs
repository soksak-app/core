import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { auditPlatformFileName, auditPlatformSelection, auditPlatformSource } from "../check-platform-files.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));

test("platform audit finds no selectors outside platform directories", { timeout: 30000 }, () => {
  const result = spawnSync(process.execPath, ["scripts/check-platform-files.mjs"], { cwd: root, encoding: "utf8" });
  const output = `${result.stdout}\n${result.stderr}`;
  assert.equal(result.status, 0, output);
  assert.match(output, /Platform checks passed: \d+ files/);
});

test("platform audit finds a file name of one operating system outside platform directories", { timeout: 2000 }, () => {
  for (const path of ["packages/host/go/src/window_darwin.go", "packages/host/go/src/window_linux_test.go",
    "packages/host/go/tests/process_darwin_arm64.go", "packages/host/go/tests/process_windows_amd64_test.go",
    "packages/host/rust/src/watch_linux.rs", "packages/native/src/capture_macos.m", "packages/native/include/observe_unix.h",
    "packages/host/rust/tests/watch_linux_test.rs"]) {
    assert.deepEqual(auditPlatformFileName(path), [`${path}: operating system file suffix`], path);
  }
  for (const path of ["packages/host/go/src/window.go", "packages/host/go/src/window_test.go",
    "packages/host/go/src/window_amd64.go", "packages/host/go/src/window_amd64_test.go",
    "packages/host/go/src/linux_test.go", "packages/host/go/src/window_linux.ts"]) {
    assert.deepEqual(auditPlatformFileName(path), [], path);
  }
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

test("platform audit finds Objective-C, OS includes and OS conditions of C files outside platform directories", { timeout: 2000 }, () => {
  assert.deepEqual(auditPlatformSource("packages/native/src/capture.m", "#include <stdbool.h>"), [
    "packages/native/src/capture.m: Objective-C source outside platform/<os>/",
  ]);
  const header = "packages/native/include/observe.h";
  for (const include of ["#import <Cocoa/Cocoa.h>", "#include <CoreGraphics/CoreGraphics.h>", "#include <X11/Xlib.h>",
    "#include <objc/runtime.h>", "#include <mach/mach_time.h>", "#include <mach-o/dyld.h>", "#include <libproc.h>",
    "#include <dispatch/dispatch.h>", "#include <os/log.h>", "#include <gtk/gtk.h>", "#include <gdk/gdkx.h>",
    "#include <webkit2/webkit2.h>", "#include <glib.h>", "#include <gio/gio.h>", "  # include <windows.h>"]) {
    assert.deepEqual(auditPlatformSource(header, include), [`${header}:1: C OS include outside platform/<os>/`], include);
  }
  for (const condition of ["#ifdef __OBJC__", "#if defined(__APPLE__)", "#ifndef __linux__", "#elif _WIN32", "#if TARGET_OS_OSX",
    "#if defined(__MACH__) && defined(_WIN64)"]) {
    assert.deepEqual(auditPlatformSource(header, condition), [`${header}:1: C OS condition outside platform/<os>/`], condition);
  }
  for (const line of ["#include <stdbool.h>", "#include <sys/types.h>", '#include "observe.h"', "#ifdef __BLOCKS__",
    "// #import <Cocoa/Cocoa.h> and __APPLE__ in a comment", "#define SP_OBSERVE_RECORD 0"]) {
    assert.deepEqual(auditPlatformSource("packages/native/include/host_api.h", line), [], line);
    assert.deepEqual(auditPlatformSource("scripts/test/fixtures/native-repeat/probe.c", line), [], line);
  }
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

test("platform audit finds the Rust operating system constant outside platform directories", { timeout: 2000 }, () => {
  const path = "packages/sok/rust/src/output_test.rs";
  for (const line of ["    let os = match std::env::consts::OS {", "use std::env::consts::OS;", "use std::env::consts::{ARCH, OS};",
    "    env::consts::OS == \"linux\""]) {
    assert.deepEqual(auditPlatformSource(path, line), [`${path}:1: Rust std::env::consts::OS outside platform/<os>/`], line);
  }
  for (const line of ["    let arch = std::env::consts::ARCH;", "use std::env::consts::{ARCH, FAMILY_NAME};", "// consts::OSTRICH"]) {
    assert.deepEqual(auditPlatformSource(path, line), [], line);
  }
  assert.deepEqual(auditPlatformSource("scripts/platform.mjs", "const os = 'std::env::consts::OS';"), []);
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
