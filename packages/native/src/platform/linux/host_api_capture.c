#include "host_api_capture.h"

#include <gdk/gdkx.h>
#include <glib.h>
#include <gtk/gtk.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "application_log.h"
#include "capture.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "notifications.h"
#include "surface_layout.h"
#include "window_facts_linux.h"

// The callbacks run their Go functions on the worker, and the native calls of this file that use GTK run on the main thread
// (main_thread_linux.h). A still, and the open, the start and the stop of a recording, wait for steps on the main thread or for
// the stills of the recording, so each runs on a thread of its own and answers its context with one capture_answered callback on
// the worker, which a task of the main thread hands to it: the window close and the page end that end their waits
// (endCaptureWait) reach the main thread while they wait.

typedef struct {
    void *context;
    const char *json;
} deliveredList;

static void deliveredOnWorker(void *context) {
    deliveredList *list = context;
    sp_host_diagnostic_callback_delivered_notifications((uintptr_t)list->context, (char *)list->json);
}

static void deliveredNotificationsBridge(void *context, const char *json) {
    deliveredList list = { context, json };
    hostRunOnWorker(deliveredOnWorker, &list);
}

static void listDelivered(void *unused) {
    (void)unused;
    sp_notifications_delivered(deliveredNotificationsBridge, NULL);
}

// Answers each call with one delivered_notifications callback without a context, in the order of the calls.
void listDeliveredNotifications(void) { hostRunOnMain(listDelivered, NULL); }

typedef struct {
    uintptr_t window;
    long *out;
    int max;
    int count;
} windowNumbersCall;

// The window number of window (sp_window_number), 0 for a window that is not realized. A read of the window tree that the X server
// answers with an error gives 0, and the application log records it.
static long windowNumberOf(GtkWidget *window) {
    uint32_t number = 0;
    char *failure = NULL;
    if (!sp_window_number(GTK_WINDOW(window), &number, &failure)) sp_log_error("window numbers", failure);
    free(failure);
    return number;
}

// Records at most max window numbers (sp_window_number) of this window and the windows that are transient for it, and returns the
// number recorded. The capture tool names a window by this number, so it reads the page, surfaces and dialogs that the X server
// holds without moving the window to the front. The window number of the window comes first; a window that GTK has not realized
// has no number.
static void windowNumbersOnMain(void *context) {
    windowNumbersCall *call = context;
    GtkWidget *window = (GtkWidget *)call->window;
    if (window == NULL || !GTK_IS_WINDOW(window) || call->max <= 0 || windowNumberOf(window) == 0) return;
    call->out[call->count++] = windowNumberOf(window);
    GList *toplevels = gtk_window_list_toplevels();
    for (GList *item = toplevels; item != NULL && call->count < call->max; item = item->next) {
        if (gtk_window_get_transient_for(item->data) != GTK_WINDOW(window)) continue;
        long number = windowNumberOf(item->data);
        if (number != 0) call->out[call->count++] = number;
    }
    g_list_free(toplevels);
}
int windowNumbers(uintptr_t window, long *out, int max) {
    windowNumbersCall call = { window, out, max, 0 };
    hostRunOnMain(windowNumbersOnMain, &call);
    return call.count;
}

typedef struct {
    uintptr_t context;
    long result;
    char *failure;
} captureAnswer;

static void answerOnWorker(void *context) {
    captureAnswer *answer = context;
    sp_host_diagnostic_callback_capture_answered(answer->context, answer->result, answer->failure);
}

// A capture thread answers through a task of the main thread, which hands the answer to the worker: only the main thread and the
// worker hand a task to the worker (main_thread_linux.h).
static void answerOnMain(void *context) { hostRunOnWorker(answerOnWorker, context); }
static void answerCapture(captureAnswer *answer) { hostRunOnMain(answerOnMain, answer); }

typedef struct {
    long windowNumber;
    char *path;
    uint64_t token;
    uintptr_t context;
} stillCall;

// The still answers its context with one capture_answered callback on the worker: 1 or 0 with the error of the still.
static gpointer takeStill(gpointer data) {
    stillCall *call = data;
    char *error = NULL;
    bool written = sp_capture_still(call->windowNumber, call->path, call->token, &error);
    captureAnswer answer = { call->context, written, error };
    answerCapture(&answer);
    free(error);
    free(call->path);
    free(call);
    return NULL;
}
void scheduleCaptureStill(long windowNumber, const char *path, uint64_t token, uintptr_t context) {
    stillCall *call = malloc(sizeof *call);
    char *target = path != NULL ? strdup(path) : NULL;
    if (call == NULL || (path != NULL && target == NULL)) {
        fprintf(stderr, "error: still capture: no memory for a still request\n");
        abort();
    }
    *call = (stillCall){ windowNumber, target, token, context };
    g_thread_unref(g_thread_new("soksak.capture.still", takeStill, call));
}

// The open, the start and the stop of a recording: the call and its arguments.
typedef enum { RECORDING_OPEN, RECORDING_START, RECORDING_STOP } recordingCallKind;
typedef struct {
    recordingCallKind kind;
    long windowNumber;
    bool display;
    char *directory;
    double gap;
    double seconds;
    int frames;
    double after;
    uint64_t token;
    uintptr_t context;
} recordingCall;

