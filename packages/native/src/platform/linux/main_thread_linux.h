#pragma once

#include <stdbool.h>
#include <stdint.h>

// The main-thread functions of the framework on Linux (docs/spec/hosts.md#linux-state). They have the roles of the functions of
// main_thread.h: hostRunOnWorker runs a task on the worker of the framework while the main thread waits, and hostRunOnMain runs
// a call on the main thread, the thread that runs the default GLib main context, while the worker waits. Each returns when the
// task returned. A task is a C function with a context pointer instead of a block, because GCC compiles no block and Linux has
// no block runtime, so a cgo, purego or Rust binding passes and calls a function pointer.
//
// A host gives the library its two functions in one of two ways. A host whose code runs on any thread, such as the Rust host,
// installs functions of its own with hostInstallMainThread. A Go host starts the main-thread protocol below, whose start installs
// the task entries of the protocol, because no Go code may run on the main thread. A host does one of the two: an installation
// after the start of the protocol and a start after an installation are protocol errors.
//
// Both are required: a call of one that is not installed ends the process with its name, because running the task on the
// calling thread would run Go code or a GTK call on the wrong thread.
typedef void (*sp_main_thread_task)(void *context);
typedef void (*sp_main_thread_function)(sp_main_thread_task task, void *context);

void hostRunOnWorker(sp_main_thread_task task, void *context);
void hostRunOnMain(sp_main_thread_task task, void *context);

// hostInstallMainThread installs the functions of a host that runs no main-thread protocol.
void hostInstallMainThread(sp_main_thread_function worker, sp_main_thread_function main);

// hostMainThreadInstalled reports for each of the two functions whether it is installed.
void hostMainThreadInstalled(bool *worker, bool *main);

// The main-thread protocol of the purego build of a Go host (docs/spec/hosts.md#main-thread-of-the-wails-host). The main thread
// runs only C, GTK and WebKitGTK from the start of the loop until the process ends, and the worker, a goroutine locked to its
// thread, runs every Go callback that the main thread enters. The purego fork calls two hooks of this file: the callback hook in
// place of crosscall2, which enters a Go callback, and the call hook in place of syscallX, which makes a call that purego
// prepared in a block of registers. The two directions exchange records through one slot each, and each side waits on a futex
// word of its own.
//
// - A callback that the main thread enters is a step: the main thread puts it in the slot of the worker and waits until the
//   worker entered and left it. A callback that another thread enters runs on that thread.
// - A call of the main thread runs at once. A call of the worker, which runs only in steps, goes through the slot of the main
//   thread, which runs only those calls while it waits in a step; a callback that such a call emits is a nested step of the
//   waiting worker. A call of any other thread runs from an idle source of the default main context, which the main thread owns
//   from its start, so it never runs while the main thread waits in a step.
// - The start installs the task entries of the protocol as the main-thread functions: hostRunOnWorker runs a task on the worker,
//   from the main thread as a step and on the worker at once, and hostRunOnMain runs a task on the main thread by the rules of a
//   call. Each returns when the task returned.
// - A protocol error (a slot that holds a record when a side puts another, a hook before the start, a task for the worker from
//   a thread that is neither the main thread nor the worker, an installation after the start, a start after an installation)
//   writes `main-thread protocol: <where>: <reason>` to the standard
//   error and aborts, because no Go code may run on the main thread to report it.
//
// sp_main_thread_enter has the form of crosscall2 and sp_main_thread_call_function the form of syscallX.
typedef void (*sp_main_thread_enter)(void *function, void *frame, int count, uintptr_t context);
typedef void (*sp_main_thread_call_function)(void *block);

// sp_main_thread_start records the calling thread as the main thread and the functions that finish a callback and a call,
// acquires the default main context, which the main thread keeps until the process ends, and installs the task entries of the
// protocol. It runs once, before every other function of the protocol.
void sp_main_thread_start(sp_main_thread_call_function call, sp_main_thread_enter enter);

// sp_main_thread_worker_loop records the calling thread as the worker and runs each step that the main thread hands it. It runs
// once, on a thread other than the main thread, and does not return.
void sp_main_thread_worker_loop(void);

// sp_main_thread_callback is the callback hook and sp_main_thread_call the call hook of the purego fork.
void sp_main_thread_callback(void *function, void *frame, int count, uintptr_t context);
void sp_main_thread_call(void *block);

// sp_main_thread_is_worker reports whether the calling thread is the worker.
bool sp_main_thread_is_worker(void);

// sp_main_thread_run runs the loop of the framework on the main thread, calls ended with its status, which the callback hook
// hands to the worker as a step, and then iterates the default main context until another thread ends the process. It does not
// return.
typedef int (*sp_main_thread_loop)(void *application, int count, char **arguments);
typedef void (*sp_main_thread_ended)(int status);
int sp_main_thread_run(sp_main_thread_loop loop, void *application, int count, char **arguments, sp_main_thread_ended ended);
