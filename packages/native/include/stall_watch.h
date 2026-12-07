// The heartbeat of the stall watch of a host and the state of the main run loop that it reads (docs/spec/logging.md, stalls). A
// run loop that waits for an event cannot be stalled, so a watch sends it no heartbeat and does not wake it. The functions run on
// the thread of the watch; two observers on the main run loop write the state, and no code of a host runs on the main thread for
// it. The first call of either function installs the observers.
#pragma once

#include <stdbool.h>
#include <stdint.h>

// Sends a heartbeat that a C block answers on the main thread, in the common modes, so a modal dialog, a menu or a drag does not
// hold it back while the run loop turns. Both times are on the clock of sp_mono_ns: `now` is the time of the call and `answered`
// the time of the last answer. A wake of the run loop and the start of its wait are answers, because the main thread ran at both;
// while no answer exists, `answered` is the time of the first heartbeat. While the run loop waits this sends nothing and both
// times are the time at which the wait started, so a stall that ended in that wait has its end and no lateness is read.
void sp_stall_heartbeat(uint64_t *now, uint64_t *answered);

// Marks the current turn of the main run loop as a turn that ran work of the recording of a check (capture.m). The watch counts each
// turn at the start of its wait, as `stall_watch.capture_turns` when the turn ran such work and as `stall_watch.turns` otherwise, so a
// check that records an idle window tells the wakes that its recording causes from the wakes of work. Main thread only.
void sp_stall_mark_capture_work(void);

// Reads the scheduling priority of the process and the CPU time that its threads used, in nanoseconds, for the records of a stall
// (docs/spec/logging.md, stalls): the priority is 4 while the system runs the process in the background, and the CPU time tells a
// process that ran from one that the system did not run. It returns 0, or the errno of the read that failed.
int sp_stall_schedule(int32_t *priority, uint64_t *cpu_ns);

// Blocks the calling thread while the main run loop waits for an event, and returns at once while it does not. It takes no timer.
// A wake that ends in the next wait before this thread runs keeps it blocked, because nothing of that turn was late.
void sp_stall_await_awake(void);

// The counts of the heartbeats since the start of the process: those that sent their block to the main thread, those that the
// watch decided in a wait of the run loop, and the blocks that ran. A test reads them to state that the watch sent nothing through a wait.
// On Linux the heartbeat sends nothing (stall_watch.c): a send is a wake of the default main context that the watch makes, which
// only the fault injection below makes, and an answer is a poll of the context.
void sp_stall_counts(uint64_t *sent, uint64_t *sent_in_wait, uint64_t *answered);

// The state of the main thread at the moment of the call as JSON {waits, turn_ms, frames}: whether its run loop waits, the time
// since the wake that started its running turn, and its frames. It returns the length written, the length needed when size is too
// small, or -1 before the first wake of the run loop or when the thread cannot be read.
int32_t sp_stall_main_stack(char *buffer, int32_t size);

// The fault injection of the checks: while it is set, the next sp_stall_await_awake that finds the run loop waiting sends a heartbeat
// into that wait and returns instead of blocking, as a watch that does not block through a wait does, and clears it. A send that
// another wake of the run loop overtook reaches no wait and leaves it set for the next wait.
void sp_stall_set_send_in_next_wait_for_test(bool send);

// The hook of the checks that hears that a thread blocks in sp_stall_await_awake, which no event of the system tells: the thread
// calls it each time it is counted as blocked, before it blocks, so a wake from then on ends that block. NULL removes it.
void sp_stall_set_blocked_hook_for_test(void (*blocked)(void));

// The hook of the checks that holds a heartbeat between its read of the state of the run loop and its send: sp_stall_heartbeat
// calls it after it read that the run loop does not wait and before it sends, so a check lets the run loop start its wait at that
// point. NULL removes it. Only the macOS library has it, because the heartbeat of Linux sends nothing.
void sp_stall_set_send_hook_for_test(void (*send)(void));

// The hook of the checks that hears each wait of the main run loop and its wake on the thread of the run loop: the watch calls it
// with wake false and the timeout of the poll before it reads the wait, and with wake true after it read the wake, so a send of
// the watch into a wait lies between the two calls. NULL removes it. Only the Linux library has it, where the run loop is the
// default GLib main context and the timeout is that of its poll in milliseconds, -1 without a timeout; the recorder of the macOS
// tests observes the run loop itself.
void sp_stall_set_poll_hook_for_test(void (*hook)(bool wake, int timeout));
// The time in nanoseconds that the copies of the description of the main run loop took since the start of the process, which the
// checks compare with the time of the turns that they run.
uint64_t sp_stall_description_ns_for_test(void);
