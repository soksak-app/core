// The sample of the threads of a stalled host on Linux (docs/spec/hosts.md#linux-thread-sample). For one second, the thread that
// samples reads the kernel state of every other thread of the process from /proc and sends each thread that accepts it the sample
// signal; the handler of the signal stores the registers of the thread and waits until the sampling thread copied the stack of the
// thread, and the sampling thread unwinds the copy with libdw of elfutils after the thread runs again.
#pragma once

#include <signal.h>
#include <stdbool.h>
#include <stdint.h>
#include <sys/types.h>

// The signal of the sample. The Go runtime, Rust, GLib, GTK and WebKitGTK use no real-time signal of this number, and the handler
// of the library is the only handler of it from its installation to the end of the process.
#define SP_STALL_SAMPLE_SIGNAL (SIGRTMIN + 6)

// Installs the handler of the sample signal once for the process. sp_block_async_signals calls it before it leaves the signal
// unblocked on the main thread, so no other handler of the signal runs there. Returns 0 or the error number of sigaction.
int sp_stall_sample_install(void);

// Writes the kernel state of every thread of the process and the stacks of the threads that answer the sample signal, sampled
// every 10 ms for one second, into the file path. The calling thread is not sampled. Returns true, or false with a text that the
// caller frees in *error. One sample runs at a time; a call while another runs fails.
bool sp_stall_sample(const char *path, char **error);

// Reads the stack pointer of the thread tid of this process through the sample signal, as a sample reads the registers of a
// thread, and releases the thread at once, for the sampler of the stack of the main thread of the host tests
// (tests/platform/linux/support/host_test_api.h). Returns 0 with the stack pointer in *sp, -EBUSY while a sample runs,
// -ETIMEDOUT when the thread did not answer the signal in time or left the handler before its release, or the negative error
// number of the kernel.
int sp_stall_sample_stack_pointer_for_test(pid_t tid, uintptr_t *sp);
