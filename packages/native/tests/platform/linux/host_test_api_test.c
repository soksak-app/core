// The native test interface of the host tests on Linux (support/host_test_api.h): the call function and the enter function that
// a test passes to the start of the main-thread protocol end the process with their name; a test window is a GtkWindow of its size that is shown where it is not on screen, its creation and its close
// refuse another thread, a size that is not positive and finite and a missing result, the titled window has the decorations of the
// window manager, the main web view fills the box of the window and loads a page of the fixture folder and refuses another name,
// its wait runs on a thread that is not the main thread, and the reads of the library refuse another thread and a missing window,
// and the end of the interface refuses an open window and leaves no child process of the test. The sampler of the main thread finds
// the stack pointer of the main thread inside its stack and outside it, while the thread runs and while it waits. The recorder of
// the main run loop keeps each wait of the default main context with the timeout of its poll and each wake, with the counts of the
// stall watch, so a send of the watch into a wait shows in the wake that ends it, and it counts the activities beyond its capacity.
#define _GNU_SOURCE
#include "support/event_wait.h"
#include "support/host_test_api.h"
#include "support/main_window.h"
#include "stall_watch.h"
#include "window_facts.h"

#include <errno.h>
#include <math.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <ucontext.h>
#include <unistd.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed && detail) fprintf(stdout, "PASS: %s: %s\n", name, detail);
    else if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

// Runs a function of the interface on a thread of its own, as a test goroutine runs it, and returns its message.
typedef struct {
    void *window;
    void *webview;
    const char *message;
    gint returned;
} offMainCall;

static gpointer createOffMain(gpointer data) {
    offMainCall *call = data;
    call->message = sp_host_test_window_create(100, 100, &call->window);
    return NULL;
}

static gpointer loadedOffMain(gpointer data) {
    offMainCall *call = data;
    call->message = sp_host_test_webview_loaded(call->webview);
    g_atomic_int_set(&call->returned, 1);
    eventWake();
    return NULL;
}

static gpointer regionsOffMain(gpointer data) {
    offMainCall *call = data;
    uint64_t count = 0;
    call->message = sp_host_test_window_image_regions((uintptr_t)call->window, &count);
    return NULL;
}

static gpointer endOffMain(gpointer data) {
    offMainCall *call = data;
    call->message = sp_host_test_end();
    return NULL;
}

// Runs a function that must end the process in a child, which must end with SIGABRT and write name to the standard error.
static void checkAborts(void (*run)(void), const char *name, const char *label) {
    int output[2];
    if (pipe(output) != 0) { perror("pipe"); exit(2); }
    fflush(NULL);
    pid_t child = fork();
    if (child < 0) { perror("fork"); exit(2); }
    if (child == 0) {
        close(output[0]);
        if (dup2(output[1], STDERR_FILENO) < 0) _exit(2);
        close(output[1]);
        run();
        _exit(3);
    }
    close(output[1]);
    char text[1024];
    size_t length = 0;
    for (;;) {
        ssize_t count = read(output[0], text + length, sizeof(text) - 1 - length);
        if (count < 0) { perror("read"); exit(2); }
        length += (size_t)count;
        if (count == 0 || length == sizeof(text) - 1) break;
    }
    text[length] = '\0';
    close(output[0]);
    int status = 0;
    if (waitpid(child, &status, 0) != child) { perror("waitpid"); exit(2); }
    check(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT && strstr(text, name) != NULL, label, text);
}

static void callWithoutHandoff(void) { sp_host_test_call_without_handoff(NULL); }
static void enterWithoutHandoff(void) { sp_host_test_enter_without_handoff(NULL, NULL, 0, 0); }

static bool returned(void *data) { return g_atomic_int_get(&((offMainCall *)data)->returned); }

static bool laidOut(void *view) { return gtk_widget_get_allocated_width(view) > 1; }

static void runOffMain(GThreadFunc function, offMainCall *call) {
    g_thread_join(g_thread_new("host-test-call", function, call));
}

static gpointer captureOffMain(gpointer unused) {
    (void)unused;
    return GINT_TO_POINTER(sp_host_test_sampler_capture_main());
}

// The phases of the sampler check: the main thread runs and waits on its own stack and on a stack outside it, as Go code runs on
// a goroutine stack that the Go heap holds.
enum { RUNS_ON_ITS_STACK, RUNS_OUTSIDE, WAITS_ON_ITS_STACK, WAITS_OUTSIDE };
#define SAMPLED 200
#define FOREIGN_STACK_BYTES (256 * 1024)
#define WAIT_MS 300

