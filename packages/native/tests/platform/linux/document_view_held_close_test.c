// The held close of a view on Linux (docs/spec/native-surfaces.md#view-surfaces): a view that closes while another view of its
// WebContent process loads, or while the page code of such a view has sent no channel message, keeps its page out of the window and
// without its channel until no view of the process loads; a view that closes while no view of its process loads closes at once. The
// close ends the layout join and the input waits of the view in its turn, because a view out of its window never presents and
// receives no input.
#include "document_view.h"
#include "host_api_document.h"
#include "host_api_layout.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "host_callbacks.h"
#include "surface_layout_linux.h"
#include "webview_geometry.h"
#include "webview_input.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "support/records.h"

#include <glib/gstdio.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

enum { views = 3 };

// The last state of each view and the count of its channel messages.
static char *states[views];
static guint messages[views];

static uintptr_t known(uintptr_t context) {
    if (context >= views) {
        fprintf(stderr, "FAIL: a callback names the context %lu\n", (unsigned long)context);
        exit(1);
    }
    return context;
}

static void documentChanged(uintptr_t context, char *text) {
    g_free(states[known(context)]);
    states[context] = g_strdup(text);
}

static void viewMessage(uintptr_t context, char *text) {
    (void)text;
    messages[known(context)]++;
}

// The answers of the layout callbacks by context.
enum { answers = 8 };
static int answerCalls[answers];
static char *answerText[answers];

static void layoutReady(uintptr_t context, bool allowed) {
    (void)allowed;
    answerCalls[context]++;
}

static void joinEnded(uintptr_t context, char *reason) {
    answerCalls[context]++;
    free(answerText[context]);
    answerText[context] = reason ? strdup(reason) : NULL;
}

// The member of the JSON object text, as a JSON text that the caller releases with g_free, or "" when it has none.
static char *member(const char *object, const char *name) {
    JsonParser *parser = json_parser_new();
    char *found = NULL;
    if (object && json_parser_load_from_data(parser, object, -1, NULL) && JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser))) {
        JsonObject *root = json_node_get_object(json_parser_get_root(parser));
        if (json_object_has_member(root, name)) found = json_to_string(json_object_get_member(root, name), FALSE);
    }
    g_object_unref(parser);
    return found ? found : g_strdup("");
}

typedef struct {
    uintptr_t context;
    const char *url;
} loadWait;

// Whether the view of the context committed the address and ended its load.
static bool loaded(void *data) {
    loadWait *wait = data;
    char *url = member(states[wait->context], "url");
    char *loading = member(states[wait->context], "loading");
    char *expected = g_strdup_printf("\"%s\"", wait->url);
    bool done = strcmp(url, expected) == 0 && strcmp(loading, "false") == 0;
    g_free(expected);
    g_free(url);
    g_free(loading);
    return done;
}

static void waitLoaded(uintptr_t context, const char *url) {
    loadWait wait = {context, url};
    eventWait("the view ends its load", loaded, &wait);
}

typedef struct {
    uintptr_t context;
    guint count;
} countWait;

static bool messagesArrived(void *data) {
    countWait *wait = data;
    return messages[wait->context] >= wait->count;
}

static bool noHeldClose(void *data) {
    (void)data;
    return sp_document_held_closes_for_test() == 0;
}

static void writeFile(const char *folder, const char *name, const char *content) {
    char *path = g_build_filename(folder, name, NULL);
    char *parent = g_path_get_dirname(path);
    g_mkdir_with_parents(parent, 0700);
    if (!g_file_set_contents(path, content, -1, NULL)) {
        fprintf(stderr, "FAIL: %s is not written\n", path);
        exit(1);
    }
    g_free(parent);
    g_free(path);
}

