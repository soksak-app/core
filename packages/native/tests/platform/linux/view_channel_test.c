// The views of the surfaces of Linux (docs/spec/native-surfaces.md#view-surfaces, docs/spec/plugin-processes.md#view-processes): a
// view runs its channel script at document start and posts through the sok-view handler of the page world, its page receives the
// view import map and imports the core root, a file of the page that failed to load is reported with the outcome of each request,
// the view keeps its first document, a user script runs before the first page script, the end of its WebContent process and its
// responsiveness reach their receivers, the view stands in its surface host below the native plane, and the views of a plugin that
// share a process run in one WebContent process while a view that does not share, or a view of another plugin, runs in its own. A
// document region has neither the channel script nor the handler.
#define _GNU_SOURCE
#include "document_view.h"
#include "host_api_document.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "host_callbacks.h"
#include "webview_geometry.h"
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

// The contexts of the documents of the check: each document reports its state, its view messages, its end and its responsiveness
// under its own context.
enum { contexts = 16 };

// The last state of each document, the view messages of each document in their order, the ends of the WebContent process of each
// document and the responsiveness notices of each document in their order.
static char *states[contexts];
static GPtrArray *messages[contexts];
static int ended[contexts];
static GString *responsiveness[contexts];

static uintptr_t known(uintptr_t context) {
    if (context >= contexts) {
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
    if (!messages[known(context)]) messages[context] = g_ptr_array_new_with_free_func(g_free);
    g_ptr_array_add(messages[context], g_strdup(text));
}

static void viewEnded(uintptr_t context) { ended[known(context)]++; }

static void viewResponsiveness(uintptr_t context, bool responsive) {
    if (!responsiveness[known(context)]) responsiveness[context] = g_string_new(NULL);
    g_string_append_c(responsiveness[context], responsive ? 'r' : 'u');
}

// The requests of the core root that the host callback received, as "<plugin> <path>" lines.
static GString *coreRequests;
static const char coreModule[] = "export const value = 'served';";

static bool coreRootServe(uintptr_t context, char *plugin, char *path, void **bytes, size_t *length, char **type) {
    (void)context;
    g_string_append_printf(coreRequests, "%s %s\n", plugin, path);
    if (strcmp(path, "/probe.js") != 0) return false;
    *bytes = coreRootBufferCreate(sizeof coreModule - 1);
    if (!*bytes) return false;
    memcpy(*bytes, coreModule, sizeof coreModule - 1);
    *length = sizeof coreModule - 1;
    *type = strdup("text/javascript");
    return true;
}

static guint messageCount(uintptr_t context) { return messages[context] ? messages[context]->len : 0; }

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
    const char *name;
    const char *prefix;
} memberWait;

// Whether the member of the last state of the context starts with the prefix.
static bool memberStarts(void *data) {
    memberWait *wait = data;
    char *value = member(states[wait->context], wait->name);
    bool starts = g_str_has_prefix(value, wait->prefix);
    g_free(value);
    return starts;
}

static void waitMember(uintptr_t context, const char *name, const char *prefix, const char *what) {
    memberWait wait = {context, name, prefix};
    eventWait(what, memberStarts, &wait);
}

typedef struct {
    uintptr_t context;
    guint count;
} countWait;

static bool messagesArrived(void *data) {
    countWait *wait = data;
    return messageCount(wait->context) >= wait->count;
}

static bool endArrived(void *data) {
    countWait *wait = data;
    return (guint)ended[wait->context] >= wait->count;
}

static bool noticesArrived(void *data) {
    countWait *wait = data;
    return responsiveness[wait->context] && responsiveness[wait->context]->len >= wait->count;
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

typedef struct {
    bool done;
} evaluation;

static void evaluated(GObject *source, GAsyncResult *result, gpointer data) {
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(source), result, NULL);
    if (value) g_object_unref(value);
    if (data) ((evaluation *)data)->done = true;
}

static bool evaluationDone(void *call) { return ((evaluation *)call)->done; }

static void evaluate(WebKitWebView *view, const char *script) {
    evaluation call = {false};
    webkit_web_view_evaluate_javascript(view, script, -1, NULL, NULL, NULL, evaluated, &call);
    eventWait(script, evaluationDone, &call);
}