static ucontext_t mainContext, foreignContext;
static int foreignInterruptions;

// Runs until the sampler took SAMPLED samples of phase or a read of the sampler failed.
__attribute__((noinline)) static void runSampled(int phase) {
    sp_host_test_sampler_set_phase(phase);
    while (sp_host_test_sampler_phase_samples(phase) < SAMPLED && sp_host_test_sampler_failure_count() == 0) {
    }
    sp_host_test_sampler_set_phase(-1);
}

// Waits in poll for WAIT_MS while phase is set, as the default main context waits, and returns the number of polls that a signal
// ended with EINTR, after which it polls again for the rest of the time. A signal that reaches the thread as it enters the poll
// ends the poll: the sampler read the thread while it ran.
__attribute__((noinline)) static int waitSampled(int phase) {
    sp_host_test_sampler_set_phase(phase);
    int interruptions = 0;
    gint64 end = g_get_monotonic_time() + WAIT_MS * 1000;
    for (gint64 now = g_get_monotonic_time(); now < end; now = g_get_monotonic_time()) {
        if (poll(NULL, 0, (int)((end - now + 999) / 1000)) < 0) {
            if (errno != EINTR) { perror("poll"); exit(2); }
            interruptions++;
        }
    }
    sp_host_test_sampler_set_phase(-1);
    return interruptions;
}

// The function of the foreign stack: each phase is set and cleared on that stack, so every sample of the phase lies outside the
// stack of the main thread.
static void runOutside(void) {
    runSampled(RUNS_OUTSIDE);
    foreignInterruptions = waitSampled(WAITS_OUTSIDE);
}

// The sampler finds the stack pointer of the main thread inside its stack while the thread runs and while it waits on that stack,
// and outside it while the thread runs and waits on a stack that the heap holds; a wait of the thread in the kernel is read without
// the sample signal, so a signal reaches the thread only at the edges of its wait and ends no poll in the wait. A sampler that sends
// the signal for every read would end a poll at each read.
static void checkSampler(void) {
    check(sp_host_test_sampler_start() == -1, "the sampler does not start before the main thread is captured", NULL);
    check(GPOINTER_TO_INT(g_thread_join(g_thread_new("host-test-capture", captureOffMain, NULL))) == 0,
        "a thread other than the main thread is not captured", NULL);
    check(sp_host_test_sampler_capture_main() == 1, "the main thread is captured", NULL);
    uintptr_t low = sp_host_test_sampler_stack_low(), high = sp_host_test_sampler_stack_high(), local = (uintptr_t)&low;
    check(low != 0 && low < local && local < high, "the stack bounds of the main thread hold a local variable of the main thread", NULL);
    check(sp_host_test_sampler_start() == 0, "the sampler thread starts", NULL);
    runSampled(RUNS_ON_ITS_STACK);
    int ownInterruptions = waitSampled(WAITS_ON_ITS_STACK);
    unsigned char *stack = malloc(FOREIGN_STACK_BYTES);
    if (stack == NULL || getcontext(&foreignContext) != 0) { perror("foreign stack"); exit(2); }
    foreignContext.uc_stack.ss_sp = stack;
    foreignContext.uc_stack.ss_size = FOREIGN_STACK_BYTES;
    foreignContext.uc_link = &mainContext;
    makecontext(&foreignContext, runOutside, 0);
    if (swapcontext(&mainContext, &foreignContext) != 0) { perror("swapcontext"); exit(2); }
    check(sp_host_test_sampler_stop() == 0, "the sampler thread joins", NULL);
    char detail[512];
    snprintf(detail, sizeof detail, "%d failures, the last %d", (int)sp_host_test_sampler_failure_count(), sp_host_test_sampler_failure_last());
    check(sp_host_test_sampler_failure_count() == 0 && sp_host_test_sampler_failure_last() == 0, "every read of the sampler succeeds", detail);
    uint64_t samples = sp_host_test_sampler_phase_samples(RUNS_ON_ITS_STACK), outside = sp_host_test_sampler_phase_outside(RUNS_ON_ITS_STACK);
    snprintf(detail, sizeof detail, "%llu of %llu outside", (unsigned long long)outside, (unsigned long long)samples);
    check(samples >= SAMPLED && outside == 0 && sp_host_test_sampler_phase_first_outside(RUNS_ON_ITS_STACK) == 0,
        "the samples of the main thread that runs on its stack lie inside it", detail);
    samples = sp_host_test_sampler_phase_samples(RUNS_OUTSIDE);
    outside = sp_host_test_sampler_phase_outside(RUNS_OUTSIDE);
    uintptr_t first = sp_host_test_sampler_phase_first_outside(RUNS_OUTSIDE);
    snprintf(detail, sizeof detail, "%llu of %llu outside, the first %#lx, the stack [%p, %p)", (unsigned long long)outside,
        (unsigned long long)samples, (unsigned long)first, (void *)stack, (void *)(stack + FOREIGN_STACK_BYTES));
    check(samples >= SAMPLED && outside == samples && first >= (uintptr_t)stack && first < (uintptr_t)stack + FOREIGN_STACK_BYTES,
        "every sample of the main thread that runs on a stack of the heap lies outside its stack, in that stack", detail);
    samples = sp_host_test_sampler_phase_samples(WAITS_ON_ITS_STACK);
    uint64_t waiting = sp_host_test_sampler_phase_waiting(WAITS_ON_ITS_STACK);
    outside = sp_host_test_sampler_phase_outside(WAITS_ON_ITS_STACK);
    snprintf(detail, sizeof detail, "%d polls ended by a signal, %llu of %llu outside, %llu read in the wait", ownInterruptions,
        (unsigned long long)outside, (unsigned long long)samples, (unsigned long long)waiting);
    check(waiting > 0 && (samples - waiting) * 10 < waiting && (uint64_t)ownInterruptions <= samples - waiting && outside == 0,
        "the main thread that waits on its stack is read in the wait without a signal, inside its stack", detail);
    samples = sp_host_test_sampler_phase_samples(WAITS_OUTSIDE);
    waiting = sp_host_test_sampler_phase_waiting(WAITS_OUTSIDE);
    outside = sp_host_test_sampler_phase_outside(WAITS_OUTSIDE);
    snprintf(detail, sizeof detail, "%d polls ended by a signal, %llu of %llu outside, %llu read in the wait", foreignInterruptions,
        (unsigned long long)outside, (unsigned long long)samples, (unsigned long long)waiting);
    check(waiting > 0 && (samples - waiting) * 10 < waiting && (uint64_t)foreignInterruptions <= samples - waiting && outside == samples,
        "the main thread that waits on a stack of the heap is read in the wait without a signal, outside its stack", detail);
    free(stack);
}

