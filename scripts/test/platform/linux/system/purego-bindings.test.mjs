// The binding audit of the Linux layer of the Go language host library on the C syntax trees that clang makes of its fixtures with
// the GTK 3 and WebKitGTK 4.1 headers of the Linux library (pkg-config package soksak-linux).
import assert from "node:assert/strict";
import test from "node:test";
import { auditLinuxBindings } from "../../../../check-host-files.mjs";

// The fixtures use the paths of the Linux layers of packages/native, of the Go and Rust language host libraries and of the Tauri
// and GPUI framework adapters, which the audit selects.
const NATIVE = "packages/native/src/platform/linux";
const GO = "packages/host/go/src/platform/linux";
const RUST = "packages/host/rust/src/platform/linux";
const GPUIKIT = "packages/host/gpuikit/src/platform/linux";
const TAURI = "packages/host/tauriv2/src/platform/linux";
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

// The host API declaration of the fixtures declares the functions linux of the fixture header and sp_x11_display_select, which
// LIBRARY_TOOLKIT_CALLS of the audit names.
const hostApi = (linux) => JSON.stringify({ core: [], diagnostics: [], records: [], constants: [], linux: [...linux, "sp_x11_display_select"] });
const DECLARED = ["sp_fixture_open", "sp_fixture_drain", "sp_fixture_take_loss", "sp_fixture_view", "sp_fixture_count"];