static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
}
static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }

// The first error record whose text starts with prefix, or NULL.
static const char *errorText(const char *prefix) {
    testRecordsDrain();
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        const char *text = testRecordString(record, "text");
        if (strcmp(record->name, "native.record.error") == 0 && text && g_str_has_prefix(text, prefix)) return text;
    }
    return NULL;
}

static const char *infoText(const char *prefix) {
    testRecordsDrain();
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        const char *text = testRecordString(record, "text");
        if (strcmp(record->name, "native.record.info") == 0 && text && g_str_has_prefix(text, prefix)) return text;
    }
    return NULL;
}

// The channel script posts the ready message at document start through the handler of the view.
static const char channelScript[] = "window.webkit.messageHandlers['sok-view'].postMessage("
                                    "{ event: 'view.ready', plugin: 'probe', document: 'doc-1' });";

// The view import map of the check, which maps the module name probe-core to the core root.
static const char importMap[] = "{\"imports\":{\"probe-core\":\"soksak://core/probe.js\"}}";

// The page reports whether the sok-view handler exists in its world and whether it holds an import map, and its module reports the
// value that it imports from the core root through the map, all through the title.
static const char page[] = "<!doctype html><meta charset=utf-8><title>loading</title>"
                           "<script>const handlers = window.webkit && window.webkit.messageHandlers;"
                           "document.title = 'handler ' + (handlers ? typeof handlers['sok-view'] : 'undefined') + ' map ' +"
                           " (document.querySelector('script[type=importmap]') !== null);</script>"
                           "<script type=module>import { value } from 'probe-core'; document.title += ' core ' + value;</script>";

// The theme script that the host adds to a view, and a page whose first script reads it.
static const char themeScript[] = "window.sokTheme = Object.freeze({\"scheme\":\"dark\"});";
static const char themePage[] = "<!doctype html><meta charset=utf-8><title>loading</title>"
                                "<script>document.title = 'theme ' + (window.sokTheme ? window.sokTheme.scheme : 'undefined');</script>";

static const char plainPage[] = "<!doctype html><meta charset=utf-8><title>view</title><body>view</body>";

// Creates the view of plugin under context, loads its page and waits until the load ended. Ends the check when no view is created,
// because each later step calls the view.
static WebKitWebView *openView(void *surface, const char *store, const char *folder, const char *plugin, const char *url,
    const char *script, bool sharesProcess, uintptr_t context) {
    WebKitWebView *view = documentCreate(surface, store, folder, plugin, "label", channelScript, sharesProcess, context);
    char name[160];
    snprintf(name, sizeof name, "the view %lu of %s is created", (unsigned long)context, plugin);
    check(view != NULL, name, main_sp_document_last_error());
    if (!view) {
        mainWindowEnd();
        exit(1);
    }
    documentSetViewMessage(view, context);
    documentSetViewEnded(view, context);
    documentSetViewResponsiveness(view, context);
    if (script) documentAddScript(view, script);
    main_sp_document_place(view, 0, 0, 0, 0, true);
    check(main_sp_document_load(view, url), url, NULL);
    char *address = g_strdup_printf("\"%s\"", url);
    waitMember(context, "url", address, "the view commits its page");
    waitMember(context, "loading", "false", "the view ends its load");
    g_free(address);
    return view;
}

