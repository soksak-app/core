// The observation of the end of the web process of a web view on Linux (webview_process_end.h): the end of the process calls the
// function of the observation once with its reason, the observation ends with the web view and then releases its context once, and
// a view that is no web view is refused.
#include <stdio.h>
#include <string.h>
#include "support/event_wait.h"
#include "support/main_window.h"
#include "webview_process_end.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

typedef struct {
    int ended;
    char *reason;
    int released;
} observed;

static void ended(void *context, const char *reason) {
    observed *state = context;
    state->ended++;
    g_free(state->reason);
    state->reason = g_strdup(reason);
}

static void released(void *context) { ((observed *)context)->released++; }

static bool processEnded(void *context) { return ((observed *)context)->ended > 0; }

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body>page</body></html>");
    mainWindowWaitLoaded(window);

    observed state = {0};
    check(main_sp_webview_observe_process_end((uintptr_t)window.webview, ended, released, &state),
        "the end of the web process of a web view is observed");
    webkit_web_view_terminate_web_process(window.webview);
    eventWait("the observation reports the end of the web process", processEnded, &state);
    printf("ended %d time(s), reason %s\n", state.ended, state.reason ? state.reason : "none");
    check(state.ended == 1 && state.reason && strcmp(state.reason, "terminated by the API") == 0,
        "the end of the web process calls the function once with the reason");
    check(state.released == 0, "the observation keeps its context while the web view lives");

    observed refused = {0};
    check(!main_sp_webview_observe_process_end((uintptr_t)window.window, ended, released, &refused) && refused.released == 0,
        "a view that is no web view is refused and its context is not released");

    gtk_widget_destroy(GTK_WIDGET(window.window));
    mainWindowEnd();
    check(state.released == 1, "the end of the web view releases the context of the observation once");
    g_free(state.reason);
    return failures ? 1 : 0;
}
