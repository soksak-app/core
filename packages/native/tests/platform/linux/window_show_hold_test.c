// The recording of a new window from its first still on Linux (sp_capture_hold_new_window): the hold of the next show of a window
// that is not mapped, the preparation of its recording while it is off the screen, the start that puts it on screen and takes still
// 0 at the size of the window, and each end of the hold, after which the window goes on screen. A show without a hold is unchanged.
// The host API answers through capture_answered. Xvfb runs no window manager, so a window that the library maps is viewable once
// the X server processed the map.
#define _GNU_SOURCE
#include "capture.h"
#include "host_api_capture.h"
#include "host_callbacks.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "ui_queue.h"
#include "window_reveal.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <glib/gstdio.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// A toplevel window of 200 x 150 at (60, 60) with a visible child, not shown, as a framework creates a window before the host shows
// it.
static GtkWindow *makeWindow(void) {
    GtkWindow *window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_move(window, 60, 60);
    gtk_window_set_default_size(window, 200, 150);
    GtkWidget *area = gtk_drawing_area_new();
    gtk_container_add(GTK_CONTAINER(window), area);
    gtk_widget_show(area);
    return window;
}

static long numberOf(GtkWindow *window) {
    GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
    return native != NULL ? (long)GDK_WINDOW_XID(native) : 0;
}

// Whether the X server shows the window, after it processed every request of GDK.
static bool viewable(GtkWindow *window) {
    long number = numberOf(window);
    if (number == 0) return false;
    Display *display = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    XSync(display, False);
    XWindowAttributes attributes;
    return XGetWindowAttributes(display, (Window)number, &attributes) && attributes.map_state == IsViewable;
}

// The capture calls run off the main thread, as a host runs them, while the main thread runs the default main context. The end of
// a call is marked by a step of the UI queue, so the steps that the call queued before it returned run before the wait ends.
typedef enum { CALL_WAIT, CALL_OPEN, CALL_START, CALL_STOP, CALL_HOLD } callKind;
typedef struct {
    callKind kind;
    uint64_t token;
    long number;
    const char *directory;
    long result;
    char *error;
    bool done;
} captureCall;

static void markDone(uintptr_t data) { ((captureCall *)data)->done = true; }
static gpointer runCall(gpointer data) {
    captureCall *call = data;
    if (call->kind == CALL_WAIT) {
        call->result = sp_capture_wait_new_window(call->token);
        if (call->result < 0) call->error = strdup(sp_capture_error());
    }
    if (call->kind == CALL_OPEN) call->result = sp_capture_open(call->number, false, &call->error);
    if (call->kind == CALL_START) call->result = sp_capture_start(call->directory, 20, 0, 3, call->token, &call->error);
    if (call->kind == CALL_STOP) call->result = sp_capture_stop(0, call->token);
    if (call->kind == CALL_HOLD) call->result = sp_capture_hold_new_window(&call->error);
    sp_ui_enqueue(markDone, (uintptr_t)call);
    return NULL;
}
static bool callDone(void *data) { return ((captureCall *)data)->done; }
static captureCall offMain(captureCall call, const char *what) {
    GThread *thread = g_thread_new("capture call", runCall, &call);
    eventWait(what, callDone, &call);
    g_thread_join(thread);
    return call;
}

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED)

// The answers of the host API (capture_answered), recorded on the worker, which runs the task on the calling thread.
static struct {
    uintptr_t context;
    long result;
    char *failure;
    bool answered;
} answer;
static void hostAnswered(uintptr_t context, long result, char *failure) {
    answer.context = context;
    answer.result = result;
    answer.failure = failure != NULL ? strdup(failure) : NULL;
    answer.answered = true;
    eventWake();
}
static bool answered(void *unused) {
    (void)unused;
    return answer.answered;
}

