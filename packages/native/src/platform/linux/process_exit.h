#pragma once

#include <stdbool.h>
#include <sys/types.h>

typedef void (*sp_process_exit_done)(void *context, bool exited);

// Passes exited true to done when the process with pid ends. A process that no longer exists has ended, and so has a process that
// ended and waits for its parent to reap it. The wait reads the process file descriptor of the kernel (pidfd_open), which becomes
// readable when the process ends, through a source of the default GLib main context, and has no limit: only that end or
// sp_process_exit_end ends it. Call on the thread of the default GLib main context; done is called once on that thread, in a later
// iteration of the context also when the process no longer exists.
void sp_process_when_exited(pid_t pid, sp_process_exit_done done, void *context);

// Ends the wait that sp_process_when_exited registered with context and has not answered: done is called with exited false
// before this returns. A wait that answered already is left alone. Call on the thread of the default GLib main context.
void sp_process_exit_end(void *context);
