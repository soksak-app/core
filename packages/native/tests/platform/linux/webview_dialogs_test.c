// Checks the dialogs of the pages of a window on Linux (docs/spec/exposure.md#dialogs): while the host holds them, the file chooser
// of a file input and the destination of a download are requests that the host answers, with no chooser; without a hold the file
// chooser goes to the handler of the framework, and a download goes into the download folder under a name that no file there has.
// The host API gives each request and each end of an answer to its callback context. Each wait ends by the event that answers it.
#include <glib/gstdio.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <string.h>
#include "host_api_window.h"
#include "host_callbacks.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "webview_dialogs.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

// The requests that a hold received, in order: the number and the parsed JSON of each.
#define MAX_REQUESTS 16
static uint64_t numbers[MAX_REQUESTS];
static JsonObject *requests[MAX_REQUESTS];
static int requestCount;

static void requested(void *context, uint64_t request, const char *json) {
    (void)context;
    if (requestCount == MAX_REQUESTS) {
        fprintf(stderr, "FAIL: the check takes at most %d requests\n", MAX_REQUESTS);
        exit(1);
    }
    JsonNode *node = json_from_string(json, NULL);
    numbers[requestCount] = request;
    requests[requestCount] = node && JSON_NODE_HOLDS_OBJECT(node) ? json_object_ref(json_node_get_object(node)) : NULL;
    if (node) json_node_unref(node);
    requestCount++;
}

static bool requestsReach(void *count) { return requestCount >= *(int *)count; }

static void waitRequests(int count, const char *what) { eventWait(what, requestsReach, &count); }

static const char *member(JsonObject *object, const char *name) {
    JsonNode *node = object ? json_object_get_member(object, name) : NULL;
    return node && JSON_NODE_HOLDS_VALUE(node) && json_node_get_value_type(node) == G_TYPE_STRING ? json_node_get_string(node) : NULL;
}

static bool isNull(JsonObject *object, const char *name) {
    JsonNode *node = object ? json_object_get_member(object, name) : NULL;
    return node && JSON_NODE_HOLDS_NULL(node);
}

static bool flag(JsonObject *object, const char *name) {
    return object && json_object_has_member(object, name) && json_object_get_boolean_member(object, name);
}

// The end of one answer.
typedef struct {
    int calls;
    char *error;
} answer;

static void answered(void *context, const char *error) {
    answer *end = context;
    end->calls++;
    g_free(end->error);
    end->error = g_strdup(error);
}

static bool answeredOnce(void *context) { return ((answer *)context)->calls != 0; }

// Answers request with the one path, or cancels it; end receives the end of the answer, also later for a download.
static void answerWith(answer *end, uint64_t request, const char *path, bool cancel) {
    const char *paths[] = {path};
    sp_dialog_answer(request, paths, path ? 1 : 0, cancel, answered, end);
}

// The file choosers that the handler of the framework received; it cancels each, as a person who closes the chooser.
static int frameworkChoosers;
static gboolean frameworkChooser(WebKitWebView *view, WebKitFileChooserRequest *request, gpointer data) {
    (void)view;
    (void)data;
    frameworkChoosers++;
    webkit_file_chooser_request_cancel(request);
    return TRUE;
}

static bool choosersReach(void *count) { return frameworkChoosers >= *(int *)count; }

// Runs script in the page and returns its string result, or NULL when it gives none.
typedef struct {
    bool done;
    char *text;
} scriptCall;

static void scriptReplied(GObject *object, GAsyncResult *result, gpointer data) {
    scriptCall *call = data;
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(object), result, NULL);
    if (value && jsc_value_is_string(value)) call->text = jsc_value_to_string(value);
    if (value) g_object_unref(value);
    call->done = true;
}

static bool scriptDone(void *context) { return ((scriptCall *)context)->done; }

static char *run(WebKitWebView *view, const char *script) {
    scriptCall call = {0};
    webkit_web_view_evaluate_javascript(view, script, -1, NULL, NULL, NULL, scriptReplied, &call);
    eventWait(script, scriptDone, &call);
    return call.text;
}