// Sets the fault injection of the stall watch once the context waits, so the watch wakes that wait and returns.
static gpointer sendIntoTheWait(gpointer unused) {
    (void)unused;
    uint64_t now = 0, answered = 0;
    do {
        g_usleep(1000);
        sp_stall_heartbeat(&now, &answered);
    } while (now != answered);
    sp_stall_set_send_in_next_wait_for_test(true);
    sp_stall_await_awake();
    return NULL;
}

static gboolean keepSource(gpointer unused) {
    (void)unused;
    return G_SOURCE_CONTINUE;
}

// The recorder keeps the waits and the wakes of the default main context that the stall watch observes, in their order, with the
// timeout of each wait and the counts of the watch: a wait under a timer of 5 s has a timer at most 5 s away, a wake that the
// fault injection of the watch causes counts one send into a wait more than the wait that it ends, the recorder keeps nothing after
// its stop and nothing of a run before its start, and it counts the activities beyond its capacity as dropped.
static void checkRecorder(void) {
    uint64_t now = 0, answered = 0;
    sp_stall_heartbeat(&now, &answered);
    // The first heartbeat installs the watch of the context and wakes it once, which this iteration takes.
    g_main_context_iteration(NULL, FALSE);
    sp_host_test_recorder_start();
    // The timer of 5 s does not end the waits of the check, which the wake of the check and the send of the watch end.
    guint timer = g_timeout_add(5000, keepSource, NULL);
    g_main_context_wakeup(NULL);
    g_main_context_iteration(NULL, TRUE);
    GThread *sender = g_thread_new("host-test-send", sendIntoTheWait, NULL);
    g_main_context_iteration(NULL, TRUE);
    g_thread_join(sender);
    g_source_remove(timer);
    uint64_t count = sp_host_test_recorder_stop();
    g_main_context_wakeup(NULL);
    g_main_context_iteration(NULL, TRUE);
    uint64_t at[4] = {0}, sentInWait[4] = {0}, answeredAt[4] = {0};
    int32_t activity[4] = {0}, defaultMode[4] = {0}, hasTimer[4] = {0};
    int64_t timerIn[4] = {0};
    bool complete = count == 4;
    for (uint64_t index = 0; complete && index < 4; index++) {
        complete = sp_host_test_recorder_entry_at(index, &at[index], &activity[index], &defaultMode[index], &hasTimer[index],
            &timerIn[index], &sentInWait[index], &answeredAt[index]) == 1;
    }
    char detail[256];
    snprintf(detail, sizeof detail, "%llu entries, activities %d %d %d %d, timers %d %lld, sends into a wait %llu %llu %llu %llu",
        (unsigned long long)count, activity[0], activity[1], activity[2], activity[3], hasTimer[0], (long long)timerIn[0],
        (unsigned long long)sentInWait[0], (unsigned long long)sentInWait[1], (unsigned long long)sentInWait[2],
        (unsigned long long)sentInWait[3]);
    check(complete && activity[0] == SP_HOST_TEST_RUN_LOOP_BEFORE_WAITING && activity[1] == SP_HOST_TEST_RUN_LOOP_AFTER_WAITING
            && activity[2] == SP_HOST_TEST_RUN_LOOP_BEFORE_WAITING && activity[3] == SP_HOST_TEST_RUN_LOOP_AFTER_WAITING
            && at[0] <= at[1] && at[1] <= at[2] && at[2] <= at[3] && defaultMode[0] && defaultMode[3],
        "the recorder keeps each wait and each wake of the main context in their order, after its start and up to its stop", detail);
    check(complete && hasTimer[0] && timerIn[0] > 0 && timerIn[0] <= 5000000000ll && hasTimer[2] && timerIn[2] <= timerIn[0] && !hasTimer[1],
        "a wait under a timer keeps the timeout of its poll as the time until its timer", detail);
    check(complete && sentInWait[1] == sentInWait[0] && sentInWait[3] == sentInWait[2] + 1 && answeredAt[3] > answeredAt[0],
        "the wake that a send of the watch into a wait causes counts one send into a wait more than the wait that it ends", detail);
    check(sp_host_test_recorder_entry_at(count, &at[0], &activity[0], &defaultMode[0], &hasTimer[0], &timerIn[0], &sentInWait[0],
              &answeredAt[0]) == 0 && sp_host_test_recorder_dropped() == 0,
        "the recorder keeps no entry past its count and drops nothing within its capacity", NULL);
    // Each iteration that finds the context woken waits with no timeout and wakes at once, two activities.
    sp_host_test_recorder_start();
    for (int turn = 0; turn < SP_HOST_TEST_RECORDER_CAPACITY / 2 + 1; turn++) {
        g_main_context_wakeup(NULL);
        g_main_context_iteration(NULL, TRUE);
    }
    count = sp_host_test_recorder_stop();
    snprintf(detail, sizeof detail, "%llu entries, %llu dropped", (unsigned long long)count,
        (unsigned long long)sp_host_test_recorder_dropped());
    check(count == SP_HOST_TEST_RECORDER_CAPACITY && sp_host_test_recorder_dropped() == 2,
        "the recorder keeps its capacity and counts the activities beyond it as dropped", detail);
}

