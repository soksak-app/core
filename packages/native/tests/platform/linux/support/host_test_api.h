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

// The call function and the enter function that a test of the Go host passes to the start of the main-thread protocol
// (sp_main_thread_start of main_thread_linux.h) in place of syscallX and crosscall2 of the purego fork, which the Go host module
// does not use: a test installs no handoff of purego, so the protocol calls neither. Each writes its name to the standard error
// and aborts.
void sp_host_test_call_without_handoff(void *block);
void sp_host_test_enter_without_handoff(void *function, void *frame, int count, uintptr_t context);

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

// The toolkit reads of the GPUI framework adapter tests (packages/host/gpuikit/tests/platform/linux), which have no binding of GTK
// in Rust. Each runs on the main thread and refuses another thread and a missing address with an error message.
//
// The warnings and critical messages of the log domains Gdk and Gtk. GTK writes its messages as structured log messages, which only
// the log writer function of GLib receives, not a handler of g_log_set_handler; GLib takes one writer function for a process, so the
// first watch sets it, and the function writes every message as GLib writes it. sp_host_test_toolkit_messages_watch starts a new
// list. sp_host_test_toolkit_messages_take ends the list, writes the count of its messages into count and the messages, one
// "<domain>: <message>" a line, into messages of size bytes, which it ends with "..." when the text is longer.
const char *sp_host_test_toolkit_messages_watch(void);
const char *sp_host_test_toolkit_messages_take(char *messages, size_t size, uint64_t *count);
// Reads the events that the X server sent before the answer of a round trip of GDK (gdk_display_sync) and dispatches each source of
// the default main context that is ready, so GDK and GTK log each warning of those events before the call returns.
const char *sp_host_test_toolkit_events_read(void);
// One iteration of the default main context (g_main_context_iteration), which waits for a ready source when wait is true.
const char *sp_host_test_main_context_iterate(bool wait);
// Answers the GtkFileChooserDialog that the next panel shows, from an idle callback of the default main context, which the modal
// loop of the panel runs after it showed the dialog: the dialog opens folder and then receives GTK_RESPONSE_ACCEPT when accept is
// true and GTK_RESPONSE_CANCEL otherwise. The file chooser loads a folder before it makes it the current folder, so the answer
// waits for the change of the current folder, and responds from an idle callback after it, because GTK reads the widgets of the
// dialog after it emitted the change and the response destroys the dialog. A dialog that cannot be answered receives
// GTK_RESPONSE_CANCEL, so the panel answers. sp_host_test_panel_report writes the title of the dialog into title of size bytes,
// the window that its X window names in WM_TRANSIENT_FOR into transient, and returns the error of the answer, written into refusal
// of size bytes, or NULL; it refuses before the answer ran.
const char *sp_host_test_panel_answer(const char *folder, bool accept);
const char *sp_host_test_panel_report(char *title, unsigned long *transient, char *refusal, size_t size);
// Gives the one GtkFileChooserDialog that shows the response GTK_RESPONSE_CANCEL, as a person cancels it, and refuses when not
// exactly one shows.
const char *sp_host_test_panel_cancel(void);
// Calls Open of org.freedesktop.Application with the one address uri on the object path of the application name on a connection
// of its own to the session bus that DBUS_SESSION_BUS_ADDRESS names, as a desktop opens a link, and returns at once. The main
// context receives the reply, which sp_host_test_application_open_reply reports: replied is whether it arrived, and the call
// returns the error of the reply, written into refusal of size bytes, or NULL.
const char *sp_host_test_application_open(const char *name, const char *path, const char *uri, int timeout);
const char *sp_host_test_application_open_reply(bool *replied, char *refusal, size_t size);
// The menu bar of a composition window (composition_window.h): the box that the window holds has children children, of which the
// first is a GtkMenuBar at y with height height in the window. It refuses a window that is no composition window or a box whose first
// child is no menu bar.
const char *sp_host_test_composition_menu_bar(void *window, uint64_t *children, int *y, int *height);
// Activates the first item of the first menu of the menu bar of a composition window, as a person chooses it.
const char *sp_host_test_composition_menu_item_activate(void *window);
// Activates the accelerator of window for the key that accelerator names in the form of gtk_accelerator_parse, as GTK activates it
// at that key, and writes into pressed whether an accelerator ran.
const char *sp_host_test_window_accelerator(void *window, const char *accelerator, bool *pressed);
// Sets *slot to object and to NULL when GLib finalizes object (g_object_add_weak_pointer); slot lives as long as object.
const char *sp_host_test_object_watch(void *object, void **slot);
// Puts a web view of the web context of the interface in a shown surface host of the composition of a composition window, at x and y
// of the composition with width and height in logical pixels, as a document region lies in a surface; WebKitGTK makes each web view
// a drag destination of GTK. The web view loads nothing and is destroyed with its window; sp_host_test_end ends its context.
// sp_host_test_composition_drags writes the count of the drag-motion and the drag-drop signals that the web view received.
const char *sp_host_test_composition_webview(void *window, double x, double y, double width, double height);
const char *sp_host_test_composition_drags(uint64_t *motions, uint64_t *drops);
// A drag source of files, as a file manager offers its files: a top-level GtkWindow at x and y of the screen with width and height
// in pixels whose child is a drag source of GTK for the button 1 that offers the URI list uris, one URI a line, with the copy action.
// GTK starts the drag when the pointer moves past the drag threshold with the button held over it, and speaks XDND to the window
// that it finds under the pointer. window is the X window of the source. sp_host_test_file_drag_report writes whether the drag
// ended (drag-end) and whether GTK reported its failure (drag-failed). sp_host_test_file_drag_close destroys the source.
const char *sp_host_test_file_drag_source(int x, int y, int width, int height, const char *uris, unsigned long *window);
const char *sp_host_test_file_drag_report(bool *ended, bool *failed);
const char *sp_host_test_file_drag_close(void);