// Answers the context of the call: the open answers 1 or 0 with its error, the start 1 once still 0 is written or 0 with its
// error, and the stop the number of written frames with the error of the recording.
static gpointer runRecordingCall(gpointer data) {
    recordingCall *call = data;
    char *error = NULL;
    long result = 0;
    if (call->kind == RECORDING_OPEN) result = sp_capture_open(call->windowNumber, call->display, &error);
    if (call->kind == RECORDING_START)
        result = sp_capture_start(call->directory, call->gap, call->seconds, call->frames, call->token, &error);
    if (call->kind == RECORDING_STOP) {
        result = sp_capture_stop(call->after, call->token);
        const char *recording = sp_capture_error();
        error = recording[0] != 0 ? strdup(recording) : NULL;
    }
    captureAnswer answer = { call->context, result, error };
    answerCapture(&answer);
    free(error);
    free(call->directory);
    free(call);
    return NULL;
}
static void scheduleRecordingCall(recordingCall call) {
    recordingCall *queued = malloc(sizeof *queued);
    if (queued == NULL) {
        fprintf(stderr, "error: capture: no memory for a recording call\n");
        abort();
    }
    *queued = call;
    g_thread_unref(g_thread_new("soksak.capture.recording", runRecordingCall, queued));
}
void scheduleCaptureOpen(long windowNumber, bool display, uintptr_t context) {
    scheduleRecordingCall((recordingCall){ .kind = RECORDING_OPEN, .windowNumber = windowNumber, .display = display,
        .context = context });
}
void scheduleCaptureStart(const char *directory, double gap, double seconds, int frames, uint64_t token, uintptr_t context) {
    char *folder = directory != NULL ? strdup(directory) : NULL;
    if (directory != NULL && folder == NULL) {
        fprintf(stderr, "error: capture: no memory for a recording folder\n");
        abort();
    }
    scheduleRecordingCall((recordingCall){ .kind = RECORDING_START, .directory = folder, .gap = gap, .seconds = seconds,
        .frames = frames, .token = token, .context = context });
}
void scheduleCaptureStop(double after, uint64_t token, uintptr_t context) {
    scheduleRecordingCall((recordingCall){ .kind = RECORDING_STOP, .after = after, .token = token, .context = context });
}
void endCaptureWait(uint64_t token, const char *reason) { sp_capture_end_wait(token, reason); }
void beginCaptureWait(uint64_t token) { sp_capture_begin_wait(token); }
void finishCaptureWait(uint64_t token) { sp_capture_finish_wait(token); }

// The layout trace and the settle state of the layout transactions (surface_layout.h), which belong to the main thread.
static void traceStartOnMain(void *context) {
    (void)context;
    surfaceLayoutTraceStart();
}
void main_surfaceLayoutTraceStart(void) { hostRunOnMain(traceStartOnMain, NULL); }

typedef struct {
    double *out;
    size_t capacity;
    size_t total;
} traceStopCall;

static void traceStopOnMain(void *context) {
    traceStopCall *call = context;
    call->total = surfaceLayoutTraceStop(call->out, call->capacity);
}
size_t main_surfaceLayoutTraceStop(double *out, size_t capacity) {
    traceStopCall call = { out, capacity, 0 };
    hostRunOnMain(traceStopOnMain, &call);
    return call.total;
}

static void traceRequestedOnMain(void *context) { *(uint64_t *)context = surfaceLayoutTraceRequested(); }
uint64_t main_surfaceLayoutTraceRequested(void) {
    uint64_t ticket = 0;
    hostRunOnMain(traceRequestedOnMain, &ticket);
    return ticket;
}

static void tracePresentedOnMain(void *context) { surfaceLayoutTracePresented(*(uint64_t *)context); }
void main_surfaceLayoutTracePresented(uint64_t ticket) { hostRunOnMain(tracePresentedOnMain, &ticket); }

static void settleStateOnMain(void *context) { *(char **)context = surfaceLayoutSettleState(); }
char *main_surfaceLayoutSettleState(void) {
    char *state = NULL;
    hostRunOnMain(settleStateOnMain, &state);
    return state;
}

// The recording of a new window from its first still: the hold is set on the main thread, the wait for the held show runs on a
// thread of its own and answers its context with the number of the held window, or -1 with the error of the wait, and the release
// ends the hold from any thread.
typedef struct {
    char **error;
    bool held;
} holdCall;

static void holdOnMain(void *context) {
    holdCall *call = context;
    call->held = sp_capture_hold_new_window(call->error);
}
bool main_sp_capture_hold_new_window(char **error) {
    holdCall call = { error, false };
    hostRunOnMain(holdOnMain, &call);
    return call.held;
}

typedef struct {
    uint64_t token;
    uintptr_t context;
} waitCall;

static gpointer waitNewWindow(gpointer data) {
    waitCall *call = data;
    long number = sp_capture_wait_new_window(call->token);
    char *error = number < 0 ? strdup(sp_capture_error()) : NULL;
    if (number < 0 && error == NULL) {
        fprintf(stderr, "error: capture: no memory for the error of a wait\n");
        abort();
    }
    captureAnswer answer = { call->context, number, error };
    answerCapture(&answer);
    free(error);
    free(call);
    return NULL;
}
void scheduleCaptureWaitNewWindow(uint64_t token, uintptr_t context) {
    waitCall *call = malloc(sizeof *call);
    if (call == NULL) {
        fprintf(stderr, "error: capture: no memory for the wait for a new window\n");
        abort();
    }
    *call = (waitCall){ token, context };
    g_thread_unref(g_thread_new("soksak.capture.wait", waitNewWindow, call));
}
void releaseCaptureNewWindow(void) { sp_capture_release_new_window(); }