int main(int argc, char **argv) {
    checkSampler();
    checkRecorder();
    mainWindowStart(&argc, &argv);

    checkAborts(callWithoutHandoff, "sp_host_test_call_without_handoff: the tests of the Go host install no handoff of purego",
                "the call function of the tests ends the process with its name");
    checkAborts(enterWithoutHandoff, "sp_host_test_enter_without_handoff: the tests of the Go host install no handoff of purego",
                "the enter function of the tests ends the process with its name");

    void *window = (void *)1;
    check(sp_host_test_window_create(0, 100, &window) != NULL && window == NULL, "a size that is not positive is refused", NULL);
    check(sp_host_test_window_create(NAN, 100, &window) != NULL && window == NULL, "a size that is not finite is refused", NULL);
    check(sp_host_test_window_create(100, 100, NULL) != NULL, "a missing result address is refused", NULL);
    offMainCall offMain = {.window = (void *)1};
    runOffMain(createOffMain, &offMain);
    check(offMain.message != NULL && offMain.window == NULL, "a creation off the main thread is refused", offMain.message);

    const char *message = sp_host_test_window_create(320, 200, &window);
    check(message == NULL && GTK_IS_WINDOW(window), "a window is created", message);
    GtkWidget *widget = window;
    check(gtk_widget_get_mapped(widget) && !gtk_window_get_decorated(window) && !sp_window_on_screen(window),
        "the window is borderless and shown where it is not on screen", NULL);
    GtkWidget *box = gtk_bin_get_child(GTK_BIN(window));
    check(GTK_IS_BOX(box) && gtk_widget_get_allocated_width(box) == 320 && gtk_widget_get_allocated_height(box) == 200,
        "the box of the window has the size of the window", NULL);

    void *titled = NULL;
    message = sp_host_test_window_create_titled(200, 100, &titled);
    check(message == NULL && GTK_IS_WINDOW(titled) && gtk_window_get_decorated(titled) && gtk_window_get_resizable(titled),
        "a titled window has the decorations of the window manager and a resizable frame", message);

    void *webview = (void *)1;
    check(sp_host_test_window_main_webview((uintptr_t)window, "../main-page.html", &webview) != NULL && webview == NULL,
        "a fixture name with a path is refused", NULL);
    check(sp_host_test_window_main_webview(0, "main-page.html", &webview) != NULL && webview == NULL, "a missing window is refused",
        NULL);
    message = sp_host_test_window_main_webview((uintptr_t)window, "main-page.html", &webview);
    check(message == NULL && WEBKIT_IS_WEB_VIEW(webview), "a main web view is created", message);
    check(sp_host_test_webview_loaded(webview) != NULL, "the wait for the load refuses the main thread", NULL);
    offMainCall load = {.webview = webview};
    GThread *waiter = g_thread_new("host-test-load", loadedOffMain, &load);
    eventWait("the wait for the main page returns", returned, &load);
    g_thread_join(waiter);
    check(load.message == NULL, "the main page loads", load.message);
    // GTK lays the new web view out in the next frame of the window.
    eventWait("the main web view is laid out", laidOut, webview);
    check(gtk_widget_get_parent(webview) == box && gtk_widget_get_allocated_width(webview) == 320
        && gtk_widget_get_allocated_height(webview) == 200, "the main web view fills the box of the window", NULL);
    const char *uri = webkit_web_view_get_uri(webview);
    check(uri && g_str_has_suffix(uri, "/tests/platform/linux/fixtures/main-page.html"), "the main page is the page of the fixture folder",
        uri);

    uint64_t count = 1;
    message = sp_host_test_window_image_regions((uintptr_t)window, &count);
    check(message == NULL && count == 0, "a window without a surface holds no image region", message);
    offMainCall regions = {.window = window};
    runOffMain(regionsOffMain, &regions);
    check(regions.message != NULL, "a read off the main thread is refused", NULL);
    bool waiting = true, decision = true, modal = true;
    message = sp_host_test_window_keys_wait((uintptr_t)window, &waiting, &decision, &modal);
    check(message == NULL && !waiting && !decision && !modal, "the keys of a new window do not wait", message);
    check(sp_host_test_window_keys_wait(0, &waiting, &decision, &modal) != NULL, "a read of a missing window is refused", NULL);
    check(sp_host_test_region_present_lease(window, 1, 2, 3) != NULL, "a present into a widget that is no region is refused", NULL);
    char refusal[64];
    check(sp_host_test_document_store_close("/", refusal, sizeof refusal) != NULL, "the end of a data store refuses the main thread",
        NULL);
    check(!sp_host_test_document_store_is_open("/"), "the query of a data store on the main thread reports false", NULL);

    check(sp_host_test_end() != NULL, "the end refuses a window that is not closed", NULL);
    check(sp_host_test_window_close(titled) == NULL, "the titled window closes", NULL);
    check(sp_host_test_window_close(window) == NULL, "the window closes", NULL);
    check(sp_host_test_window_close(NULL) != NULL, "a close of a missing window is refused", NULL);
    offMainCall end = {0};
    runOffMain(endOffMain, &end);
    check(end.message != NULL, "the end refuses a thread that is not the main thread", NULL);
    // The end releases the web context of the main web views and waits until the web and network processes of WebKit exited; the
    // test runner fails the test for each process that remains after its exit.
    message = sp_host_test_end();
    check(message == NULL, "the end of the interface ends the processes of the test", message);
    mainWindowEnd();
    return failures ? 1 : 0;
}