// The sampler of the stack pointer of the main thread, which the tests of the Go framework adapters run while the host runs its
// main-thread steps (docs/spec/hosts.md#main-thread-of-the-wails-host), with the functions of the same names of the macOS
// host_test_api.h. The sampler thread reads the stack pointer of the main thread in a loop while a phase is set and counts, for
// each phase, the samples and the samples whose stack pointer lies outside the stack of the main thread, with the first of those.
// A thread that waits in the kernel has its user stack pointer in /proc/self/task/<tid>/syscall, which the kernel writes only
// while the thread does not run; a thread that runs answers the sample signal of the library (sp_stall_sample_stack_pointer_for_test
// of stall_sample.h), whose handler stores the interrupted registers. The signal interrupts a wait of the thread in the kernel, such
// as the poll of the default main context, which then returns EINTR and wakes the main loop, so a waiting thread is read without it.
//
// sp_host_test_sampler_capture_main records the calling thread and the bounds of its stack and returns 1 on the main thread and 0
// on any other. sp_host_test_sampler_start starts the sampler thread and returns 0, -1 before a capture, or the error number of
// pthread_create; each start requires one stop, which joins the thread and returns the error number of pthread_join. Phase -1 pauses
// the sampling, and a phase is below SP_HOST_TEST_SAMPLER_PHASES. A read that fails counts as a failure with its negative error
// number as the last failure: a sample signal that the thread did not answer in time is -ETIMEDOUT, and a read while a sample of
// the threads runs (sp_stall_sample) is -EBUSY.
enum {
    SP_HOST_TEST_SAMPLER_PHASES = 8,
};
int sp_host_test_sampler_capture_main(void);
int sp_host_test_sampler_start(void);
int sp_host_test_sampler_stop(void);
void sp_host_test_sampler_set_phase(int phase);
uint64_t sp_host_test_sampler_phase_samples(int phase);
// Blocks until the running sampler took count samples of phase; the sample that reaches the count wakes it.
void sp_host_test_sampler_await_samples(int phase, uint64_t count);
// The samples of phase that the sampler read from /proc while the thread waited in the kernel, without a signal.
uint64_t sp_host_test_sampler_phase_waiting(int phase);
uint64_t sp_host_test_sampler_phase_outside(int phase);
uintptr_t sp_host_test_sampler_phase_first_outside(int phase);
uint64_t sp_host_test_sampler_failure_count(void);
int sp_host_test_sampler_failure_last(void);
uintptr_t sp_host_test_sampler_stack_low(void);
uintptr_t sp_host_test_sampler_stack_high(void);

// The recorder of the main run loop, which the stall check of the Go framework adapters reads (tests/platform/stallcheck), as the
// recorder of the macOS test library records the observer of the main run loop. On Linux the main run loop is the default GLib
// main context: the recorder installs the poll hook of the stall watch (sp_stall_set_poll_hook_for_test), so it keeps each wait
// (SP_HOST_TEST_RUN_LOOP_BEFORE_WAITING) and each wake (SP_HOST_TEST_RUN_LOOP_AFTER_WAITING) that the watch observes, with the time
// on the clock of sp_mono_ns, the counts of the watch (sp_stall_counts) and, for a wait with a timeout, the timeout of its poll as
// the time until its next timer. The context has one mode, so every entry is in the default mode. The recorder keeps up to
// SP_HOST_TEST_RECORDER_CAPACITY entries and counts the activities beyond them as dropped. sp_host_test_recorder_start clears the
// entries and starts keeping them; sp_host_test_recorder_stop stops and returns the number of entries that it kept;
// sp_host_test_recorder_entry_at returns 0 for an index at or past that number or for an entry whose writer has not finished.
enum {
    SP_HOST_TEST_RECORDER_CAPACITY = 4096,
    SP_HOST_TEST_RUN_LOOP_BEFORE_WAITING = 1,
    SP_HOST_TEST_RUN_LOOP_AFTER_WAITING = 2,
};
void sp_host_test_recorder_start(void);
uint64_t sp_host_test_recorder_stop(void);
uint64_t sp_host_test_recorder_dropped(void);
int sp_host_test_recorder_entry_at(uint64_t index, uint64_t *at, int32_t *activity, int32_t *default_mode, int32_t *has_timer,
    int64_t *timer_in, uint64_t *sent_in_wait, uint64_t *answered);
