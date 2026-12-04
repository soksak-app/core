// The JavaScript garbage collection of a web view on Linux (main_sp_webview_collect_garbage of host_api_webview.h,
// web_process_extension.h): the request makes the web process of the web view run a full collection, so an object that only a
// WeakRef of the page holds is gone at the next script of the page. The request message precedes the script on the connection
// of the web process, which handles both in order. A view that is no web view is refused.
#include <stdio.h>
#include <string.h>
#include "host_api_webview.h"
#include "support/event_wait.h"
#include "support/main_window.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The page creates the object in a function that has returned, so no local of a running script holds it.
static const char page[] = "<!doctype html><html><body><script>"
                           "window.held = (() => new WeakRef({values: new Array(4096).fill(1)}))();"
                           "</script></body></html>";

typedef struct {
    bool done;
    char *value;
} scriptResult;

static void evaluated(GObject *source, GAsyncResult *result, gpointer data) {
    scriptResult *answer = data;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(source), result, &error);
    answer->value = value ? jsc_value_to_string(value) : g_strdup(error->message);
    if (value) g_object_unref(value);
    if (error) g_error_free(error);
    answer->done = true;
}
static bool scriptDone(void *context) { return ((scriptResult *)context)->done; }

// Reads whether the object of the WeakRef of the page is alive.
static char *heldState(WebKitWebView *webview) {
    scriptResult answer = {0};
    const char *script = "window.held.deref() === undefined ? 'collected' : 'alive'";
    webkit_web_view_evaluate_javascript(webview, script, -1, NULL, NULL, NULL, evaluated, &answer);
    eventWait("the page answers the state of the held object", scriptDone, &answer);
    return answer.value;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    mainWindow window = mainWindowCreate(0, 0, 320, 240, page);
    mainWindowWaitLoaded(window);

    char *before = heldState(window.webview);
    check(strcmp(before, "alive") == 0, "the object of the WeakRef is alive before the collection");
    check(main_sp_webview_collect_garbage(window.webview), "the collection request of the web view is sent");
    char *after = heldState(window.webview);
    printf("held object before the collection: %s, after: %s\n", before, after);
    check(strcmp(after, "collected") == 0, "the collection removes the object that only the WeakRef holds");
    check(!main_sp_webview_collect_garbage(window.window), "a view that is no web view is refused");
    g_free(before);
    g_free(after);
    mainWindowEnd();
    return failures ? 1 : 0;
}
