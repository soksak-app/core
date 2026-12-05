// The start of a page of a window answers the host on the worker: ready without a failure for a window with a registered main
// web view and a valid title bar height, and the failure otherwise, and it begins no layout transaction, because no title bar
// lies in the page of a Linux window (packages/native/src/platform/linux/webview.c).
#include "host_api_layout.h"
#include "host_api_webview.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "support/main_window.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static bool onWorker;
static void worker(sp_main_thread_task task, void *context) {
    onWorker = true;
    task(context);
    onWorker = false;
}
static void mainThread(sp_main_thread_task task, void *context) { task(context); }

// The answers of the start, by the context that the host gave.
typedef struct {
    int count;
    bool onWorker;
    char *failure;
} startAnswer;

static void ready(uintptr_t context, char *failure) {
    startAnswer *answer = (startAnswer *)context;
    answer->count++;
    answer->onWorker = onWorker;
    answer->failure = failure ? strdup(failure) : NULL;
}

static int layoutStarts;
static void layoutStarted(uintptr_t window) {
    (void)window;
    layoutStarts++;
}

static startAnswer start(GtkWindow *window, uint64_t ticket, double height) {
    startAnswer answer = {0};
    nativeWindowStartPage((uintptr_t)window, ticket, height, (uintptr_t)&answer);
    return answer;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    hostInstallMainThread(worker, mainThread);
    sp_host_callbacks callbacks = {0};
#define INITIALIZE(mode, result, name, parameters, arguments) callbacks.name = unused_##name;
    SP_HOST_CALLBACKS(INITIALIZE)
    callbacks.native_start_page_ready = ready;
    callbacks.native_layout_started = layoutStarted;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callback table is not installed: %s\n", installed);
        return 1;
    }
    nativeLayoutObserve();

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    startAnswer answer = start(window.window, 1, 38);
    check(answer.count == 1 && answer.onWorker && answer.failure
              && strcmp(answer.failure, "the start title bar needs a registered main webview") == 0,
          "the start of a window without a main web view fails on the worker and names the cause");
    free(answer.failure);

    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    if (failure) {
        fprintf(stderr, "FAIL: the main web view is not registered: %s\n", failure);
        return 1;
    }
    answer = start(window.window, 2, 38);
    check(answer.count == 1 && answer.onWorker && answer.failure == NULL,
          "the start of a hidden window with a main web view is ready on the worker");

    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    answer = start(window.window, 3, 52);
    check(answer.count == 1 && answer.onWorker && answer.failure == NULL,
          "the start of a visible window with a main web view is ready on the worker");
    check(layoutStarts == 0, "the start of a page begins no layout transaction");

    answer = start(window.window, 4, -1);
    check(answer.count == 1 && answer.onWorker && answer.failure
              && strcmp(answer.failure, "title bar height must be a positive finite number") == 0,
          "the start with an invalid title bar height fails on the worker and names the cause");
    free(answer.failure);

    mainWindowEnd();
    return failures ? 1 : 0;
}
