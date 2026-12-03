// The one entrance of the native library for every registration (observe.h, observe_glib.h): a registration stores
// native.observe.registered, a refused one native.observe.failed, each delivery is counted by its source, and a counted source stores
// its summary, which sp_observe_flush stores at once.
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include "observe_glib.h"
#include "support/event_wait.h"
#include "support/records.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The clock of the summaries, which the check moves, so the second of the rule passes without a sleep.
static uint64_t summaryNow = 1000000000ull;
static uint64_t summaryClock(void) { return summaryNow; }

static int readableCalls;
static gboolean readable(int fd, GIOCondition condition, gpointer data) {
    (void)condition;
    char byte;
    if (read(fd, &byte, 1) == 1 && data == &readableCalls) readableCalls++;
    return G_SOURCE_CONTINUE;
}

static int deadlineCalls;
static void deadlinePassed(gpointer data) {
    if (data == &deadlineCalls) deadlineCalls++;
}

static int signalCalls;
static void cancelled(GCancellable *cancellable, gpointer data) {
    (void)cancellable;
    if (data == &signalCalls) signalCalls++;
}

static int hookCalls;
static gboolean hooked(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint, (void)count, (void)values;
    if (data == &hookCalls) hookCalls++;
    return TRUE;
}

static GdkFilterReturn filtered(GdkXEvent *event, GdkEvent *translated, gpointer data) {
    (void)event, (void)translated, (void)data;
    return GDK_FILTER_CONTINUE;
}

static bool countReached(void *data) { return *(int *)data >= 1; }

int main(void) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    sp_observe_test_set_clock(summaryClock);
    testRecordsClear();

    check(sp_observe_counter("observe.test.counted", SP_OBSERVE_COUNT, "the deliveries of the check"),
        "a counter of the mode count registers");
    const test_record *registered = testRecordFind("native.observe.registered", "source", "observe.test.counted");
    check(registered && strcmp(testRecordString(registered, "kind"), "counter") == 0
            && strcmp(testRecordString(registered, "target"), "the deliveries of the check") == 0
            && strcmp(testRecordString(registered, "mode"), "count") == 0
            && json_object_get_int_member(registered->object, "registrations") == 1,
        "the registration stores native.observe.registered with its source, kind, target, mode and number");
    for (int index = 0; index < 3; index++) sp_observe_delivered("observe.test.counted");
    check(sp_observe_count("observe.test.counted") == 3, "each delivery is counted exactly");
    check(!testRecordFind("native.observe.counted", "source", "observe.test.counted"), "a delivery within the second stores no summary");
    sp_observe_flush();
    const test_record *summary = testRecordFind("native.observe.counted", "source", "observe.test.counted");
    check(summary && json_object_get_int_member(summary->object, "count") == 3 && json_object_get_int_member(summary->object, "total") == 3,
        "sp_observe_flush stores the summary of the deliveries since the earlier one");
    testRecordsClear();
    summaryNow += 1000000000ull;
    sp_observe_delivered("observe.test.counted");
    summary = testRecordFind("native.observe.counted", "source", "observe.test.counted");
    check(summary && json_object_get_int_member(summary->object, "count") == 1 && json_object_get_int_member(summary->object, "total") == 4,
        "a delivery a second after the earlier summary stores the next summary");

    check(!sp_observe_counter("Observe test", SP_OBSERVE_COUNT, "x")
            && testRecordFind("native.observe.failed", "source", "Observe test"),
        "a source name with another character is refused with native.observe.failed");
    check(!sp_observe_counter("observe.test.counted", SP_OBSERVE_RECORD, "x"), "a source registered with another mode is refused");
    testRecordsClear();
    sp_observe_delivered("observe.test.unknown");
    check(testRecordFind("native.observe.failed", "source", "observe.test.unknown") != NULL,
        "a delivery of a source that is not registered stores native.observe.failed");

    int ends[2];
    check(pipe(ends) == 0, "the pipe of the check opens");
    GSource *fd = sp_observe_fd("observe.test.fd", SP_OBSERVE_RECORD, ends[0], G_IO_IN, "the pipe of the check", readable, &readableCalls);
    check(fd && testRecordFind("native.observe.registered", "source", "observe.test.fd"), "a file descriptor source registers");
    check(write(ends[1], "x", 1) == 1, "the check writes the pipe");
    eventWait("the file descriptor source", countReached, &readableCalls);
    check(readableCalls == 1 && sp_observe_count("observe.test.fd") == 1
            && testRecordFind("native.observe.delivered", "source", "observe.test.fd"),
        "a readable descriptor runs the handler after its delivery is counted and recorded");
    check(!sp_observe_fd("observe.test.fd", SP_OBSERVE_RECORD, -1, G_IO_IN, "none", readable, NULL),
        "a negative file descriptor is refused");
    g_source_destroy(fd);
    g_source_unref(fd);

    GSource *deadline = sp_observe_deadline("observe.test.deadline", SP_OBSERVE_STORED, "the deadline of the check", deadlinePassed,
        &deadlineCalls);
    check(deadline && testRecordFind("native.observe.registered", "source", "observe.test.deadline"), "a deadline registers");
    g_source_set_ready_time(deadline, g_get_monotonic_time());
    eventWait("the deadline", countReached, &deadlineCalls);
    check(deadlineCalls == 1 && sp_observe_count("observe.test.deadline") == 1 && g_source_get_ready_time(deadline) == -1,
        "a deadline runs its handler once at its time and then waits without a time");
    g_source_destroy(deadline);
    g_source_unref(deadline);
    close(ends[0]);
    close(ends[1]);

    GCancellable *cancellable = g_cancellable_new();
    check(sp_observe_emission_hook("observe.test.hook", SP_OBSERVE_RECORD, G_TYPE_CANCELLABLE, "cancelled", hooked, &hookCalls),
        "an emission hook registers");
    gulong handler = sp_observe_signal("observe.test.signal", SP_OBSERVE_RECORD, cancellable, "cancelled", G_CALLBACK(cancelled),
        &signalCalls, 0);
    const test_record *signal = testRecordFind("native.observe.registered", "source", "observe.test.signal");
    check(handler != 0 && signal && strcmp(testRecordString(signal, "kind"), "signal") == 0
            && strcmp(testRecordString(signal, "target"), "GCancellable::cancelled") == 0,
        "a signal handler registers with the type of its instance and the signal as its target");
    g_cancellable_cancel(cancellable);
    check(signalCalls == 1 && hookCalls == 1 && sp_observe_count("observe.test.signal") == 1
            && sp_observe_count("observe.test.hook") == 1 && testRecordFind("native.observe.delivered", "source", "observe.test.signal"),
        "an emission calls the handler and the hook with their data after their deliveries are counted and recorded");
    g_signal_handler_disconnect(cancellable, handler);
    g_object_unref(cancellable);
    testRecordsClear();
    check(!sp_observe_emission_hook("observe.test.notify", SP_OBSERVE_RECORD, G_TYPE_OBJECT, "notify", hooked, NULL)
            && testRecordFind("native.observe.failed", "source", "observe.test.notify"),
        "a signal that takes no emission hooks is refused with native.observe.failed");
    check(!sp_observe_signal("observe.test.missing", SP_OBSERVE_RECORD, NULL, "cancelled", G_CALLBACK(cancelled), NULL, 0)
            && !sp_observe_gdk_filter("observe.test.filter", SP_OBSERVE_COUNT, NULL, "none", filtered, NULL),
        "a signal handler without an instance and a filter without a window are refused");
    return failures ? 1 : 0;
}
