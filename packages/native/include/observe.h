// The one entrance of the native library for every observer, monitor, key-value observer, run loop observer, dispatch source, Apple
// event handler, timer, display link, delegate and counter (docs/spec/logging.md#entrances). A registration is made only through these functions:
// each records the registration as the event `native.observe.registered` (or `native.observe.failed` at the level error when the
// platform refuses it) and counts every delivery by the name of its source, so a new registration is covered without a record at its
// call site. `make check-events` rejects the registration API outside observe.m.
//
// A `source` names one kind of registration (1 to 63 characters of a to z, 0 to 9 and `._-`); all registrations of a source
// share its counts. The delivery of a block is recorded by the block this entrance installs; a selector, a key-value observer, an
// Apple event handler and a delegate call sp_observe_delivered(source) first in the method that receives the delivery.
//
// A delivery is recorded in one of three modes:
//   SP_OBSERVE_RECORD  each delivery is the event `native.observe.delivered` {source, count} at the level debug, in order, with the
//                      real time of the delivery. It is for deliveries at the speed of a person or slower.
//   SP_OBSERVE_COUNT   each delivery increments an exact count. At most once per second a delivery stores the event
//                      `native.observe.counted` {source, count, total, micros} with the count since the earlier summary, so no
//                      delivery is lost from the count and a delivery at the speed of a frame costs one atomic add and no allocation.
//                      The first summary comes one interval after the first registration of the source. The count after the last
//                      summary is stored by sp_observe_flush and is readable with sp_observe_count. A closed gate of the class frame
//                      leaves the summary due, without a count of the gate, and the first summary after it opens holds the count.
//   SP_OBSERVE_STORED  the receiver stores an event of its own for each occurrence, so the entrance only counts (sp_observe_count). It
//                      is for a delivery whose event carries more than the delivery.
//
// No function of this header allocates for a delivery. Every function runs on any thread unless a platform call says otherwise.
// The registrations that take objects, blocks and selectors of the platform are declared by the implementation of each system:
// observe_objc.h of the darwin implementation.
#pragma once

#include <stdbool.h>
#include <stdint.h>

typedef enum { SP_OBSERVE_RECORD = 0, SP_OBSERVE_COUNT = 1, SP_OBSERVE_STORED = 2 } sp_observe_mode;

// Registers `source` for occurrences that the native library tells apart itself, with no registration of the platform: the code that
// decides an occurrence calls sp_observe_delivered(source). `target` names what is counted. Returns false after the event
// `native.observe.failed` when the source or the mode is invalid.
bool sp_observe_counter(const char *source, sp_observe_mode mode, const char *target);

// Counts one delivery of `source` and stores its record by the mode of the source.
void sp_observe_delivered(const char *source);

// The exact number of deliveries of `source` since the process started, or 0 for a source that was never registered.
unsigned long long sp_observe_count(const char *source);

// Stores the summary of every source of the mode SP_OBSERVE_COUNT that has deliveries after its last summary.
void sp_observe_flush(void);

// The second between two summaries as an input of a check (docs/spec/logging.md#policy): sets the clock that the summaries of the
// sources of the mode SP_OBSERVE_COUNT read, before the first registration of such a source; NULL sets the monotonic clock again.
void sp_observe_test_set_clock(uint64_t (*now)(void));
