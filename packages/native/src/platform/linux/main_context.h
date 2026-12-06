#pragma once

#include <stdbool.h>

// The default GLib main context of a framework whose event loop runs no GLib loop, the gpuikit host on Linux
// (docs/spec/hosts.md#linux-state). GTK, GDK and WebKitGTK attach their sources to the default main context and run their
// callbacks there, and GPUI runs its own calloop loop on the main thread and keeps its loop handle private (`loop_handle` of the
// X11 client of gpui-pre-linux 0.3.15 is `pub(crate)`, and `LinuxPlatform::run` takes the loop out of the platform), so no GLib
// file descriptor can be a source of that loop. The library therefore runs the iterations step by step: a watch thread of the
// library waits through the poll function of the context (g_main_context_get_poll_func), as g_main_context_iteration does, so an
// observer of that function such as the stall watch sees each wait, on the file descriptors and the timeout that
// g_main_context_query gave, calls ready when the wait
// ends, and the framework then runs sp_main_context_dispatch on the main thread, which checks and dispatches the sources and
// hands the next wait to the watch thread. The watch thread waits on the file descriptors of the sources; it neither repeats a
// wait on a timer nor reads a source itself.
//
// GLib wakes the context only when a thread that does not own it attaches a source. A source that the main thread attaches
// outside a dispatch wakes nobody, so the framework calls sp_main_context_wake after such work and the next iteration queries
// the sources again.
//
// A failed wait other than an interrupted one is the record `glib main context: poll: <error>` of sp_log_error, and the watch
// thread ends, so no further ready call comes. The watch thread ends with the process.

// The call that tells the framework that a wait of the watch thread ended; the library calls it in a task of hostRunOnWorker
// (main_thread_linux.h) on the watch thread, or on the main thread at a later start, so it only hands the event to the event loop
// of the framework.
typedef void (*sp_main_context_ready)(void *context);

// Acquires the default main context on the calling thread, which runs it until the process ends, prepares the first wait and
// starts the watch thread, which calls ready with context after each wait. A later start, as for a second application of the
// framework in the same process, keeps the watch thread and replaces ready and context: each later end of a wait calls the new
// ready, and a wait that ended before the start calls it at once. Returns false and sets *error to a text that the caller frees
// with free when another thread owns the default main context or the watch thread does not start.
bool sp_main_context_start(sp_main_context_ready ready, void *context, char **error);

// Checks and dispatches the sources of the wait that ended, prepares the next wait and hands it to the watch thread. Call it once
// after each ready call. Returns false and sets *error to a text that the caller frees with free when no wait ended since the
// last dispatch, which dispatches nothing.
bool sp_main_context_dispatch(char **error);

// Wakes the wait of the watch thread, so the next iteration queries the sources that the main thread attached outside a
// dispatch.
void sp_main_context_wake(void);

// The functions above on the thread that runs the default GLib main context, for the framework adapter.
bool main_sp_main_context_start(sp_main_context_ready ready, void *context, char **error);
bool main_sp_main_context_dispatch(char **error);
void main_sp_main_context_wake(void);