static void removeTree(const char *path) {
    if (g_file_test(path, G_FILE_TEST_IS_DIR) && !g_file_test(path, G_FILE_TEST_IS_SYMLINK)) {
        GDir *dir = g_dir_open(path, 0, NULL);
        for (const char *name; dir && (name = g_dir_read_name(dir));) {
            char *child = g_build_filename(path, name, NULL);
            removeTree(child);
            g_free(child);
        }
        if (dir) g_dir_close(dir);
    }
    if (g_remove(path) != 0) fprintf(stderr, "FAIL: %s is not removed\n", path);
}

static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
}
static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }

// The number of info records of the check whose text starts with prefix.
static guint infoCount(const char *prefix) {
    testRecordsDrain();
    guint count = 0;
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        const char *text = testRecordString(record, "text");
        if (strcmp(record->name, "native.record.info") == 0 && text && g_str_has_prefix(text, prefix)) count++;
    }
    return count;
}

// The end of the input waits of a web view (webview_input.h).
static char *inputEnd;
static void inputEnded(void *context, const char *end) {
    (void)context;
    g_free(inputEnd);
    inputEnd = g_strdup(end);
}

// The channel script posts the start message view.ready at document start, as the channel script of the host does before the page
// code runs.
static const char channelScript[] = "window.webkit.messageHandlers['sok-view'].postMessage({ event: 'view.ready' });";
// The page of a view whose code sends a channel message as it runs, as the code of a view page does through the view bridge.
static const char page[] = "<!doctype html><meta charset=utf-8><title>view</title><body>view"
                           "<script>window.webkit.messageHandlers['sok-view'].postMessage({ call: 0 });</script></body>";
// The page of a view whose code has sent no channel message yet.
static const char quiet[] = "<!doctype html><meta charset=utf-8><title>quiet</title><body>quiet</body>";

// Creates a sharing view of the plugin probe under context and starts the load of url. Ends the check when no view is created,
// because each later step calls the view.
static WebKitWebView *startView(void *surface, const char *store, const char *folder, uintptr_t context, const char *url) {
    WebKitWebView *view = documentCreate(surface, store, folder, "probe", "label", channelScript, true, context);
    check(view != NULL, "a sharing view is created", main_sp_document_last_error());
    if (!view) {
        mainWindowEnd();
        exit(1);
    }
    documentSetViewMessage(view, context);
    main_sp_document_place(view, 0, 0, 0, 0, true);
    check(main_sp_document_load(view, url), url, NULL);
    return view;
}

static void evaluated(GObject *source, GAsyncResult *result, gpointer data) {
    (void)data;
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(source), result, NULL);
    if (value) g_object_unref(value);
}

