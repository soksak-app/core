#pragma once

#include <stdbool.h>
#include <stdint.h>

// The blocks of the functions of a host that binds no Objective-C (docs/spec/hosts.md#native-hosts). A native function that takes
// a block takes a block of one of these constructors from the Rust host: the constructor returns a heap block that calls function
// with context and the arguments of the block, and the block calls release with context when its last copy is released, on the
// thread that releases it. The caller owns the returned copy and releases it once with sp_block_release; a native function that
// keeps a block copies it, so the caller may release its copy as soon as the call returned. A constructor without a function or
// without a release returns NULL and writes the reason to the application log.
typedef void (*sp_block_release_function)(void *context);

// ^(void)
void *sp_block_void(void (*function)(void *context), void *context, sp_block_release_function release);
// ^(int)
void *sp_block_int(void (*function)(void *context, int value), void *context, sp_block_release_function release);
// ^(bool)
void *sp_block_bool(void (*function)(void *context, bool value), void *context, sp_block_release_function release);
// ^(const char *)
void *sp_block_text(void (*function)(void *context, const char *text), void *context, sp_block_release_function release);
// ^(void *)
void *sp_block_pointer(void (*function)(void *context, void *pointer), void *context, sp_block_release_function release);
// ^(int, const char *)
void *sp_block_int_text(void (*function)(void *context, int value, const char *text), void *context,
    sp_block_release_function release);
// ^(double, const char *)
void *sp_block_double_text(void (*function)(void *context, double value, const char *text), void *context,
    sp_block_release_function release);
// ^(uint64_t, const char *)
void *sp_block_u64_text(void (*function)(void *context, uint64_t value, const char *text), void *context,
    sp_block_release_function release);
// ^(const char *, unsigned long long)
void *sp_block_text_u64(void (*function)(void *context, const char *text, unsigned long long value), void *context,
    sp_block_release_function release);

// Runs a block without arguments that the library hands to the host, such as the task of the main-thread functions
// (main_thread.h).
void sp_block_run(void *block);
// Copies a block that the host keeps beyond the call that gave it, and releases a copy of the host.
void *sp_block_copy(void *block);
void sp_block_release(void *block);
