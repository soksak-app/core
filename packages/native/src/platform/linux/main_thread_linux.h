#pragma once

#include <stdbool.h>

// The main-thread functions of the framework on Linux (docs/spec/hosts.md#linux-state). They have the roles of the functions of
// main_thread.h: hostRunOnWorker runs a task on the worker of the framework while the main thread waits, and hostRunOnMain runs
// a call on the main thread, the thread that runs the default GLib main context, while the worker waits. Each returns when the
// task returned. A task is a C function with a context pointer instead of a block, because GCC compiles no block and Linux has
// no block runtime, so a cgo, purego or Rust binding passes and calls a function pointer.
//
// Both are required: a call of one that is not installed ends the process with its name, because running the task on the
// calling thread would run Go code or a GTK call on the wrong thread.
typedef void (*sp_main_thread_task)(void *context);
typedef void (*sp_main_thread_function)(sp_main_thread_task task, void *context);

void hostRunOnWorker(sp_main_thread_task task, void *context);
void hostRunOnMain(sp_main_thread_task task, void *context);

// hostInstallMainThread installs the functions of the framework.
void hostInstallMainThread(sp_main_thread_function worker, sp_main_thread_function main);

// hostMainThreadInstalled reports for each of the two functions whether it is installed.
void hostMainThreadInstalled(bool *worker, bool *main);