// The position of window in the children of its parent, which GDK lists from the top to the bottom.
static int stackIndex(GdkWindow *window) {
    int index = 0;
    for (GList *child = gdk_window_peek_children(gdk_window_get_parent(window)); child; child = child->next, index++)
        if (child->data == window) return index;
    return -1;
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
    callbacks.view_ended = viewEnded;
    callbacks.view_responsiveness = viewResponsiveness;
    callbacks.core_root_serve = coreRootServe;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callbacks are not installed: %s\n", installed);
        return 1;
    }
    coreRequests = g_string_new(NULL);
    coreRootSet(0);
    main_sp_view_import_map_set(importMap);

    char *root = g_dir_make_tmp("view-channel-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    char *folder = g_build_filename(root, "probe", NULL);
    char *otherFolder = g_build_filename(root, "other", NULL);
    writeFile(folder, "ui/page.html", page);
    writeFile(folder, "ui/theme.html", themePage);
    writeFile(folder, "ui/plain.html", plainPage);
    writeFile(otherFolder, "ui/plain.html", plainPage);

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body style='margin:0'></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(surface, 0, 0, 320, 240);
    main_webviewSetSurfaceHidden(surface, false);

    // The arguments of a view are checked before a web view is made.
    check(!documentCreate(surface, store, NULL, NULL, NULL, channelScript, false, 0) &&
              strcmp(main_sp_document_last_error(), "the view has no folder") == 0,
          "a view without a folder is refused", main_sp_document_last_error());
    check(!documentCreate(surface, store, folder, NULL, NULL, channelScript, false, 0) &&
              strcmp(main_sp_document_last_error(), "the view has no plugin") == 0,
          "a view without a plugin is refused", main_sp_document_last_error());
    check(!documentCreate(surface, store, folder, "probe", NULL, "\xff", false, 0) &&
              strcmp(main_sp_document_last_error(), "the channel of the view is not UTF-8") == 0,
          "a channel that is not UTF-8 is refused", main_sp_document_last_error());
    check(!documentCreate(surface, store, folder, "probe", NULL, NULL, true, 0) &&
              strcmp(main_sp_document_last_error(), "a document region does not share a process") == 0,
          "a document region that shares a process is refused", main_sp_document_last_error());

    // The view runs the channel script, holds the sok-view handler in the page world, receives the import map and imports the core
    // root through it.
    enum { viewContext = 1 };
    WebKitWebView *view = openView(surface, store, folder, "probe", "soksak://probe/ui/page.html", NULL, false, viewContext);
    waitMember(viewContext, "title", "\"handler object map true core", "the view page reports its handler, map and core import");
    char *title = member(states[viewContext], "title");
    check(strcmp(title, "\"handler object map true core served\"") == 0,
          "the view page has the sok-view handler, the import map and the module of the core root", title);
    g_free(title);
    char *navigations = member(states[viewContext], "navigations");
    check(strcmp(navigations, "1") == 0, "the load of the view counts one navigation", navigations);
    g_free(navigations);
    check(strstr(coreRequests->str, "probe /probe.js\n") != NULL, "the core root resolver receives the plugin and the path",
          coreRequests->str);
    countWait ready = {viewContext, 1};
    eventWait("the ready message arrives", messagesArrived, &ready);
    const char *readyText = g_ptr_array_index(messages[viewContext], 0);
    // WebKit carries the value of a script message as a serialized value, which keeps no order of the members.
    char *readyMessage = member(readyText, "message");
    char *readyEvent = member(readyMessage, "event");
    char *readyPlugin = member(readyMessage, "plugin");
    char *readyDocument = member(readyMessage, "document");
    check(g_str_has_prefix(readyText, "{\"message\":{") && strcmp(readyEvent, "\"view.ready\"") == 0 &&
              strcmp(readyPlugin, "\"probe\"") == 0 && strcmp(readyDocument, "\"doc-1\"") == 0,
          "the view receives the ready message of the channel script", readyText);
    g_free(readyMessage);
    g_free(readyEvent);
    g_free(readyPlugin);
    g_free(readyDocument);
    char *digest = g_compute_checksum_for_string(G_CHECKSUM_SHA256, importMap, -1);
    char *served = g_strdup_printf("view page soksak://probe/ui/page.html holds the import map sha256 %s", digest);
    check(infoText(served) != NULL, "the served view page writes the digest of its import map", served);
    g_free(served);
    g_free(digest);

    // A core path that the resolver does not serve fails the request of the page.
    evaluate(view, "fetch('soksak://core/absent.js').then(() => 'served', () => 'failed')"
                   ".then((result) => { document.title = 'absent ' + result; })");
    waitMember(viewContext, "title", "\"absent", "the page reports the fetch of a refused core path");
    title = member(states[viewContext], "title");
    check(strcmp(title, "\"absent failed\"") == 0, "a core path that the resolver refuses fails the request", title);
    g_free(title);

    // A file of the page that failed to load has its cause beside the report: the outcome of each request of the page.
    guint before = messageCount(viewContext);
    evaluate(view, "{ const s = document.createElement('script'); s.src = 'soksak://probe/ui/absent.js'; s.onerror = () => "
                   "window.webkit.messageHandlers['sok-view'].postMessage({ event: 'view.error', plugin: 'probe', "
                   "reason: 'script soksak://probe/ui/absent.js failed to load' }); document.head.append(s); }");
    countWait reported = {viewContext, before + 1};
    eventWait("the view reports the file that failed to load", messagesArrived, &reported);
    const char *requests = errorText("script soksak://probe/ui/absent.js failed to load: requests of the page: ");
    check(requests && strstr(requests, "soksak://probe/ui/absent.js not found") &&
              strstr(requests, "soksak://probe/ui/page.html served ") && strstr(requests, "soksak://core/probe.js served ") &&
              strstr(requests, "soksak://core/absent.js not found"),
          "the report of a file that failed to load names the outcome of each request", requests);
    check(strstr(g_ptr_array_index(messages[viewContext], before), "\"event\":\"view.error\"") != NULL,
          "the report reaches the view receiver", g_ptr_array_index(messages[viewContext], before));

    // A value that is not JSON arrives as an error.
    before = messageCount(viewContext);
    evaluate(view, "window.webkit.messageHandlers['sok-view'].postMessage(undefined)");
    countWait undefinedMessage = {viewContext, before + 1};
    eventWait("the message that is not JSON arrives", messagesArrived, &undefinedMessage);
    check(strcmp(g_ptr_array_index(messages[viewContext], before), "{\"error\":\"the view channel message is not JSON\"}") == 0,
          "a value that is not JSON arrives as an error", g_ptr_array_index(messages[viewContext], before));

    // A message that holds a number that JSON writes as null is refused with the path of the number and the view, a refused call
    // is answered in the page with -32602, and a refused reply is passed on as the error of the reply, so neither stays open
    // (docs/spec/native-surfaces.md#view-surfaces, view channel item 8).
    before = messageCount(viewContext);
    evaluate(view, "addEventListener('message', (event) => { if (event.data?.sok === 1 && event.data.id === 7) "
                   "document.title = 'answered ' + event.data.error?.code + ' ' + event.data.error?.message; });"
                   "window.webkit.messageHandlers['sok-view'].postMessage({ event: 'probe', value: [1, { at: Infinity }] });"
                   "window.webkit.messageHandlers['sok-view'].postMessage({ sok: 1, id: 7, command: 'probe.run', params: { v: NaN } });"
                   "window.webkit.messageHandlers['sok-view'].postMessage({ sok: 1, reply: 9, result: { v: -Infinity } });");
    countWait nonFinite = {viewContext, before + 3};
    eventWait("the messages that hold numbers JSON writes as null arrive", messagesArrived, &nonFinite);
    char *refused = member(g_ptr_array_index(messages[viewContext], before), "error");
    check(g_str_has_prefix(refused, "\"view probe ") &&
              strstr(refused, ": the view channel message is not JSON: message.value[1].at is Infinity\"") != NULL,
          "a message with Infinity is refused with its path and its view", refused);
    g_free(refused);
    refused = member(g_ptr_array_index(messages[viewContext], before + 1), "error");
    check(strstr(refused, ": the view channel message is not JSON: message.params.v is NaN\"") != NULL,
          "a call with NaN is refused with its path", refused);
    g_free(refused);
    check(strcmp(g_ptr_array_index(messages[viewContext], before + 2),
              "{\"message\":{\"sok\":1,\"reply\":9,\"error\":{\"code\":-32000,\"message\":\"the view channel message is not JSON: "
              "message.result.v is -Infinity\"}}}") == 0,
          "a reply with -Infinity is passed on as the error of the reply", g_ptr_array_index(messages[viewContext], before + 2));
    check(errorText("view probe soksak://probe/ui/page.html: the view channel message is not JSON: message.result.v is -Infinity") != NULL,
          "the refused reply writes its reason", NULL);
    // The answer of the call is a window message posted before the next one, so the title is read at a later window message.
    evaluate(view, "addEventListener('message', (event) => { if (event.data === 'probe.after') "
                   "window.webkit.messageHandlers['sok-view'].postMessage({ event: 'probe.after', title: document.title }); });"
                   "window.postMessage('probe.after', location.origin);");
    countWait after = {viewContext, before + 4};
    eventWait("the window message after the answer arrives", messagesArrived, &after);
    const char *afterText = g_ptr_array_index(messages[viewContext], before + 3);
    check(strstr(afterText, "answered -32602 view probe ") && strstr(afterText, "message.params.v is NaN"),
          "the refused call is answered in the page", afterText);

    // A reload, which the page itself starts, would replace the document whose registrations the main page holds; the view keeps
    // its first document, and a move to a fragment keeps the document.
    guint readyMessages = messageCount(viewContext);
    evaluate(view, "location.reload()");
    waitMember(viewContext, "error", "\"a view keeps its first document", "the view reports the refused reload");
    waitMember(viewContext, "loading", "false", "the refused reload ends");
    navigations = member(states[viewContext], "navigations");
    check(strcmp(navigations, "1") == 0 && messageCount(viewContext) == readyMessages,
          "the refused reload starts no navigation and no document", navigations);
    g_free(navigations);
    check(errorText("a view keeps its first document: navigation to soksak://probe/ui/page.html refused") != NULL,
          "the refused reload writes an error record", NULL);
    title = member(states[viewContext], "title");
    check(strcmp(title, "\"absent failed\"") == 0, "the view keeps its document after the refused reload", title);
    g_free(title);
    evaluate(view, "location.hash = 'part'");
    waitMember(viewContext, "url", "\"soksak://probe/ui/page.html#part\"", "the move to a fragment commits");
    title = member(states[viewContext], "title");
    check(strcmp(title, "\"absent failed\"") == 0, "a move to a fragment keeps the document", title);
    g_free(title);

    // The view stands in its surface host below the native plane, so the overlay mask of the plane does not cut it.
    GtkWidget *plane = sp_surface_native_plane(surface);
    check(gtk_widget_get_parent(GTK_WIDGET(view)) == surface, "the view is a child of its surface host, not of the native plane",
          NULL);
    GdkWindow *viewWindow = gtk_widget_get_window(GTK_WIDGET(view));
    GdkWindow *planeWindow = gtk_widget_get_window(plane);
    check(viewWindow && planeWindow && gdk_window_get_parent(viewWindow) == gdk_window_get_parent(planeWindow) &&
              stackIndex(planeWindow) < stackIndex(viewWindow),
          "the native plane stands above the view", NULL);

    // The end of the WebContent process of the view calls its ended receiver once and ends its document.
    webkit_web_view_terminate_web_process(view);
    countWait viewEnd = {viewContext, 1};
    eventWait("the view reports the end of its process", endArrived, &viewEnd);
    waitMember(viewContext, "error", "\"the web content process ended\"", "the state of the view reports the end");
    check(ended[viewContext] == 1, "the end of the view process calls the ended receiver once", NULL);
    main_sp_document_close(view);

    // A document region has neither the channel script nor the handler, and its end calls no ended receiver.
    enum { regionContext = 2 };
    WebKitWebView *region = documentCreate(surface, store, folder, "probe", "label", NULL, false, regionContext);
    check(region != NULL, "a document region is created without a channel script", main_sp_document_last_error());
    main_sp_document_place(region, 0, 0, 0, 0, true);
    check(main_sp_document_load(region, "soksak://probe/ui/page.html"), "the region loads the page of its plugin", NULL);
    waitMember(regionContext, "title", "\"handler", "the region page reports its handler");
    title = member(states[regionContext], "title");
    check(strcmp(title, "\"handler undefined map false\"") == 0, "the region page has no sok-view handler and no import map", title);
    g_free(title);
    check(messageCount(regionContext) == 0, "the region sends no view message", NULL);
    webkit_web_view_terminate_web_process(region);
    waitMember(regionContext, "error", "\"the web content process ended\"", "the state of the region reports the end");
    check(ended[regionContext] == 0, "the end of a document region calls no view ended receiver", NULL);
    main_sp_document_close(region);

    // A user script of the view runs before the first page script.
    enum { themeContext = 3 };
    WebKitWebView *themed =
        openView(surface, store, folder, "probe", "soksak://probe/ui/theme.html", themeScript, false, themeContext);
    waitMember(themeContext, "title", "\"theme", "the theme page reports the scheme of its first script");
    title = member(states[themeContext], "title");
    check(strcmp(title, "\"theme dark\"") == 0, "the first page script reads the theme of the user script", title);
    g_free(title);

    // A WebContent process that a script keeps busy stops answering the check of a key event and answers again after the script.
    webkit_web_view_evaluate_javascript(themed, "{ const end = Date.now() + 6000; while (Date.now() < end) {} }", -1, NULL, NULL,
        NULL, evaluated, NULL);
    GdkEvent *key = gdk_event_new(GDK_KEY_PRESS);
    key->key.window = g_object_ref(gtk_widget_get_window(GTK_WIDGET(themed)));
    key->key.keyval = GDK_KEY_a;
    key->key.string = g_strdup("a");
    key->key.length = 1;
    key->key.hardware_keycode = 38;
    gdk_event_set_device(key, gdk_seat_get_keyboard(gdk_display_get_default_seat(gdk_display_get_default())));
    gtk_widget_event(GTK_WIDGET(themed), key);
    gdk_event_free(key);
    countWait notices = {themeContext, 2};
    eventWait("the busy process stops answering and answers again", noticesArrived, &notices);
    check(strcmp(responsiveness[themeContext]->str, "ur") == 0,
          "the responsiveness receiver takes the unresponsive and then the responsive notice", responsiveness[themeContext]->str);
    check(ended[themeContext] == 0, "a responsiveness notice does not end the view process", NULL);
    main_sp_document_close(themed);

    // The views of a plugin that share a process run in one WebContent process: the end of that process ends each of them, and no
    // view that does not share it or that belongs to another plugin.
    enum { sharingFirst = 4, sharingSecond = 5, ownProcess = 6, otherPlugin = 7, sharingLater = 8 };
    WebKitWebView *first = openView(surface, store, folder, "probe", "soksak://probe/ui/plain.html", NULL, true, sharingFirst);
    WebKitWebView *second = openView(surface, store, folder, "probe", "soksak://probe/ui/plain.html", NULL, true, sharingSecond);
    WebKitWebView *own = openView(surface, store, folder, "probe", "soksak://probe/ui/plain.html", NULL, false, ownProcess);
    WebKitWebView *other = openView(surface, store, otherFolder, "other", "soksak://other/ui/plain.html", NULL, true, otherPlugin);
    // A sharing view joins the remaining sharing view after the first one closes.
    main_sp_document_close(first);
    WebKitWebView *later = openView(surface, store, folder, "probe", "soksak://probe/ui/plain.html", NULL, true, sharingLater);
    webkit_web_view_terminate_web_process(second);
    countWait secondEnd = {sharingSecond, 1};
    eventWait("the sharing view reports the end of its process", endArrived, &secondEnd);
    countWait laterEnd = {sharingLater, 1};
    eventWait("the view that joined the process reports its end", endArrived, &laterEnd);
    check(ended[sharingSecond] == 1 && ended[sharingLater] == 1,
          "a sharing view created after the first one closed runs in the process of the remaining sharing view", NULL);
    // The end of the other processes would arrive in the turns that delivered the end of the shared process, so the views are
    // judged after the next answer of each of them.
    evaluate(own, "1");
    evaluate(other, "1");
    check(ended[ownProcess] == 0, "a view that does not share runs in its own process", NULL);
    check(ended[otherPlugin] == 0, "a sharing view of another plugin runs in its own process", NULL);
    check(ended[sharingFirst] == 0, "a closed view calls no ended receiver", NULL);
    main_sp_document_close(second);
    main_sp_document_close(own);
    main_sp_document_close(other);
    main_sp_document_close(later);

    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store ends", stored, storeEnd);
    check(strcmp(storeEnd, "closed") == 0, "the data store ends after its views close", storeEnd);
    mainWindowEnd();
    removeTree(root);
    g_free(root);
    g_free(store);
    g_free(folder);
    g_free(otherFolder);
    return failures ? 1 : 0;
}
