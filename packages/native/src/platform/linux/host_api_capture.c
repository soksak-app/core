#include "host_api_capture.h"

#include <gdk/gdkx.h>
#include <glib.h>
#include <gtk/gtk.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "capture.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"

// The callbacks run their Go functions on the worker, and the native calls of this file that use GTK run on the main thread
// (main_thread_linux.h). A still waits for steps on the main thread, so it runs on a thread of its own.

typedef struct {
    uintptr_t window;
    long *out;
    int max;
    int count;
} windowNumbersCall;

static long windowNumberOf(GtkWidget *window) {
    GdkWindow *native = gtk_widget_get_window(window);
    return native != NULL && GDK_IS_X11_WINDOW(native) ? (long)gdk_x11_window_get_xid(native) : 0;
}

// Records at most max X window numbers of this window and the windows that are transient for it, and returns the number recorded.
// The capture tool names a window by this number, so it reads the page, surfaces and dialogs that the X server holds without
// moving the window to the front. The window number of the window comes first; a window that GTK has not realized has no number.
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

typedef struct {
    long windowNumber;
    char *path;
    uintptr_t context;
} stillCall;

// The still answers its context with one capture_answered callback on the worker: 1 or 0 with the error of the still.
static gpointer takeStill(gpointer data) {
    stillCall *call = data;
    char *error = NULL;
    bool written = sp_capture_still(call->windowNumber, call->path, &error);
    captureAnswer answer = { call->context, written, error };
    hostRunOnWorker(answerOnWorker, &answer);
    free(error);
    free(call->path);
    free(call);
    return NULL;
}
void scheduleCaptureStill(long windowNumber, const char *path, uintptr_t context) {
    stillCall *call = malloc(sizeof *call);
    char *target = path != NULL ? strdup(path) : NULL;
    if (call == NULL || (path != NULL && target == NULL)) {
        fprintf(stderr, "error: still capture: no memory for a still request\n");
        abort();
    }
    *call = (stillCall){ windowNumber, target, context };
    g_thread_unref(g_thread_new("soksak.capture.still", takeStill, call));
}