// Opens the chooser of the file input id, as a press on it does.
static void openChooser(WebKitWebView *view, const char *id) {
    char *script = g_strdup_printf("document.getElementById('%s').click(); 'opened'", id);
    g_free(run(view, script));
    g_free(script);
}

static bool textIs(WebKitWebView *view, const char *script, const char *expected) {
    char *text = run(view, script);
    bool same = text && strcmp(text, expected) == 0;
    if (!same) fprintf(stderr, "%s gives %s, not %s\n", script, text ? text : "no text", expected);
    g_free(text);
    return same;
}

static char *contents(const char *path) {
    char *text = NULL;
    return g_file_get_contents(path, &text, NULL, NULL) ? text : NULL;
}

static bool contentsAre(const char *path, const char *expected) {
    char *text = contents(path);
    bool same = text && strcmp(text, expected) == 0;
    g_free(text);
    return same;
}

// A download that the check started, and its end.
static void downloadFinished(WebKitDownload *download, gpointer data) {
    (void)download;
    *(bool *)data = true;
}

static bool flagSet(void *data) { return *(bool *)data; }

static WebKitDownload *download(WebKitWebView *view, const char *uri, bool *finished) {
    *finished = false;
    WebKitDownload *started = webkit_web_view_download_uri(view, uri);
    g_signal_connect(started, "finished", G_CALLBACK(downloadFinished), finished);
    return started;
}

static void removeFolder(const char *folder) {
    GDir *dir = g_dir_open(folder, 0, NULL);
    const char *name;
    while (dir && (name = g_dir_read_name(dir))) {
        char *path = g_build_filename(folder, name, NULL);
        g_remove(path);
        g_free(path);
    }
    if (dir) g_dir_close(dir);
    g_rmdir(folder);
}

// The callbacks of the host API: the context and the arguments of the last of each.
static uintptr_t hostRequestedContext;
static uint64_t hostRequest;
static char *hostRequestJSON;
static int hostRequests;
static void hostRequested(uintptr_t context, unsigned long long request, char *json) {
    hostRequestedContext = context;
    hostRequest = request;
    g_free(hostRequestJSON);
    hostRequestJSON = g_strdup(json);
    hostRequests++;
}

static uintptr_t hostAnsweredContext;
static char *hostAnswerError;
static int hostAnswers;
static void hostAnswered(uintptr_t context, char *error) {
    hostAnsweredContext = context;
    g_free(hostAnswerError);
    hostAnswerError = g_strdup(error);
    hostAnswers++;
}

static bool countReaches(void *context) { return *(int *)context >= 1; }

// The page names each change of a file input in its title as `<id>:<count>:<first name>`, so the check waits for the change.
static const char page[] = "<!doctype html><body><input type=file id=one><input type=file id=many multiple><script>"
                           "for (const input of document.querySelectorAll('input')) input.addEventListener('change', () => "
                           "document.title = input.id + ':' + input.files.length + ':' + (input.files[0]?.name ?? ''));"
                           "</script></body>";

static bool titleIs(void *context) {
    void **pair = context;
    const char *title = webkit_web_view_get_title(pair[0]);
    return title && strcmp(title, pair[1]) == 0;
}