static void post(WebKitWebView *view, const char *script) {
    webkit_web_view_evaluate_javascript(view, script, -1, NULL, NULL, NULL, evaluated, NULL);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    testRecordsStoreEverything();
    sp_host_callbacks callbacks = {
#define FIELD(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(FIELD)
#undef FIELD
    };
    callbacks.document_changed = documentChanged;
    callbacks.view_message = viewMessage;
    callbacks.native_layout_ready = layoutReady;
    callbacks.native_join_ended = joinEnded;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callbacks are not installed: %s\n", installed);
        return 1;
    }
    main_sp_view_import_map_set("{\"imports\":{}}");

    char *root = g_dir_make_tmp("document-view-held-close-XXXXXX", NULL);
    char *store = g_build_filename(root, "store", NULL);
    char *folder = g_build_filename(root, "probe", NULL);
    writeFile(folder, "page.html", page);
    writeFile(folder, "quiet.html", quiet);

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body style='margin:0'></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(surface, 0, 0, 320, 240);
    main_webviewSetSurfaceHidden(surface, false);

    WebKitWebView *first = startView(surface, store, folder, 0, "soksak://probe/page.html");
    waitLoaded(0, "soksak://probe/page.html");
    // The second view starts its load in this turn, so it loads when the first view closes.
    WebKitWebView *second = startView(surface, store, folder, 1, "soksak://probe/page.html");
    char *loading = member(states[1], "loading");
    check(states[1] == NULL || strcmp(loading, "true") == 0, "the second view loads when the first view closes", loading);
    g_free(loading);
    // The first view holds a layout join and an input wait, which its close ends in that turn.
    uintptr_t owner = (uintptr_t)window.window;
    nativeWindowLayoutBegin(owner, 11, 1);
    check(nativeWindowJoinView(owner, 11, first, 2) && main_surfaceLayoutCommit(owner, 11),
          "the join of the first view defers the commit of the layout transaction", NULL);
    sp_webview_input_end *end = webviewInputObserveEnd(first, inputEnded, NULL);
    check(end != NULL, "the end of the input of the first view is observed", NULL);
    guint waits = infoCount("probe page soksak://probe/page.html: the close waits for the loads of the views of its process");
    main_sp_document_close(first);
    check(sp_document_held_closes_for_test() == 1, "the view that closes while a view of its process loads keeps its page", NULL);
    check(infoCount("probe page soksak://probe/page.html: the close waits for the loads of the views of its process") == waits + 1,
          "the held close writes that it waits for the loads of the views of its process", NULL);
    check(gtk_widget_get_parent(GTK_WIDGET(first)) == NULL, "the view of the held close leaves its surface host", NULL);
    check(answerCalls[2] == 1 && answerText[2] && strcmp(answerText[2], "closed") == 0 && !surfaceLayoutIsPreparing(window.window),
          "the held close ends the layout join of the view with the reason closed in its turn", answerText[2]);
    check(inputEnd && strcmp(inputEnd, "the web view was closed") == 0, "the held close ends the input waits of the view", inputEnd);
    guint ends = infoCount("probe page soksak://probe/page.html: the held close ends");
    waitLoaded(1, "soksak://probe/page.html");
    // The load of the second view ends before or after its page code sends its first message, and either end tells the held close.
    eventWait("the held close ends after the load of the second view", noHeldClose, NULL);
    check(sp_document_held_closes_for_test() == 0, "the held close ends when the load of the other view ends", NULL);
    check(infoCount("probe page soksak://probe/page.html: the held close ends") == ends + 1, "the end of the held close is written",
          NULL);

    // The page of a view whose load ended but whose page code has sent no channel message may still wait for module loads that it
    // shares with the closing view, so the close waits for the first message of that page other than view.ready.
    WebKitWebView *third = startView(surface, store, folder, 2, "soksak://probe/quiet.html");
    waitLoaded(2, "soksak://probe/quiet.html");
    countWait ready = {2, 1};
    eventWait("the view.ready message of the third view", messagesArrived, &ready);
    main_sp_document_close(second);
    check(sp_document_held_closes_for_test() == 1,
          "the view that closes while the page of a view of its process has sent no message keeps its page", NULL);
    guint before = messages[2];
    post(third, "window.webkit.messageHandlers['sok-view'].postMessage({ event: 'view.ready' })");
    countWait readyAgain = {2, before + 1};
    eventWait("the second view.ready message of the third view", messagesArrived, &readyAgain);
    check(sp_document_held_closes_for_test() == 1, "the start message view.ready keeps the close held", NULL);
    post(third, "window.webkit.messageHandlers['sok-view'].postMessage({ call: 1 })");
    countWait call = {2, before + 2};
    eventWait("the first page message of the third view", messagesArrived, &call);
    check(sp_document_held_closes_for_test() == 0, "the held close ends at the first message of the page code", NULL);

    // No view of the process loads, so the close ends at once.
    waits = infoCount("probe page soksak://probe/quiet.html: the close waits");
    main_sp_document_close(third);
    check(sp_document_held_closes_for_test() == 0 && infoCount("probe page soksak://probe/quiet.html: the close waits") == waits,
          "a view that closes while no view of its process loads closes at once", NULL);

    main_sp_surface_close(surface);
    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store ends", stored, storeEnd);
    check(strcmp(storeEnd, "closed") == 0, "the data store ends after its views close", storeEnd);
    mainWindowEnd();
    removeTree(root);
    g_free(root);
    g_free(store);
    g_free(folder);
    g_free(inputEnd);
    return failures ? 1 : 0;
}
