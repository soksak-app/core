// The page channel of a document region of Linux (docs/spec/native-surfaces.md#document-regions, #document-streams, #box-query):
// a plugin document sends each message of its window, and a value that is not plain JSON as an error; the host posts JSON text to
// the committed plugin document and to no other; the element stream sends one snapshot per acknowledgement and the request stream
// the entries of the document, and a new document resets both; the query answers the media, capture and form state; the box query
// measures the elements of a selector and refuses a bad selector or property; a press of the left button on the region is an event;
// the link under the pointer is in the state.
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
#include <libsoup/soup.h>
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

// The texts that each callback received, in their order, by the context of the call.
static GPtrArray *received[64];

static void receive(uintptr_t context, const char *text) {
    if (context >= G_N_ELEMENTS(received)) {
        fprintf(stderr, "FAIL: a callback names the context %lu\n", (unsigned long)context);
        exit(1);
    }
    if (!received[context]) received[context] = g_ptr_array_new_with_free_func(g_free);
    g_ptr_array_add(received[context], g_strdup(text));
}

static void documentChanged(uintptr_t context, char *text) { receive(context, text); }
static void documentMessage(uintptr_t context, char *text) { receive(context, text); }
static void documentStream(uintptr_t context, char *text) { receive(context, text); }
static void documentQueried(uintptr_t context, char *text) { receive(context, text); }
static void documentBoxed(uintptr_t context, char *text) { receive(context, text); }
static void documentEvent(uintptr_t context, char *text) { receive(context, text); }

enum { changedContext = 7, messageContext = 11, streamContext = 12, eventContext = 13, queryContext = 21, boxContext = 31 };

static guint count(uintptr_t context) { return received[context] ? received[context]->len : 0; }
static const char *text(uintptr_t context, guint index) { return g_ptr_array_index(received[context], index); }
static const char *last(uintptr_t context) { return count(context) ? text(context, count(context) - 1) : ""; }

typedef struct {
    uintptr_t context;
    const char *fragment;
} textWait;

// Whether a text of the context holds the fragment.
static bool holds(void *data) {
    textWait *wait = data;
    for (guint index = 0; index < count(wait->context); index++)
        if (strstr(text(wait->context, index), wait->fragment)) return true;
    return false;
}

static void waitFor(uintptr_t context, const char *fragment, const char *what) {
    textWait wait = {context, fragment};
    eventWait(what, holds, &wait);
}

static void forget(uintptr_t context) {
    if (received[context]) g_ptr_array_set_size(received[context], 0);
}

// The number of texts of the context that hold the fragment.
static guint holding(uintptr_t context, const char *fragment) {
    guint found = 0;
    for (guint index = 0; index < count(context); index++)
        if (strstr(text(context, index), fragment)) found++;
    return found;
}

// Whether the last state shows the address with no load. The address of the state is its first member; the history of the state
// also names addresses.
static bool loadEnded(void *url) {
    const char *state = last(changedContext);
    char *address = g_strdup_printf("{\"url\":\"%s\"", (const char *)url);
    bool ended = g_str_has_prefix(state, address) && strstr(state, "\"loading\":false");
    g_free(address);
    return ended;
}

typedef struct {
    bool done;
} evaluation;

static void evaluated(GObject *source, GAsyncResult *result, gpointer data) {
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(source), result, NULL);
    if (value) g_object_unref(value);
    ((evaluation *)data)->done = true;
}

static bool evaluationDone(void *call) { return ((evaluation *)call)->done; }

static void evaluate(WebKitWebView *view, const char *script) {
    evaluation call = {false};
    webkit_web_view_evaluate_javascript(view, script, -1, NULL, NULL, NULL, evaluated, &call);
    eventWait(script, evaluationDone, &call);
}

static void writeFile(const char *folder, const char *name, const char *content) {
    char *path = g_build_filename(folder, name, NULL);
    if (!g_file_set_contents(path, content, -1, NULL)) {
        fprintf(stderr, "FAIL: %s is not written\n", path);
        exit(1);
    }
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

// A PNG of one pixel, so the document requests a resource.
static const unsigned char png[] = {0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d,
    0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d,
    0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82};

static void servePixel(SoupServer *server, SoupServerMessage *message, const char *path, GHashTable *query, gpointer data) {
    (void)server;
    (void)path;
    (void)query;
    (void)data;
    soup_server_message_set_status(message, 200, NULL);
    soup_server_message_set_response(message, "image/png", SOUP_MEMORY_STATIC, (const char *)png, sizeof png);
}

static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
}
static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }

