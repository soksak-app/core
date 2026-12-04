// The live count of the library objects of a window on Linux (window_objects.h): the registration of the main web view adds its
// composition and its input registration, each surface host adds one, and the destruction of the window returns the count to the
// baseline, which a wait that sp_window_objects_when registered before the destruction answers once on the thread of the default
// main context. A wait without expected counts answers the count of now in a later iteration, sp_window_objects_end answers an open
// wait with reached false, and the host API answers through the diagnostic callback window_objects_counted.
#define _GNU_SOURCE
#include "host_api_webview.h"
#include "host_api_window_objects.h"
#include "host_callbacks.h"
#include "window_objects.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "support/records.h"

#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED)

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static bool same(sp_window_objects left, sp_window_objects right) {
    return left.windowCompositions == right.windowCompositions && left.surfaceHosts == right.surfaceHosts &&
        left.inputRegistrations == right.inputRegistrations;
}

static void describe(const char *what, sp_window_objects counts) {
    fprintf(stderr, "%s: {windowCompositions %ld, surfaceHosts %ld, inputRegistrations %ld}\n", what, counts.windowCompositions,
        counts.surfaceHosts, counts.inputRegistrations);
}

typedef struct {
    int calls;
    bool mainThread;
    bool reached;
    sp_window_objects counts;
} countAnswer;

static void counted(void *context, const sp_window_objects *counts, bool reached) {
    countAnswer *answer = context;
    answer->calls++;
    answer->mainThread = gettid() == getpid();
    answer->reached = reached;
    answer->counts = *counts;
}

static bool answeredOnce(void *context) { return ((countAnswer *)context)->calls != 0; }

// The answers of the host API: the context and the answer of the last callback.
static int hostCalls;
static uintptr_t hostContext;
static sp_window_objects hostCounts;
static bool hostReached;
static void hostCounted(uintptr_t context, long compositions, long hosts, long registrations, bool reached) {
    hostCalls++;
    hostContext = context;
    hostCounts = (sp_window_objects){compositions, hosts, registrations};
    hostReached = reached;
}

static bool hostAnsweredCount(void *count) { return hostCalls >= *(int *)count; }

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    testRecordsStoreEverything();
    sp_host_diagnostic_callbacks diagnostics = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED_ENTRY)
    };
    diagnostics.window_objects_counted = hostCounted;
    check(sp_host_diagnostic_callbacks_install(&diagnostics) == NULL, "the diagnostic callback table installs");

    sp_window_objects baseline = sp_window_objects_count();
    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    check(failure == NULL, "the main web view is registered");
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    check(main_sp_surface_create((uintptr_t)window.window) != NULL, "a surface host is created");
    void *closing = main_sp_surface_create((uintptr_t)window.window);
    check(closing != NULL, "a second surface host is created");
    sp_window_objects open = sp_window_objects_count();
    sp_window_objects expected = {baseline.windowCompositions + 1, baseline.surfaceHosts + 2, baseline.inputRegistrations + 1};
    describe("open", open);
    check(same(open, expected), "a window with a main web view and two surface hosts counts one composition, two hosts and one "
                                "input registration");
    main_sp_surface_close(closing);
    sp_window_objects closed = sp_window_objects_count();
    describe("one host closed", closed);
    check(closed.surfaceHosts == baseline.surfaceHosts + 1, "a closed surface host leaves the count");

    countAnswer released = {0};
    sp_window_objects_when(&baseline, counted, &released);
    check(released.calls == 0, "a wait for the baseline does not answer while the window lives");
    gtk_widget_destroy(GTK_WIDGET(window.window));
    eventWait("the count of the baseline after the destruction of the window", answeredOnce, &released);
    describe("released", released.counts);
    check(released.calls == 1 && released.mainThread && released.reached && same(released.counts, baseline),
        "the destruction of the window returns the count to the baseline, answered once on the main thread");

    countAnswer now = {0};
    sp_window_objects_when(NULL, counted, &now);
    check(now.calls == 0, "a wait without expected counts answers in a later iteration of the main context");
    eventWait("the count without expected counts", answeredOnce, &now);
    check(now.calls == 1 && now.reached && same(now.counts, baseline), "a wait without expected counts answers the count of now");

    countAnswer ended = {0};
    sp_window_objects unreachable = {baseline.windowCompositions + 5, 0, 0};
    sp_window_objects_when(&unreachable, counted, &ended);
    sp_window_objects_end(&ended);
    check(ended.calls == 1 && !ended.reached && same(ended.counts, baseline),
        "the end of an open wait answers the count of now with reached false before it returns");
    sp_window_objects_end(&ended);
    check(ended.calls == 1, "the end of a wait that answered already gives nothing");
    check(released.calls == 1 && now.calls == 1, "each answered wait answered once");

    countWhen(NULL, 61);
    int one = 1;
    eventWait("the answer of countWhen", hostAnsweredCount, &one);
    check(hostCalls == 1 && hostContext == 61 && hostReached && same(hostCounts, baseline),
        "countWhen without expected counts answers its context the count of now");
    countWhen(&unreachable, 67);
    endCountWait(67);
    check(hostCalls == 2 && hostContext == 67 && !hostReached && same(hostCounts, baseline),
        "endCountWait answers its context with reached false");
    endCountWait(67);
    check(hostCalls == 2, "endCountWait of a wait that answered gives nothing");

    mainWindowEnd();
    return failures ? 1 : 0;
}
