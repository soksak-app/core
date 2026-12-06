// Tests of scripts/check-native-bindings.mjs: a host manifest that declares an objc2, block2, objc2-*, gtk-rs or muda dependency and
// a host Go file that imports "C" are findings unless a pending entry with an open item lists them, and an entry without its item
// or use is a finding.
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { bindingFindings, cargoBindings, CGO, checkedFiles, goBindings } from "../check-native-bindings.mjs";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const OPEN = new Map([["F1", " "], ["F2", "o"], ["F3", "-"]]);

const MANIFEST = [
  "[package]",
  'name = "host"',
  "[dependencies]",
  'serde = "1"',
  "[target.'cfg(target_os = \"macos\")'.dependencies]",
  'objc2-app-kit = { version = "0.3", features = ["NSView"] }',
  'cocoa = { package = "block2", version = "0.6" }',
  "[target.'cfg(target_os = \"macos\")'.dev-dependencies]",
  'objc2 = "0.6"',
  "[build-dependencies]",
  'objc2-foundation = "0.3"',
].join("\n");

/** The Go sources of files, a map of relative path to text, as scripts/cgo-sources.go reads them in a temporary folder. */
function goSources(t, files) {
  const folder = mkdtempSync(join(tmpdir(), "soksak-native-bindings-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(join(folder, path, ".."), { recursive: true });
    writeFileSync(join(folder, path), text);
  }
  return JSON.parse(execFileSync("go", ["run", join(ROOT, "scripts/cgo-sources.go")], { cwd: folder, input: Object.keys(files).join("\n"), encoding: "utf8" }));
}

test("a new objc2, block2 or objc2-* dependency in any dependency table of a manifest fails with the file and the binding", { timeout: 5000 }, () => {
  const uses = cargoBindings("packages/host/x/Cargo.toml", MANIFEST);
  assert.deepEqual(uses.map(({ binding, where }) => `${binding} ${where}`), [
    "objc2-foundation [build-dependencies]",
    "objc2-app-kit [target.'cfg(target_os = \"macos\")'.dependencies]",
    "block2 [target.'cfg(target_os = \"macos\")'.dependencies]",
    "objc2 [target.'cfg(target_os = \"macos\")'.dev-dependencies]",
  ]);
  const findings = bindingFindings(uses, [], OPEN);
  assert.equal(findings.length, 4);
  assert.match(findings[0], /^packages\/host\/x\/Cargo\.toml: objc2-foundation \(\[build-dependencies\]\) binds an operating system framework/);
});

test("a gtk-rs or muda dependency of a manifest fails with the file and the binding, also under a renamed key", { timeout: 5000 }, () => {
  const manifest = [
    "[package]",
    'name = "host"',
    "[target.'cfg(target_os = \"linux\")'.dependencies]",
    'gtk = "0.19"',
    'gdk = "0.19"',
    'gdkx11 = "0.19"',
    'glib = "0.22"',
    'gio = "0.22"',
    'webkit2gtk = "3"',
    'jsc = { package = "javascriptcore-rs", version = "1" }',
    'muda = "0.22"',
    'x11rb = "0.13"',
  ].join("\n");
  const uses = cargoBindings("packages/host/x/Cargo.toml", manifest);
  assert.deepEqual(uses.map(({ binding }) => binding), ["gtk", "gdk", "gdkx11", "glib", "gio", "webkit2gtk", "javascriptcore-rs", "muda"]);
  assert.match(bindingFindings(uses, [], OPEN)[0], /^packages\/host\/x\/Cargo\.toml: gtk \(\[target\.'cfg\(target_os = "linux"\)'\.dependencies\]\) binds an operating system framework/);
});

test("a manifest that is no TOML document is an error that names the file", { timeout: 5000 }, () => {
  assert.throws(() => cargoBindings("apps/x/Cargo.toml", "[dependencies\n"), /^Error: apps\/x\/Cargo\.toml: the manifest is no TOML document/);
});

test("a new import \"C\" in a Go file fails with the file and the binding, whatever its build constraint", { timeout: 60_000 }, (t) => {
  const sources = goSources(t, {
    "packages/host/x/bind.go": '//go:build darwin\n\npackage x\n\n// #include <stdint.h>\nimport "C"\n',
    "packages/host/x/grouped.go": 'package x\n\nimport (\n\t"C"\n\t"fmt"\n)\n\nvar _ = fmt.Sprint\n',
    "packages/host/x/plain.go": 'package x\n\nimport "unsafe"\n\nvar _ unsafe.Pointer\n',
  });
  const uses = goBindings(sources);
  assert.deepEqual(uses.map(({ file, binding }) => `${file} ${binding}`), [`packages/host/x/bind.go ${CGO}`, `packages/host/x/grouped.go ${CGO}`]);
  assert.deepEqual(bindingFindings(uses, [], OPEN).map((finding) => finding.split(" binds ")[0]), [
    'packages/host/x/bind.go: import "C" (cgo preamble at line 5)',
    'packages/host/x/grouped.go: import "C" (cgo preamble at line 4)',
  ]);
});

test("a pending entry with an open item passes its use", { timeout: 1000 }, () => {
  const uses = [{ file: "a/Cargo.toml", binding: "objc2", where: "[dependencies]" }, { file: "a/b.go", binding: CGO, where: "cgo preamble at line 3" }];
  const pending = [{ file: "a/Cargo.toml", binding: "objc2", item: "F1" }, { file: "a/b.go", binding: CGO, item: "F1" }];
  assert.deepEqual(bindingFindings(uses, pending, OPEN), []);
});

test("an entry that matches no use fails, so a finished move removes its entry", { timeout: 1000 }, () => {
  assert.deepEqual(bindingFindings([], [{ file: "a/b.go", binding: CGO, item: "F1" }, { file: "a/Cargo.toml", binding: "objc2", item: "F1" }], OPEN), [
    'PENDING entry a/b.go: import "C" matches no use; remove the entry',
    "PENDING entry a/Cargo.toml: objc2 matches no use; remove the entry",
  ]);
});

test("a pending entry whose item is closed, missing or not named fails", { timeout: 1000 }, () => {
  const use = (file) => ({ file, binding: "objc2", where: "[dependencies]" });
  const uses = ["a", "b", "c", "d"].map((name) => use(`${name}/Cargo.toml`));
  const pending = [
    { file: "a/Cargo.toml", binding: "objc2", item: "F2" },
    { file: "b/Cargo.toml", binding: "objc2", item: "F3" },
    { file: "c/Cargo.toml", binding: "objc2", item: "F9" },
    { file: "d/Cargo.toml", binding: "objc2" },
  ];
  assert.deepEqual(bindingFindings(uses, pending, OPEN), [
    "PENDING entry a/Cargo.toml: objc2 names F2, which is closed; the use remains without an open item",
    "PENDING entry b/Cargo.toml: objc2 names F3, which is closed; the use remains without an open item",
    "PENDING entry c/Cargo.toml: objc2 names F9, which is no item of the checklist",
    "PENDING entry d/Cargo.toml: objc2 names no checklist item",
  ]);
});

test("an entry listed twice fails", { timeout: 1000 }, () => {
  const uses = [{ file: "a/Cargo.toml", binding: "objc2", where: "[dependencies]" }];
  const entry = { file: "a/Cargo.toml", binding: "objc2", item: "F1" };
  assert.deepEqual(bindingFindings(uses, [entry, entry], OPEN), ["PENDING entry a/Cargo.toml: objc2 is listed twice"]);
});

test("the check reads the manifests and Go files of packages and applications only", { timeout: 1000 }, () => {
  assert.deepEqual(checkedFiles([
    "packages/host/rust/Cargo.toml",
    "apps/tauriv2/Cargo.toml",
    "packages/host/wailsv3/src/platform/linux/main_thread.go",
    "apps/mygo/main.go",
    "scripts/test/fixtures/repeat-go/cgolink/cgolink.go",
    "Cargo.toml",
    "packages/host/rust/src/lib.rs",
  ]), {
    manifests: ["packages/host/rust/Cargo.toml", "apps/tauriv2/Cargo.toml"],
    goFiles: ["packages/host/wailsv3/src/platform/linux/main_thread.go", "apps/mygo/main.go"],
  });
});

test("the hosts of the repository bind no framework outside the declared entries", { timeout: 120_000 }, () => {
  const run = spawnSync(process.execPath, ["scripts/check-native-bindings.mjs"], { cwd: ROOT, encoding: "utf8" });
  assert.equal(run.status, 0, `${run.stdout}${run.stderr}`);
  assert.match(run.stdout, /^Native binding check passed: \d+ Cargo manifests and \d+ Go files, \d+ pending uses\n$/);
});
