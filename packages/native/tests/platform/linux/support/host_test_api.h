#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "main_thread_linux.h"

// The native test interface of the host tests on Linux (docs/spec/hosts.md#linux-state): the functions of the same names of the
// macOS host_test_api.h that the window facade of the Go host library calls (packages/host/go/tests/platform/window_linux.go).
// The test library libsoksak-linux-host-test.so holds them and links the shared object libsoksak-linux.so, whose functions it calls
// directly; no production state lives in this library. Each function returns NULL or an error message, which is a static text or
// the refusal buffer of the caller.

// A window is a toplevel GtkWindow of the given size in logical pixels whose child is a vertical GtkBox, as the Wails framework
// builds its windows on GTK 3, and its address is the platform Window handle of the Linux layer. The window is shown where no part
// of it lies on the screen, so GTK lays it out and draws it and its web views present frames while it is not on screen. GTK
// requires the thread that runs the default GLib main context, the main thread: both functions refuse on another thread, with an
// error message and without changing any state (creation sets its result to NULL), and so do a size that is not positive and
// finite and a missing result address. Close each window exactly once: the close destroys it. The creation makes each GLib critical
// message of the process fatal, as GLib makes its error messages fatal, so a test that leads the library to a critical message fails.
const char *sp_host_test_window_create(double width, double height, void **window);
// The window that both frameworks give the host: the window of sp_host_test_window_create with the decorations of the window
// manager, a title and a resizable frame, so the operations of the platform on the title bar and the window controls run on it. The
// same rules of the thread, the arguments, the result and the close apply, and the close is sp_host_test_window_close.
const char *sp_host_test_window_create_titled(double width, double height, void **window);
// The window of sp_host_test_window_create that nothing showed: GTK neither realizes nor maps it, as a macOS test window is not
// visible before something orders it on screen, so an operation that needs a shown window refuses it. The same rules of the thread,
// the arguments, the result and the close apply.
const char *sp_host_test_window_create_unshown(double width, double height, void **window);
const char *sp_host_test_window_close(void *window);
// The main web view that a framework gives its window: a WebKitWebView that fills the box of the window and loads the page fixture of
// the fixture folder (packages/native/tests/platform/linux/fixtures, named at build time), which is a file name without a path. The
// web view belongs to the box and is destroyed with its window. The creation runs on the main thread and starts the load; it sets
// its result to NULL and returns an error message for a missing window, address or box and a name that is not a file name of the
// folder. The platform registers the web view as the main web view of the window (SetMainWebview).
// sp_host_test_webview_loaded waits on a thread that is not the main thread, so that the main thread delivers the load, until the
// page loaded, and returns NULL or the error message of the load; it can be called again and returns the same result.
const char *sp_host_test_window_main_webview(uintptr_t window, const char *fixture, void **webview);
const char *sp_host_test_webview_loaded(void *webview);

// The main-thread functions that a test installs in place of those of a framework (main_thread_linux.h), because a test of the Go
// host runs no framework and its main goroutine runs the main loop of the default GLib main context on the main thread, so no
// worker thread exists and a task runs on the thread that hands it over. sp_host_test_run_directly is the worker function: it runs
// the task on the calling thread. sp_host_test_run_on_main is the main function: on the main thread it runs the call at once, and
// on another thread it adds the call as an idle source of the default priority to the default main context, as the UI queue of the
// library adds its calls, and returns when the call returned on the main thread. sp_host_test_is_worker is the worker query of the
// Go host: the tasks of the library run on the main thread, which hands them to the test worker function, so it answers whether the
// calling thread is the main thread.
void sp_host_test_run_directly(sp_main_thread_task task, void *context);
void sp_host_test_run_on_main(sp_main_thread_task task, void *context);
bool sp_host_test_is_worker(void);

// Releases the presentation waits that the fault point SOKSAK_FAULT_VIEW_PRESENTATION=hold of the shared object holds
// (view_presentation_fault.h): each callback that the point holds is delivered on the main thread, and a wait that begins after the
// release is held until the next release while the point is set. It runs on any thread.
const char *sp_host_test_view_presentation_release(void);

// Reads of the shared object for the host tests; each runs on the main thread and refuses another thread and a missing window,
// region or address with an error message.
// The number of image regions (image_region_linux.h) that the window holds.
const char *sp_host_test_window_image_regions(uintptr_t window, uint64_t *count);
// The key wait of the window (window_keyboard.h): waiting is whether the keys of the window wait, decision whether they wait for
// the decision of the workbench, and modal whether they wait for a modal web view.
const char *sp_host_test_window_keys_wait(uintptr_t window, bool *waiting, bool *decision, bool *modal);
// Presents a sealed memfd of the native raster size of the region, which is in the lease mode and placed in a laid-out surface,
// with the identity generation, raster and sequence, so that the region holds the file and its close, or a later frame of another
// file, runs the release callback of the lease with that identity. The test keeps no descriptor of the file after the call.
const char *sp_host_test_region_present_lease(void *region, uint64_t generation, uint64_t raster, int sequence);

// Ends the data store of the documents of directory (sp_document_store_close of document_view.h) on the main thread and returns when
// it ended. It runs on a thread that is not the main thread. It returns NULL, a static error message, or the refusal of the end,
// which it writes into refusal of size bytes and ends with "..." when the text is longer.
const char *sp_host_test_document_store_close(const char *directory, char *refusal, size_t size);
// Whether the shared object holds a data store of directory, read on the main thread from a thread that is not the main thread. A
// call on the main thread and a missing directory report false.
bool sp_host_test_document_store_is_open(const char *directory);

// Ends what the interface started: it releases the web context of the main web views, which WebKit finalizes with its web and
// network processes, and returns when each child process of this process has exited, so the test leaves no process behind. A test
// calls it once at its end, after it closed its windows and ended its data stores, and may create windows afterward, whose main
// web views get a new context. It runs on the main thread and dispatches the default main context while it waits; it refuses
// another thread and a window of the interface that is not closed with an error message, and returns the error of a process table
// that it cannot read.
const char *sp_host_test_end(void);
