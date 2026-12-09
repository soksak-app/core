#pragma once

#include <stdbool.h>
#include <stdint.h>

// The main-thread protocol of the purego build of a Go host on macOS (docs/spec/hosts.md#main-thread-of-the-wails-host). It has
// the roles of the protocol of Linux (main_thread_linux.h): the main thread runs only C, AppKit and WebKit from the start of the
// loop until the process ends, and the worker, a goroutine locked to its thread, runs every Go callback that the main thread
// enters. The purego fork calls two hooks of this file: the callback hook in place of crosscall2, which enters a Go callback, and
// the call hook in place of syscallX, which makes a call that purego prepared in a block of registers, among them each
// Objective-C message of the objc package of the fork. The two directions exchange records through one slot each, and each side
// waits on a condition variable of its own.
//
// - A callback that the main thread enters is a step: the main thread puts it in the slot of the worker and waits until the
//   worker entered and left it. The worker runs each step in an autorelease pool, at the user-interactive class of the main
//   thread, because a condition variable passes no priority.
// - A call of the main thread runs at once. A call of the worker, which runs only in steps, goes through the slot of the main
//   thread, which runs only those calls while it waits in a step, in the pool of the step; a callback that such a call emits is a
//   nested step of the waiting worker.
// - A call, a callback and a task of any other thread run on that thread, as the main-thread functions of main_thread.h always
//   did on macOS: work of another thread reaches the main thread through its framework or through a main queue.
// - The start installs the task entries of the protocol as the main-thread functions of main_thread.h: hostRunOnWorker runs a
//   block on the worker, from the main thread as a step, and hostRunOnMain runs a block on the main thread by the rules of a
//   call. Each returns when the block returned.
// - A protocol error (a slot that holds a record when a side puts another, a hook before the start, a second start, a start on
//   a thread other than the main thread, a worker loop on the main thread or a second worker loop, an installation after the
//   start, a start after an installation) writes `main-thread protocol: <where>: <reason>` to the standard error and aborts,
//   because no Go code may run on the main thread to report it.
//
// sp_main_thread_enter has the form of crosscall2 and sp_main_thread_call_function the form of syscallX.
typedef void (*sp_main_thread_enter)(void *function, void *frame, int count, uintptr_t context);
typedef void (*sp_main_thread_call_function)(void *block);

// sp_main_thread_start records the calling thread, which must be the main thread, as the main thread and the functions that
// finish a callback and a call, and installs the task entries of the protocol. It runs once, before every other function of the
// protocol.
void sp_main_thread_start(sp_main_thread_call_function call, sp_main_thread_enter enter);

// sp_main_thread_worker_loop records the calling thread as the worker and runs each step that the main thread hands it. It runs
// once, on a thread other than the main thread, and does not return.
void sp_main_thread_worker_loop(void);

// sp_main_thread_callback is the callback hook and sp_main_thread_call the call hook of the purego fork.
void sp_main_thread_callback(void *function, void *frame, int count, uintptr_t context);
void sp_main_thread_call(void *block);

// sp_main_thread_is_worker reports whether the calling thread is the worker.
bool sp_main_thread_is_worker(void);

// sp_main_thread_run sends run to application, the shared application of AppKit, on the main thread; when run returns it calls
// ended with 0, which the callback hook hands to the worker as a step, and then turns the main run loop until another thread
// ends the process. It does not return.
typedef void (*sp_main_thread_ended)(int status);
int sp_main_thread_run(void *application, sp_main_thread_ended ended);