/** The files of a Linux layer with the fixture header and the Go file `source` of package linux. */
function layer(source) {
  return {
    "packages/native/host_api.json": hostApi(DECLARED),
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

// The Rust files of the fixtures bind functions of the fixture header in extern blocks: the Rust language host library at the top
// of a file, with a link_name and one only in test builds, and the GPUI framework adapter in a function. A test file of the Rust
// layer binds a test function of the library.
const rustFiles = {
  [`${RUST}/fixture.rs`]: [
    'unsafe extern "C" {',
    "    fn sp_fixture_drain(buffer: *mut u8, capacity: usize) -> usize;",
    '    #[link_name = "sp_fixture_count"]',
    "    fn count(values: *const i64, count: i32) -> i32;",
    "    #[cfg(test)]",
    "    fn sp_fixture_test_only();",
    "    fn free(pointer: *mut std::ffi::c_void);",
    "}",
  ].join("\n"),
  [`${RUST}/fixture_test.rs`]: 'unsafe extern "C" {\n    fn sp_fixture_test_only();\n}',
  [`${GPUIKIT}/fixture.rs`]: [
    "fn open() {",
    '    unsafe extern "C" {',
    "        fn sp_fixture_open(name: *const u8, window: usize, scale: f64, error: *mut *mut u8) -> bool;",
    "    }",
    "}",
  ].join("\n"),
};
const goView = ["var fixtureView func(window uintptr) unsafe.Pointer", "", 'func init() { bind("sp_fixture_view", &fixtureView) }'].join("\n");
const withTestOnly = (files) => ({ ...files, [`${NATIVE}/fixture.h`]: `${header}\nvoid sp_fixture_test_only(void);` });

test("binding audit of the Linux layer accepts bindings of the hosts that the host API declares", { timeout: 120000 }, async () => {
  const files = withTestOnly({ ...layer(goView), ...rustFiles });
  assert.deepEqual(await auditLinuxBindings(files, { platform: "linux" }), []);
});

test("binding audit of the Linux layer rejects bindings of functions of the library that the host API does not declare", { timeout: 120000 }, async () => {
  const files = withTestOnly({ ...layer(goView), ...rustFiles, "packages/native/host_api.json": hostApi(["sp_fixture_drain"]) });
  const undeclared = (path, line, name) => `${path}:${line}: ${name} is a function of the Linux library that the host binds and the host API declaration does not declare; declare it in packages/native/host_api.json`;
  assert.deepEqual(await auditLinuxBindings(files, { platform: "linux" }), [
    undeclared(`${GO}/fixture.go`, 12, "sp_fixture_view"),
    undeclared(`${GPUIKIT}/fixture.rs`, 3, "sp_fixture_open"),
    undeclared(`${RUST}/fixture.rs`, 4, "sp_fixture_count"),
  ]);
});

// A host binds no function of GTK, GDK, WebKitGTK, JavaScriptCore or GLib, neither through a bind call of the Go layer nor in an
// extern block of a Rust layer; a function of the Linux library that the host API declares makes the call.
test("binding audit of the Linux layer rejects a direct binding of a toolkit function by a host", { timeout: 120000 }, async () => {
  const files = layer([
    "var (",
    "\tsetAllowedBackends func(backends string)",
    "\tfreeText           func(memory unsafe.Pointer)",
    "\tfixtureView        func(window uintptr) unsafe.Pointer",
    ")",
    "",
    "func init() {",
    '\tbind("gdk_set_allowed_backends", &setAllowedBackends)',
    '\tbind("g_free", &freeText)',
    '\tbind("sp_fixture_view", &fixtureView)',
    "}",
  ].join("\n"));
  files[`${RUST}/toolkit.rs`] = [
    '#[link(name = "gtk-3")]',
    'unsafe extern "C" {',
    "    fn gtk_window_move(window: *mut std::ffi::c_void, x: i32, y: i32);",
    "    fn webkit_web_view_reload(view: *mut std::ffi::c_void);",
    "    fn jsc_value_is_string(value: *mut std::ffi::c_void) -> bool;",
    "    fn free(pointer: *mut std::ffi::c_void);",
    "}",
  ].join("\n");
  files[`${GPUIKIT}/toolkit.rs`] = 'unsafe extern "C" {\n    fn g_object_unref(object: *mut std::ffi::c_void);\n}';
  const direct = (path, line, name, library) => `${path}:${line}: ${name} is a function of ${library} that the host binds directly; call it through a function of the Linux library that packages/native/host_api.json declares`;
  assert.deepEqual(await auditLinuxBindings(files, { platform: "linux" }), [
    direct(`${GO}/fixture.go`, 17, "gdk_set_allowed_backends", "GDK"),
    direct(`${GO}/fixture.go`, 18, "g_free", "GLib"),
    direct(`${GPUIKIT}/toolkit.rs`, 2, "g_object_unref", "GLib"),
    direct(`${RUST}/toolkit.rs`, 3, "gtk_window_move", "GTK"),
    direct(`${RUST}/toolkit.rs`, 4, "webkit_web_view_reload", "WebKitGTK"),
    direct(`${RUST}/toolkit.rs`, 5, "jsc_value_is_string", "JavaScriptCore"),
  ]);
});

// A host makes no call through gtk-rs that a function of the Linux library that the host API declares makes: the X11 backend of
// GDK is selected only through sp_x11_display_select. The audit resolves the use items of a file, with their aliases and globs,
// and leaves out the items of test builds, while it reads a test file of a layer as test support, which makes the same call
// through the host; other gtk-rs calls of the Rust layers are not refused.
test("binding audit of the Linux layer rejects a gtk-rs call that a declared function of the library makes", { timeout: 120000 }, async () => {
  const files = layer(goView);
  files[`${RUST}/display.rs`] = [
    "use gtk::gdk;",
    "pub fn select() {",
    '    gdk::set_allowed_backends("x11");',
    "}",
    "#[cfg(test)]",
    "mod tests {",
    '    fn select() { gtk::gdk::set_allowed_backends("x11"); }',
    "}",
  ].join("\n");
  files[`${RUST}/glob.rs`] = 'use gtk::gdk::*;\npub fn select() {\n    set_allowed_backends("x11");\n}';
  files[`${RUST}/display_test.rs`] = 'pub fn select() { gtk::gdk::set_allowed_backends("x11"); }';
  files[`${GPUIKIT}/start.rs`] = [
    "pub fn start() -> Result<(), String> {",
    '    gtk::gdk::set_allowed_backends("x11");',
    "    let _display = gtk::gdk::Display::default();",
    '    gtk::init().map_err(|error| error.to_string())',
    "}",
  ].join("\n");
  files[`${TAURI}/linux.rs`] = 'use gtk::gdk::set_allowed_backends as allow;\n\npub fn select() {\n    allow("x11");\n}';
  const call = (path, line) => `${path}:${line}: gdk::set_allowed_backends of gtk-rs calls gdk_set_allowed_backends, which sp_x11_display_select of the Linux library calls; call sp_x11_display_select through the host API`;
  assert.deepEqual(await auditLinuxBindings(files, { platform: "linux" }), [
    call(`${GPUIKIT}/start.rs`, 2),
    call(`${RUST}/display_test.rs`, 1),
    call(`${RUST}/display.rs`, 3),
    call(`${RUST}/glob.rs`, 3),
    call(`${TAURI}/linux.rs`, 4),
  ]);
  files["packages/native/host_api.json"] = JSON.stringify({ core: [], diagnostics: [], records: [], constants: [], linux: DECLARED });
  assert.deepEqual((await auditLinuxBindings(files, { platform: "linux" })).filter((line) => line.startsWith("scripts/")), [
    "scripts/check-host-files.mjs:0: LIBRARY_TOOLKIT_CALLS names sp_x11_display_select, which packages/native/host_api.json does not declare",
  ]);
});

// The test support of a host starts GTK, runs its main loop and makes windows and web views in place of the framework, which no
// test runs, so it binds those functions of the toolkit; it binds no toolkit function that a declared function of the library
// calls, because the host makes that call. The audit reads the bind and purego.RegisterLibFunc calls of the Go test support, the
// extern blocks of the Rust test support and the gtk-rs paths of both.
test("binding audit of the Linux layer rejects a toolkit call of the test support that a declared function makes", { timeout: 120000 }, async () => {
  const files = layer(goView);
  files["packages/host/go/tests/platform/host_start_linux.go"] = [
    "//go:build linux",
    "",
    "package platform",
    "",
    'import "github.com/ebitengine/purego"',
    "",
    "func startGTK(gdk, gtk uintptr) {",
    "\tvar (",
    "\t\tsetAllowedBackends func(backends string)",
    "\t\tinitCheck          func(argc, argv uintptr) int32",
    "\t)",
    '\tpurego.RegisterLibFunc(&setAllowedBackends, gdk, "gdk_set_allowed_backends")',
    '\tpurego.RegisterLibFunc(&initCheck, gtk, "gtk_init_check")',
    "}",
  ].join("\n");
  files[`${GO}/fixture_test.go`] = [
    "package linux",
    "",
    "var setAllowedBackends func(backends string)",
    "",
    'func init() { bind("gdk_set_allowed_backends", &setAllowedBackends) }',
  ].join("\n");
  files["packages/host/rust/tests/platform/linux/gtk_window.rs"] = [
    '#[link(name = "gtk-3")]',
    'unsafe extern "C" {',
    "    fn gtk_init_check(argc: *mut i32, argv: *mut *mut *mut u8) -> i32;",
    "    fn gdk_set_allowed_backends(backends: *const u8);",
    "}",
  ].join("\n");
  files["packages/host/gpuikit/tests/platform/linux/window_test.rs"] = [
    "pub fn start() {",
    '    gtk::gdk::set_allowed_backends("x11");',
    '    unsafe { gtk::gdk::ffi::gdk_set_allowed_backends(c"x11".as_ptr()) };',
    "    let _event = unsafe { gtk::gdk::ffi::gdk_event_new(gtk::gdk::ffi::GDK_FOCUS_CHANGE) };",
    "}",
  ].join("\n");
  const support = (path, line) => `${path}:${line}: gdk_set_allowed_backends is a function of GDK that sp_x11_display_select of the Linux library calls; the test support makes that call through the host`;
  assert.deepEqual(await auditLinuxBindings(files, { platform: "linux" }), [
    support(`${GO}/fixture_test.go`, 5),
    support("packages/host/go/tests/platform/host_start_linux.go", 12),
    `packages/host/gpuikit/tests/platform/linux/window_test.rs:2: gdk::set_allowed_backends of gtk-rs calls gdk_set_allowed_backends, which sp_x11_display_select of the Linux library calls; call sp_x11_display_select through the host API`,
    support("packages/host/gpuikit/tests/platform/linux/window_test.rs", 3),
    support("packages/host/rust/tests/platform/linux/gtk_window.rs", 4),
  ]);
});

// A host layer calls no function of GTK, GDK, WebKitGTK, JavaScriptCore or GLib through the raw ffi modules of gtk-rs, which bind
// them as an extern block of the host would; the calls of the GLib main context that a framework adapter runs in place of its
// framework are listed in FRAMEWORK_FFI_CALLS with the file that makes them. Types and constants of the ffi modules are no calls,
// and the test support of a host is no host layer.
test("binding audit of the Linux layer rejects a raw ffi call of a toolkit function by a host layer", { timeout: 120000 }, async () => {
  const files = layer(goView);
  files[`${GPUIKIT}/panels.rs`] = [
    "use gtk::glib::translate::ToGlibPtr as _;",
    "fn release(window: &gtk::Window, foreign: *mut gtk::gdk::ffi::GdkWindow) {",
    "    unsafe {",
    "        gtk::ffi::gtk_widget_set_window(window.to_glib_none().0, std::ptr::null_mut());",
    "        gtk::glib::gobject_ffi::g_object_unref(foreign.cast());",
    "        gdkx11::ffi::gdk_x11_window_foreign_new_for_display(std::ptr::null_mut(), 0);",
    "    }",
    "}",
  ].join("\n");
  files[`${GPUIKIT}/main_context.rs`] = [
    "use gtk::glib::ffi;",
    "fn start() -> bool {",
    "    let context = unsafe { ffi::g_main_context_default() };",
    "    let acquired = unsafe { ffi::g_main_context_acquire(context) };",
    "    acquired != ffi::GFALSE",
    "}",
  ].join("\n");
  files[`${TAURI}/linux.rs`] = [
    "use webkit2gtk::ffi as webkit;",
    "fn reload(view: *mut webkit::WebKitWebView) {",
    "    unsafe { webkit::webkit_web_view_reload(view) };",
    "    unsafe { gtk::glib::ffi::g_main_context_wakeup(std::ptr::null_mut()) };",
    "}",
  ].join("\n");
  files["packages/host/gpuikit/tests/platform/linux/window_test.rs"] = "fn focus() { unsafe { gtk::ffi::gtk_main_do_event(std::ptr::null_mut()) }; }";
  const raw = (path, line, segments, library) => `${path}:${line}: ${segments} is a function of ${library} that the host calls through the raw ffi module of gtk-rs; call it through a function of the Linux library that packages/native/host_api.json declares`;
  const frameworkCalls = [{ file: `${GPUIKIT}/main_context.rs`, calls: ["g_main_context_default", "g_main_context_acquire", "g_poll"], reason: "the fixture runs the main context" }];
  assert.deepEqual(await auditLinuxBindings(files, { platform: "linux", frameworkCalls }), [
    raw(`${GPUIKIT}/panels.rs`, 4, "gtk::ffi::gtk_widget_set_window", "GTK"),
    raw(`${GPUIKIT}/panels.rs`, 5, "gtk::glib::gobject_ffi::g_object_unref", "GLib"),
    raw(`${GPUIKIT}/panels.rs`, 6, "gdkx11::ffi::gdk_x11_window_foreign_new_for_display", "GDK"),
    raw(`${TAURI}/linux.rs`, 3, "webkit2gtk::ffi::webkit_web_view_reload", "WebKitGTK"),
    raw(`${TAURI}/linux.rs`, 4, "gtk::glib::ffi::g_main_context_wakeup", "GLib"),
    `scripts/check-host-files.mjs:0: FRAMEWORK_FFI_CALLS names g_poll for ${GPUIKIT}/main_context.rs, which makes no raw ffi call of it`,
  ]);
});

test("binding audit of the Linux layer rejects a host API declaration of another form", { timeout: 60000 }, async () => {
  const files = { ...layer(goView), "packages/native/host_api.json": JSON.stringify({ core: [], diagnostics: [], records: [], constants: [] }) };
  await assert.rejects(auditLinuxBindings(files, { platform: "linux" }), {
    message: "packages/native/host_api.json: the host API declaration holds the lists core, diagnostics, records, constants, where it holds exactly core, diagnostics, records, constants, linux",
  });
  files["packages/native/host_api.json"] = hostApi(["sp_fixture_view", "sp_fixture_view"]);
  await assert.rejects(auditLinuxBindings(files, { platform: "linux" }), {
    message: "packages/native/host_api.json: sp_fixture_view is twice in the list linux",
  });
});