// Waits until the title of view is title, which the page sets at the change of a file input.
static void waitTitle(WebKitWebView *view, const char *title) {
    void *pair[] = {view, (void *)title};
    char *what = g_strdup_printf("the page title %s", title);
    eventWait(what, titleIs, pair);
    g_free(what);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    callbacks.native_dialog_requested = hostRequested;
    callbacks.native_dialog_answered = hostAnswered;
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");
    char *folder = g_dir_make_tmp("webview-dialogs-test-XXXXXX", NULL);
    char *downloads = g_build_filename(folder, "downloads", NULL);
    g_mkdir(downloads, 0700);
    char *chosen = g_build_filename(folder, "chosen.txt", NULL);
    g_file_set_contents(chosen, "chosen", -1, NULL);
    char *source = g_build_filename(folder, "source.txt", NULL);
    g_file_set_contents(source, "downloaded", -1, NULL);
    char *sourceURI = g_filename_to_uri(source, NULL, NULL);

    mainWindow window = mainWindowCreate(100, 100, 400, 300, page);
    mainWindowWaitLoaded(window);
    sp_webview_route_dialogs(window.webview);
    sp_webview_route_dialogs(window.webview);
    // The handler of the framework is connected after the route, as the handlers of a framework that connects after the host
    // routes its web view.
    g_signal_connect(window.webview, "run-file-chooser", G_CALLBACK(frameworkChooser), NULL);

    openChooser(window.webview, "one");
    int one = 1;
    eventWait("the chooser of the framework", choosersReach, &one);
    check(frameworkChoosers == 1 && requestCount == 0, "without a hold the file chooser goes to the framework");

    void *hold = sp_window_hold_dialogs(window.window, requested, NULL);
    check(hold != NULL, "the dialogs of a window are held");
    check(sp_window_hold_dialogs(window.window, requested, NULL) == NULL, "a second hold of the same window is refused");
    check(sp_window_hold_dialogs(NULL, requested, NULL) == NULL, "a hold of no window is refused");

    openChooser(window.webview, "one");
    waitRequests(1, "the request of the held chooser");
    JsonObject *open = requests[0];
    check(strcmp(member(open, "kind") ? member(open, "kind") : "", "open") == 0 && !flag(open, "multiple") &&
              !flag(open, "directories") && isNull(open, "suggestedName") && isNull(open, "directory") && isNull(open, "url"),
        "the held chooser of a single file input is an open request with every field");
    check(frameworkChoosers == 1, "the held chooser does not reach the framework");
    answer applied = {0};
    answerWith(&applied, numbers[0], chosen, false);
    check(applied.calls == 1 && applied.error == NULL, "the answer of an open is applied");
    waitTitle(window.webview, "one:1:chosen.txt");
    check(textIs(window.webview, "document.getElementById('one').files[0]?.name ?? 'none'", "chosen.txt"),
        "the file input holds the chosen file");
    answer again = {0};
    answerWith(&again, numbers[0], chosen, false);
    char *expected = g_strdup_printf("no request %llu waits", (unsigned long long)numbers[0]);
    check(again.calls == 1 && again.error && strcmp(again.error, expected) == 0, "an answer of a request that waits no more fails");
    g_free(expected);
    answer late = {0};
    answerWith(&late, numbers[0], NULL, true);
    check(late.calls == 1 && late.error == NULL, "a cancel of a request that waits no more is applied and changes nothing");

    openChooser(window.webview, "many");
    waitRequests(2, "the request of the held multiple chooser");
    check(flag(requests[1], "multiple"), "the chooser of a multiple file input is a request that takes several files");
    answer cancelled = {0};
    answerWith(&cancelled, numbers[1], NULL, true);
    check(cancelled.calls == 1 && cancelled.error == NULL, "a cancel of an open is applied");
    check(textIs(window.webview, "String(document.getElementById('many').files.length)", "0"),
        "the cancelled file input holds no file");

    // A held download asks for its destination and is written there when it is answered; the answer replaces the file there.
    bool finished = false;
    download(window.webview, sourceURI, &finished);
    waitRequests(3, "the request of the held download");
    JsonObject *place = requests[2];
    check(strcmp(member(place, "kind") ? member(place, "kind") : "", "download") == 0 &&
              strcmp(member(place, "suggestedName") ? member(place, "suggestedName") : "", "source.txt") == 0 &&
              strcmp(member(place, "url") ? member(place, "url") : "", sourceURI) == 0 && !flag(place, "multiple"),
        "a held download is a download request with its name and its address");
    char *target = g_build_filename(folder, "target.txt", NULL);
    g_file_set_contents(target, "old", -1, NULL);
    answer written = {0};
    answerWith(&written, numbers[2], target, false);
    check(written.calls == 0, "the answer of a download waits for the end of the download");
    eventWait("the end of the answered download", answeredOnce, &written);
    check(written.calls == 1 && written.error == NULL && contentsAre(target, "downloaded"),
        "the answered download replaces the file at its path and then ends its answer");
    eventWait("the end of the download", flagSet, &finished);

    download(window.webview, sourceURI, &finished);
    waitRequests(4, "the request of the second held download");
    answer two = {0};
    const char *paths[] = {target, source};
    sp_dialog_answer(numbers[3], paths, 2, false, answered, &two);
    check(two.calls == 1 && two.error && strcmp(two.error, "a download takes one path") == 0, "a download refuses two paths");
    answer dropped = {0};
    answerWith(&dropped, numbers[3], NULL, true);
    check(dropped.calls == 1 && dropped.error == NULL, "a cancel of a download is applied");
    eventWait("the end of the cancelled download", flagSet, &finished);

    // The release answers each waiting request as cancelled, and a chooser after it goes to the framework again.
    openChooser(window.webview, "one");
    waitRequests(5, "the request that the release cancels");
    sp_window_release_dialogs(hold);
    answer released = {0};
    answerWith(&released, numbers[4], chosen, false);
    check(released.calls == 1 && released.error != NULL, "the release cancels the request that waits");
    check(textIs(window.webview, "document.getElementById('one').files[0]?.name ?? 'none'", "chosen.txt"),
        "the cancelled request leaves the file input as it was");
    openChooser(window.webview, "one");
    int two_choosers = 2;
    eventWait("the chooser of the framework after the release", choosersReach, &two_choosers);
    check(frameworkChoosers == 2 && requestCount == 5, "after the release the file chooser goes to the framework");

    // Without a hold a download goes into the download folder under a name that no file there has.
    sp_dialogs_set_download_folder(downloads);
    download(window.webview, sourceURI, &finished);
    eventWait("the end of the first download without a hold", flagSet, &finished);
    download(window.webview, sourceURI, &finished);
    eventWait("the end of the second download without a hold", flagSet, &finished);
    char *first = g_build_filename(downloads, "source.txt", NULL);
    char *second = g_build_filename(downloads, "source 2.txt", NULL);
    check(contentsAre(first, "downloaded") && contentsAre(second, "downloaded") && requestCount == 5,
        "a download without a hold goes into the download folder under a free name");

    // A hold keeps its window, so its release after the window was destroyed ends it.
    mainWindow closing = mainWindowCreate(200, 200, 200, 200, page);
    void *closingHold = sp_window_hold_dialogs(closing.window, requested, NULL);
    gtk_widget_destroy(GTK_WIDGET(closing.window));
    sp_window_release_dialogs(closingHold);
    check(closingHold != NULL, "a hold ends after its window was destroyed");

    // The host API gives each request and each end of an answer to its callback context.
    void *hostHold = nativeWindowHoldDialogs((uintptr_t)window.window, 7);
    check(hostHold != NULL, "nativeWindowHoldDialogs holds the dialogs of the window");
    check(nativeWindowHoldDialogs((uintptr_t)window.window, 8) == NULL, "nativeWindowHoldDialogs refuses a second hold");
    openChooser(window.webview, "many");
    eventWait("the request of the host API", countReaches, &hostRequests);
    check(hostRequests == 1 && hostRequestedContext == 7 && hostRequestJSON && strstr(hostRequestJSON, "\"kind\":\"open\""),
        "native_dialog_requested gives the request to the context of the hold");
    char *hostPaths[] = {chosen};
    nativeDialogAnswer(hostRequest, hostPaths, 1, false, 9);
    eventWait("the end of the answer of the host API", countReaches, &hostAnswers);
    check(hostAnswers == 1 && hostAnsweredContext == 9 && hostAnswerError == NULL,
        "native_dialog_answered gives the end of the answer to its context");
    // The page applies the chosen files after the answer, and a file input opens no second chooser before that.
    waitTitle(window.webview, "many:1:chosen.txt");
    main_sp_window_release_dialogs(hostHold);
    openChooser(window.webview, "one");
    int three = 3;
    eventWait("the chooser of the framework after the release of the host API", choosersReach, &three);
    check(hostRequests == 1, "main_sp_window_release_dialogs ends the hold");

    for (int index = 0; index < requestCount; index++) {
        if (requests[index]) json_object_unref(requests[index]);
    }
    mainWindowEnd();
    removeFolder(downloads);
    removeFolder(folder);
    return failures ? 1 : 0;
}