// The member of the JSON object text, as a JSON text that the caller releases with g_free.
static char *member(const char *object, const char *name) {
    JsonParser *parser = json_parser_new();
    char *found = NULL;
    if (json_parser_load_from_data(parser, object, -1, NULL) && JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser))) {
        JsonObject *root = json_node_get_object(json_parser_get_root(parser));
        if (json_object_has_member(root, name)) found = json_to_string(json_object_get_member(root, name), FALSE);
    }
    g_object_unref(parser);
    return found ? found : g_strdup("");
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
    callbacks.document_message = documentMessage;
    callbacks.document_stream = documentStream;
    callbacks.document_queried = documentQueried;
    callbacks.document_boxed = documentBoxed;
    callbacks.document_event = documentEvent;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callbacks are not installed: %s\n", installed);
        return 1;
    }

    char *root = g_dir_make_tmp("document-page-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    char *folder = g_build_filename(root, "plugin", NULL);
    g_mkdir(folder, 0700);
    // WebKit records resource timing only for http and https requests, so the image of the page comes from a local HTTP server.
    SoupServer *server = soup_server_new(NULL, NULL);
    soup_server_add_handler(server, "/pixel.png", servePixel, NULL, NULL);
    GError *listenError = NULL;
    if (!soup_server_listen_local(server, 0, SOUP_SERVER_LISTEN_IPV4_ONLY, &listenError)) {
        fprintf(stderr, "FAIL: the HTTP server does not listen: %s\n", listenError->message);
        return 1;
    }
    GSList *addresses = soup_server_get_uris(server);
    char *messagesPage = g_strdup_printf("<!doctype html><html><head><title>messages</title></head><body style='margin:0'>"
        "<div id='box' class='a b' style='position:absolute;left:5px;top:6px;width:40px;height:30px;color:rgb(1, 2, 3)'></div>"
        "<a id='link' href='soksak://demo/second.html' style='position:absolute;left:0;top:100px;width:50px;height:20px;"
        "display:block'>link</a>"
        "<img src='http://127.0.0.1:%d/pixel.png'>"
        "<script>addEventListener('message', (event) => { if (event.data && event.data.echo) "
        "window.postMessage({ echoed: event.data.echo }, location.origin); });"
        "window.postMessage(new ArrayBuffer(2), location.origin);</script></body></html>",
        g_uri_get_port(addresses->data));
    g_slist_free_full(addresses, (GDestroyNotify)g_uri_unref);
    writeFile(folder, "messages.html", messagesPage);
    g_free(messagesPage);
    writeFile(folder, "second.html", "<!doctype html><html><body><p>second</p></body></html>");

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body style='margin:0'></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(surface, 0, 0, 320, 240);
    main_webviewSetSurfaceHidden(surface, false);

    WebKitWebView *region = documentCreate(surface, store, folder, "demo", "label", NULL, false, changedContext);
    check(region != NULL, "a region is created", main_sp_document_last_error());
    documentSetMessage(region, messageContext);
    documentSetStream(region, streamContext);
    documentSetEvent(region, eventContext);
    main_sp_document_place(region, 0, 0, 0, 0, true);

    check(!main_sp_document_post(region, "{\"echo\":\"early\"}"), "a post before the first commit is refused", NULL);
    documentBoxes(region, "#box", "[]", boxContext);
    waitFor(boxContext, "\"error\"", "the box query of a region without a page answers");
    check(strcmp(last(boxContext), "{\"error\":\"the document region shows no page\"}") == 0, "a region without a page has no boxes",
          last(boxContext));

    check(main_sp_document_load(region, "soksak://demo/messages.html"), "the page of messages loads", NULL);
    eventWait("the page of messages loads", loadEnded, "soksak://demo/messages.html");
    waitFor(messageContext, "ArrayBuffer", "the message that is not JSON arrives");
    check(strcmp(text(messageContext, 0), "{\"error\":\"the message holds an ArrayBuffer, which is not JSON\"}") == 0,
          "a message that is not plain JSON arrives as an error that names its type", text(messageContext, 0));

    // The host posts JSON text, which the page receives as a value and answers.
    check(main_sp_document_post(region, "{\"echo\":\"x\"}"), "a post to the plugin document runs", NULL);
    waitFor(messageContext, "echoed", "the page answers the post");
    check(holding(messageContext, "{\"message\":{\"echo\":\"x\"}}") == 1, "the page also sends the message that the host posted",
          NULL);
    check(holding(messageContext, "{\"message\":{\"echoed\":\"x\"}}") == 1, "the answer of the page arrives as a message", NULL);
    check(main_sp_document_post(region, "{"), "a post of text that is not JSON runs", NULL);
    waitFor(messageContext, "post failed", "the failed post is reported");
    check(!main_sp_document_post(region, "\xff\xfe"), "a post of text that is not UTF-8 is refused", NULL);

    // The element stream sends a snapshot and no further one until the host acknowledges it.
    check(!main_sp_document_stream_on(region, "bogus", true), "an unknown stream is refused", NULL);
    check(main_sp_document_stream_on(region, "elements", true), "the element stream turns on", NULL);
    waitFor(streamContext, "\"seq\":1", "the first snapshot arrives");
    const char *snapshot = text(streamContext, 0);
    check(strstr(snapshot, "\"stream\":\"elements\"") && strstr(snapshot, "\"type\":\"snapshot\"") &&
              strstr(snapshot, "{\"node\":1,\"depth\":0,\"tag\":\"html\",\"id\":\"\",\"class\":\"\"}") &&
              strstr(snapshot, "\"tag\":\"div\",\"id\":\"box\",\"class\":\"a b\"") && strstr(snapshot, "\"truncated\":false"),
          "the snapshot lists the elements of the document", snapshot);
    evaluate(region, "document.body.appendChild(document.createElement('section')); "
                     "document.body.appendChild(document.createElement('aside'))");
    evaluate(region, "document.body.appendChild(document.createElement('footer'))");
    check(holding(streamContext, "\"type\":\"snapshot\"") == 1, "no snapshot follows before the acknowledgement", NULL);
    check(!main_sp_document_stream_ack(region, 9), "an acknowledgement of a snapshot that was not sent is refused", NULL);
    check(main_sp_document_stream_ack(region, 1), "the acknowledgement of the snapshot is taken", NULL);
    waitFor(streamContext, "\"seq\":2", "one snapshot follows the acknowledgement");
    check(strstr(last(streamContext), "\"tag\":\"footer\"") && strstr(last(streamContext), "\"tag\":\"section\""),
          "the next snapshot holds every change made meanwhile", last(streamContext));
    check(holding(streamContext, "\"type\":\"snapshot\"") == 2, "the changes made meanwhile make one snapshot", NULL);

    // The request stream sends the navigation entry first and then the resources of the document.
    check(main_sp_document_stream_on(region, "requests", true), "the request stream turns on", NULL);
    waitFor(streamContext, "\"type\":\"entries\"", "the entries of the requests arrive");
    const char *entries = NULL;
    // The stream may send the entries in more than one message, so the check reads the first one.
    for (guint index = 0; entries == NULL && index < count(streamContext); index++)
        if (strstr(text(streamContext, index), "\"type\":\"entries\"")) entries = text(streamContext, index);
    check(strstr(entries, "{\"url\":\"soksak://demo/messages.html\",\"type\":\"navigation\"") != NULL,
          "the first entries begin with the navigation", entries);
    waitFor(streamContext, "pixel.png", "the entry of the image arrives");

    // A new document resets both streams.
    forget(streamContext);
    check(main_sp_document_load(region, "soksak://demo/second.html"), "the second page loads", NULL);
    eventWait("the second page loads", loadEnded, "soksak://demo/second.html");
    check(holding(streamContext, "{\"stream\":\"elements\",\"message\":{\"type\":\"reset\"}}") == 1 &&
              holding(streamContext, "{\"stream\":\"requests\",\"message\":{\"type\":\"reset\"}}") == 1,
          "a new document resets both streams", NULL);
    waitFor(streamContext, "\"seq\":3", "the new document sends a snapshot");
    check(main_sp_document_stream_ack(region, 2), "an acknowledgement of a snapshot from before the reset releases nothing", NULL);
    check(main_sp_document_stream_on(region, "elements", false) && main_sp_document_stream_on(region, "requests", false),
          "the streams turn off", NULL);

    // The query of the memory saver.
    documentQuery(region, queryContext);
    waitFor(queryContext, "{", "the query answers");
    check(strcmp(last(queryContext), "{\"media\":false,\"capture\":false,\"form\":false}") == 0,
          "a region that plays nothing, captures nothing and holds no form answers false", last(queryContext));

    // The box query measures the elements of a selector.
    check(main_sp_document_load(region, "soksak://demo/messages.html"), "the page of messages loads again", NULL);
    eventWait("the page of messages loads again", loadEnded, "soksak://demo/messages.html");
    forget(boxContext);
    documentBoxes(region, "#box", "[\"color\",\"width\"]", boxContext);
    waitFor(boxContext, "{", "the box query answers");
    char *boxes = member(last(boxContext), "boxes");
    check(strcmp(boxes, "[{\"x\":5,\"y\":6,\"width\":40,\"height\":30,\"style\":{\"color\":\"rgb(1, 2, 3)\",\"width\":\"40px\"}}]") == 0,
          "the box query measures the border box and the computed style", last(boxContext));
    g_free(boxes);
    check(strstr(last(boxContext), "\"total\":1") && strstr(last(boxContext), "\"truncated\":false"),
          "the box query counts its matches", last(boxContext));
    static const char *const refusals[][3] = {
        {"", "[]", "{\"error\":\"selector must not be empty\"}"},
        {"[", "[]", "{\"error\":\"invalid selector [:"},
        {"#box", "[\"--x\"]", "{\"error\":\"unknown style property --x\"}"},
        {"#box", "[1]", "{\"error\":\"property must be a string\"}"},
    };
    for (size_t index = 0; index < G_N_ELEMENTS(refusals); index++) {
        forget(boxContext);
        documentBoxes(region, refusals[index][0], refusals[index][1], boxContext);
        waitFor(boxContext, "{", "the box query answers its refusal");
        check(g_str_has_prefix(last(boxContext), refusals[index][2]), refusals[index][2], last(boxContext));
    }

    // A press of the left button on the region is an event of the region, and the link under the pointer is in the state.
    GdkEvent *press = gdk_event_new(GDK_BUTTON_PRESS);
    press->button.button = 1;
    press->button.window = g_object_ref(gtk_widget_get_window(GTK_WIDGET(region)));
    // WebKitGTK reads the source of the device of a button event, as the X server gives it to GDK.
    gdk_event_set_device(press, gdk_seat_get_pointer(gdk_display_get_default_seat(gtk_widget_get_display(GTK_WIDGET(region)))));
    gboolean handled = FALSE;
    g_signal_emit_by_name(region, "button-press-event", press, &handled);
    gdk_event_free(press);
    check(strcmp(last(eventContext), "{\"type\":\"click\"}") == 0, "a press of the left button is a click event", last(eventContext));
    evaluate(region, "document.getElementById('link').dispatchEvent(new MouseEvent('mouseover', { bubbles: true }))");
    waitFor(changedContext, "\"link\":\"soksak://demo/second.html\"", "the state names the link under the pointer");

    // The host posts to no document of an address that is not a plugin address of the region's plugin.
    check(main_sp_document_load(region, "about:blank"), "a blank document loads", NULL);
    eventWait("a blank document loads", loadEnded, "about:blank");
    check(!main_sp_document_post(region, "{\"echo\":\"x\"}"), "a post to a document of no plugin address is refused", NULL);

    main_sp_document_close(region);
    documentQuery(region, queryContext);
    check(strcmp(last(queryContext), "{\"error\":\"the document region is closed\"}") == 0, "a closed region answers an error",
          last(queryContext));
    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store ends", stored, storeEnd);
    mainWindowEnd();
    soup_server_disconnect(server);
    g_object_unref(server);
    removeTree(root);
    return failures ? 1 : 0;
}
