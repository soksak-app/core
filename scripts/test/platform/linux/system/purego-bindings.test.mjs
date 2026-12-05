// The binding audit of the Linux layer of the Go language host library on the C syntax trees that clang makes of its fixtures with
// the GTK 3 and WebKitGTK 4.1 headers of the Linux library (pkg-config package soksak-linux).
import assert from "node:assert/strict";
import test from "node:test";
import { auditLinuxBindings } from "../../../../check-host-files.mjs";

// The fixtures use the paths of the Linux layers of packages/native and of the Go language host library, which the audit selects.
const NATIVE = "packages/native/src/platform/linux";
const GO = "packages/host/go/src/platform/linux";
const header = [
  "#pragma once",
  "#include <stdbool.h>",
  "#include <stddef.h>",
  "#include <stdint.h>",
  "typedef struct { uint64_t events; uint64_t bytes; } sp_fixture_loss;",
  "typedef uintptr_t sp_fixture_window;",
  "bool sp_fixture_open(const char *name, sp_fixture_window window, double scale, char **error);",
  "size_t sp_fixture_drain(uint8_t *buffer, size_t capacity);",
  "sp_fixture_loss sp_fixture_take_loss(uint8_t channel);",
  "void *sp_fixture_view(sp_fixture_window window);",
  "int sp_fixture_count(const int64_t *values, int count);",
].join("\n");

/** The files of a Linux layer with the fixture header and the Go file `source` of package linux. */
function layer(source) {
  return {
    "packages/native/include/host_api.h": "#pragma once",
    "packages/native/include/host_callbacks.h": "#pragma once",
    [`${NATIVE}/fixture.h`]: header,
    [`${GO}/native.go`]: "//go:build linux\n\npackage linux\n\nfunc bind(symbol string, function any) {}\n",
    [`${GO}/fixture.go`]: ["//go:build linux", "", "package linux", "", 'import (\n\t"structs"\n\t"unsafe"\n)', "", source].join("\n"),
  };
}

test("binding audit of the Linux layer accepts Go functions that hold the C declarations", { timeout: 60000 }, async () => {
  const files = layer([
    "type loss struct {",
    "\t_      structs.HostLayout",
    "\tevents uint64",
    "\tbytes  uint64",
    "}",
    "",
    "var (",
    "\tfixtureOpen     func(name string, window uintptr, scale float64, failure **byte) bool",
    "\tfixtureDrain    func(buffer *byte, capacity uintptr) uint64",
    "\tfixtureTakeLoss func(channel uint8) loss",
    "\tfixtureView     func(window uintptr) unsafe.Pointer",
    "\tfixtureCount    func(values *int64, count int32) int32",
    "\tfree            func(pointer unsafe.Pointer)",
    "\tpasswdEntry     func(uid uint32, entry *struct{ _ structs.HostLayout; name, password *byte; uid, gid uint32; gecos, dir, shell *byte }, buffer *byte, size uintptr, result *unsafe.Pointer) int32",
    ")",
    "",
    "func init() {",
    '\tbind("sp_fixture_open", &fixtureOpen)',
    '\tbind("sp_fixture_drain", &fixtureDrain)',
    '\tbind("sp_fixture_take_loss", &fixtureTakeLoss)',
    '\tbind("sp_fixture_view", &fixtureView)',
    '\tbind("sp_fixture_count", &fixtureCount)',
    '\tbind("free", &free)',
    '\tbind("getpwuid_r", &passwdEntry)',
    "}",
  ].join("\n"));
  assert.deepEqual(await auditLinuxBindings(files, { platform: "linux" }), []);
});

test("binding audit of the Linux layer rejects Go functions that differ from the C declarations", { timeout: 60000 }, async () => {
  const files = layer([
    "type loss struct {",
    "\tevents uint64",
    "\tbytes  uint64",
    "}",
    "",
    "var (",
    "\tfixtureOpen     func(name *byte, window int64, scale float32) bool",
    "\tfixtureDrain    func(buffer *float64, capacity uintptr) int64",
    "\tfixtureTakeLoss func(channel uint8) loss",
    "\tfixtureView     func(window uintptr)",
    "\tfixtureCount    func(values string, count uint32) int32",
    "\tfixtureMissing  func()",
    ")",
    "",
    "func init() {",
    '\tbind("sp_fixture_open", &fixtureOpen)',
    '\tbind("sp_fixture_drain", &fixtureDrain)',
    '\tbind("sp_fixture_take_loss", &fixtureTakeLoss)',
    '\tbind("sp_fixture_view", &fixtureView)',
    '\tbind("sp_fixture_count", &fixtureCount)',
    '\tbind("sp_fixture_missing", &fixtureMissing)',
    "}",
  ].join("\n"));
  assert.deepEqual(await auditLinuxBindings(files, { platform: "linux" }), [
    `${GO}/fixture.go:25: sp_fixture_open takes 4 parameters in C and 3 in Go`,
    `${GO}/fixture.go:26: sp_fixture_drain returns size_t in C and int64 in Go`,
    `${GO}/fixture.go:26: the parameter 1 of sp_fixture_drain is uint8_t * in C and *float64 in Go`,
    `${GO}/fixture.go:27: sp_fixture_take_loss returns sp_fixture_loss in C and struct{events uint64; bytes uint64} in Go, which has no field structs.HostLayout`,
    `${GO}/fixture.go:28: sp_fixture_view returns void * in C and nothing in Go`,
    `${GO}/fixture.go:29: the parameter 1 of sp_fixture_count is const int64_t * in C and string in Go`,
    `${GO}/fixture.go:29: the parameter 2 of sp_fixture_count is int in C and uint32 in Go`,
    `${GO}/fixture.go:30: sp_fixture_missing has no C declaration: no header of the Linux library, host_api.h or host_callbacks.h declares it, and LINUX_SYSTEM_FUNCTIONS does not list it`,
  ]);
});

test("binding audit of the Linux layer compares each parameter of a binding whose count agrees", { timeout: 60000 }, async () => {
  const files = layer([
    "var (",
    "\tfixtureOpen     func(name *byte, window int64, scale float32, failure *byte) bool",
    "\tfixtureTakeLoss func(channel uint8) struct{ _ structs.HostLayout; events uint64; bytes int32 }",
    ")",
    "",
    "func init() {",
    '\tbind("sp_fixture_open", &fixtureOpen)',
    '\tbind("sp_fixture_take_loss", &fixtureTakeLoss)',
    "}",
  ].join("\n"));
  assert.deepEqual(await auditLinuxBindings(files, { platform: "linux" }), [
    `${GO}/fixture.go:16: the parameter 2 of sp_fixture_open is sp_fixture_window in C and int64 in Go`,
    `${GO}/fixture.go:16: the parameter 3 of sp_fixture_open is double in C and float32 in Go`,
    `${GO}/fixture.go:16: the parameter 4 of sp_fixture_open is char ** in C and *byte in Go`,
    `${GO}/fixture.go:17: sp_fixture_take_loss returns sp_fixture_loss in C and struct{_ structs.HostLayout; events uint64; bytes int32} in Go, whose field bytes is int32 where the field bytes of C is uint64_t`,
  ]);
});