// The width and height of a recorded frame, from the uint32 values at the start of its file.
static bool frameSize(const char *path, uint32_t size[2]) {
    char *bytes = NULL;
    gsize length = 0;
    bool read = g_file_get_contents(path, &bytes, &length, NULL) && length >= 2 * sizeof(uint32_t);
    if (read) memcpy(size, bytes, 2 * sizeof(uint32_t));
    g_free(bytes);
    return read;
}

// A map-event handler that stops the emission, so a handler connected later, such as the one of the start, never sees the map.
static gboolean hideMap(GtkWidget *window, GdkEvent *event, gpointer unused) {
    (void)window, (void)event, (void)unused;
    return TRUE;
}

static void removeFolder(const char *folder) {
    GDir *dir = g_dir_open(folder, 0, NULL);
    if (dir == NULL) return;
    for (const char *name = g_dir_read_name(dir); name != NULL; name = g_dir_read_name(dir)) {
        char *path = g_build_filename(folder, name, NULL);
        g_unlink(path);
        g_free(path);
    }
    g_dir_close(dir);
    g_rmdir(folder);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    sp_host_diagnostic_callbacks diagnostics = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED_ENTRY)
    };
    diagnostics.capture_answered = hostAnswered;
    check(sp_host_diagnostic_callbacks_install(&diagnostics) == NULL, "the diagnostic callback table installs", NULL);
    uint64_t token = 1;
    char *error = NULL;

    // A show without a hold puts the window on screen, as before the hold existed.
    GtkWindow *plain = makeWindow();
    sp_window_show(plain);
    check(viewable(plain), "a window shown without a hold is on screen when the show returns", NULL);
    gtk_widget_destroy(GTK_WIDGET(plain));

    captureCall offThread = offMain((captureCall){ .kind = CALL_HOLD }, "the hold off the main thread");
    check(!offThread.result && offThread.error != NULL &&
            strcmp(offThread.error, "the hold of a new window is set on the main thread") == 0,
        "a hold off the main thread is refused", offThread.error);
    free(offThread.error);

    // A held show leaves the window off the screen; the recording opens on it there, and its start puts it on screen and takes
    // still 0 once the X server mapped it.
    check(sp_capture_hold_new_window(&error), "the hold of a new window is set", error);
    free(error);
    error = NULL;
    check(!sp_capture_hold_new_window(&error) && error != NULL &&
            strcmp(error, "a new window is already held for a recording") == 0,
        "a second hold is refused while one is set", error);
    free(error);
    error = NULL;
    GtkWindow *held = makeWindow();
    sp_window_show(held);
    check(!gtk_widget_get_mapped(GTK_WIDGET(held)) && !viewable(held), "the held show leaves the window off the screen", NULL);
    GtkWindow *other = makeWindow();
    sp_window_show(other);
    check(viewable(other), "a show after the held one is not held", NULL);
    gtk_widget_destroy(GTK_WIDGET(other));
    captureCall waited = offMain((captureCall){ .kind = CALL_WAIT, .token = token++ }, "the report of the held window");
    char *detail = g_strdup_printf("%ld, window %ld, %s", waited.result, numberOf(held), waited.error ? waited.error : "");
    check(waited.result > 0 && waited.result == numberOf(held), "the wait reports the X window of the held window", detail);
    g_free(detail);
    free(waited.error);
    captureCall opened = offMain((captureCall){ .kind = CALL_OPEN, .number = waited.result }, "the open of the held window");
    check(opened.result && opened.error == NULL, "the window off the screen is prepared for recording", opened.error);
    free(opened.error);
    check(!viewable(held), "the preparation leaves the held window off the screen", NULL);

    char *folder = g_dir_make_tmp("window-show-hold-test-XXXXXX", NULL);
    captureCall started =
        offMain((captureCall){ .kind = CALL_START, .directory = folder, .token = token++ }, "the start of the recording");
    check(started.result && started.error == NULL, "the recording of the held window starts with its first still", started.error);
    free(started.error);
    check(viewable(held), "the start put the held window on screen", NULL);
    uint32_t size[2] = { 0, 0 };
    char *first = g_build_filename(folder, "frame-0000.bgra", NULL);
    bool sized = frameSize(first, size);
    detail = g_strdup_printf("%ux%u", size[0], size[1]);
    check(sized && size[0] == 200 && size[1] == 150, "still 0 of the held window has the size of the window", detail);
    g_free(detail);
    g_free(first);
    captureCall stopped = offMain((captureCall){ .kind = CALL_STOP, .token = token++ }, "the stop of the recording");
    detail = g_strdup_printf("%ld frames, %s", stopped.result, sp_capture_error());
    check(stopped.result > 0, "the recording of the held window has frames", detail);
    g_free(detail);
    removeFolder(folder);
    g_free(folder);
    gtk_widget_destroy(GTK_WIDGET(held));

    // The end of the wait for a held window ends the hold: the wait fails with that end, and the next show is not held.
    check(sp_capture_hold_new_window(&error), "a new hold is set after the recording", error);
    free(error);
    error = NULL;
    uint64_t endedToken = token++;
    sp_capture_begin_wait(endedToken);
    sp_capture_end_wait(endedToken, "the end of the test request");
    captureCall ended = offMain((captureCall){ .kind = CALL_WAIT, .token = endedToken }, "the ended wait for a held window");
    check(ended.result < 0 && ended.error != NULL &&
            strcmp(ended.error, "no new window was shown before the end of the test request") == 0,
        "the ended wait fails with its end", ended.error);
    free(ended.error);
    GtkWindow *afterEnd = makeWindow();
    sp_window_show(afterEnd);
    check(viewable(afterEnd), "the show after an ended hold is not held", NULL);
    gtk_widget_destroy(GTK_WIDGET(afterEnd));
    // The error of the recordings keeps the failures of the waits until the next hold or start clears it.
    captureCall unheld = offMain((captureCall){ .kind = CALL_WAIT, .token = token++ }, "a wait without a hold");
    check(unheld.result < 0 && unheld.error != NULL &&
            strcmp(unheld.error,
                "no new window was shown before the end of the test request; no new window is held for a recording") == 0,
        "a wait without a hold fails, after the failure of the ended wait", unheld.error);
    free(unheld.error);

    // The release of a hold puts a held window on screen, as the host releases it when the recording fails before its start, and
    // releases a hold that no show took.
    check(sp_capture_hold_new_window(&error), "a hold is set for its release", error);
    free(error);
    error = NULL;
    GtkWindow *released = makeWindow();
    sp_window_show(released);
    check(!viewable(released), "the window of the released hold is held first", NULL);
    sp_capture_release_new_window();
    check(viewable(released), "the release puts the held window on screen", NULL);
    gtk_widget_destroy(GTK_WIDGET(released));
    check(sp_capture_hold_new_window(&error), "a hold is set that no show takes", error);
    free(error);
    error = NULL;
    sp_capture_release_new_window();
    GtkWindow *untaken = makeWindow();
    sp_window_show(untaken);
    check(viewable(untaken), "the show after the release of an untaken hold is not held", NULL);
    gtk_widget_destroy(GTK_WIDGET(untaken));

    // A held window that is destroyed before its start leaves nothing to put on screen: the start fails and the hold ends.
    check(sp_capture_hold_new_window(&error), "a hold is set for a destroyed window", error);
    free(error);
    error = NULL;
    GtkWindow *destroyed = makeWindow();
    sp_window_show(destroyed);
    captureCall destroyedWait = offMain((captureCall){ .kind = CALL_WAIT, .token = token++ }, "the report of the window");
    captureCall destroyedOpen =
        offMain((captureCall){ .kind = CALL_OPEN, .number = destroyedWait.result }, "the open of the window");
    free(destroyedOpen.error);
    gtk_widget_destroy(GTK_WIDGET(destroyed));
    folder = g_dir_make_tmp("window-show-hold-test-XXXXXX", NULL);
    captureCall destroyedStart =
        offMain((captureCall){ .kind = CALL_START, .directory = folder, .token = token++ }, "the start for a destroyed window");
    char *want = g_strdup_printf("the held window %ld was destroyed before its recording", destroyedWait.result);
    check(destroyedOpen.result && !destroyedStart.result && destroyedStart.error != NULL && strcmp(destroyedStart.error, want) == 0,
        "the start for a destroyed held window fails", destroyedStart.error);
    g_free(want);
    free(destroyedStart.error);
    removeFolder(folder);
    g_free(folder);
    check(sp_capture_hold_new_window(&error), "a hold is set after the failed start", error);
    free(error);
    error = NULL;
    sp_capture_release_new_window();

    // The end of the token of the start ends its wait for the map of the held window, also an end that came before the start
    // waited: the start fails with that end and leaves the window on screen.
    check(sp_capture_hold_new_window(&error), "a hold is set for a window whose map the start does not see", error);
    free(error);
    error = NULL;
    GtkWindow *unseen = makeWindow();
    sp_window_show(unseen);
    captureCall unseenWait = offMain((captureCall){ .kind = CALL_WAIT, .token = token++ }, "the report of the unseen window");
    captureCall unseenOpen = offMain((captureCall){ .kind = CALL_OPEN, .number = unseenWait.result }, "the open of the unseen window");
    free(unseenOpen.error);
    gulong hidden = g_signal_connect(unseen, "map-event", G_CALLBACK(hideMap), NULL);
    uint64_t unseenToken = token++;
    sp_capture_begin_wait(unseenToken);
    sp_capture_end_wait(unseenToken, "the end of the test request");
    folder = g_dir_make_tmp("window-show-hold-test-XXXXXX", NULL);
    captureCall unseenStart = offMain((captureCall){ .kind = CALL_START, .directory = folder, .token = unseenToken },
        "the start whose wait for the map ended");
    check(unseenOpen.result && !unseenStart.result && unseenStart.error != NULL &&
            strcmp(unseenStart.error, "the first still was not written before the end of the test request") == 0,
        "the end of its token ends the wait of a start for the map of the held window", unseenStart.error);
    free(unseenStart.error);
    check(viewable(unseen), "the ended start leaves the held window on screen", NULL);
    g_signal_handler_disconnect(unseen, hidden);
    gtk_widget_destroy(GTK_WIDGET(unseen));
    removeFolder(folder);
    g_free(folder);

    // The host API: the hold on the main thread, the wait that answers capture_answered with the number of the held window, and
    // the release.
    check(main_sp_capture_hold_new_window(&error), "main_sp_capture_hold_new_window sets the hold", error);
    free(error);
    error = NULL;
    GtkWindow *hosted = makeWindow();
    sp_window_show(hosted);
    scheduleCaptureWaitNewWindow(token++, 7);
    eventWait("the answer of scheduleCaptureWaitNewWindow", answered, NULL);
    check(answer.context == 7 && answer.result == numberOf(hosted) && answer.failure == NULL,
        "scheduleCaptureWaitNewWindow answers the held window", answer.failure);
    free(answer.failure);
    answer.answered = false;
    releaseCaptureNewWindow();
    check(viewable(hosted), "releaseCaptureNewWindow puts the held window on screen", NULL);
    gtk_widget_destroy(GTK_WIDGET(hosted));
    scheduleCaptureWaitNewWindow(token++, 8);
    eventWait("the answer of a wait without a hold", answered, NULL);
    check(answer.context == 8 && answer.result == -1 && answer.failure != NULL &&
            strcmp(answer.failure, "no new window is held for a recording") == 0,
        "scheduleCaptureWaitNewWindow answers a wait without a hold with its error", answer.failure);
    free(answer.failure);

    mainWindowEnd();
    return failures ? 1 : 0;
}
