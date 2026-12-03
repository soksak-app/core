// The waits of the native checks (docs/spec/verification.md): a wait runs the default GLib main context on the main thread until
// its condition holds and judges the condition again after each iteration of the context, which dispatches the sources that are
// ready, such as a queued call, an event of the X server or the wake of eventWake. A wait has no limit: the limit of the case
// ends a wait whose event does not come. A condition that another thread changes calls eventWake after the change, because a
// change of memory dispatches no source of the context.
#pragma once

#include <stdbool.h>

/// Wakes the wait of the main thread so it judges its condition again. Any thread may call it.
void eventWake(void);

/// Runs the default GLib main context until done(context) returns true. what names the event that the wait waits for; it is
/// written once as `WAIT <what>` when the wait does not end at once, so the output of a case that its limit ended names the
/// wait. Only the main thread waits.
void eventWait(const char *what, bool (*done)(void *context), void *context);
