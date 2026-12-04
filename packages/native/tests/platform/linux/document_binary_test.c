// The binary store of a document region of Linux (docs/spec/native-surfaces.md#document-regions): the host puts and takes bytes
// in native code under ids that it mints, and a plugin document downloads the bytes of an id once from soksak://<plugin>/.binary/<id>
// with their content type and length. A plugin document uploads bytes to soksak://<plugin>/.binary, receives their id and length,
// and downloads the same bytes with the content type of the upload. A put or an upload of no bytes, of more than 16 MiB or past the
// 64 MiB of the store is refused. Each refused request answers its status with {error} and writes its reason to the log: an empty
// upload (400), an upload over a bound (413), another method (405), an id that is not stored (404), the origin of another plugin
// (403), a request that a page of another origin sends (403) and a load of the main document at the binary path (403). Closing the
// region refuses the native operations.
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

static char *lastState;
static void documentChanged(uintptr_t context, char *state) {
    (void)context;
    g_free(lastState);
    lastState = g_strdup(state);
}

static bool loadEnded(void *url) {
    char *address = g_strdup_printf("{\"url\":\"%s\"", (const char *)url);
    bool ended = lastState && g_str_has_prefix(lastState, address) && strstr(lastState, "\"loading\":false");
    g_free(address);
    return ended;
}

typedef struct {
    bool done;
    char *text;
} call;

static void called(GObject *source, GAsyncResult *result, gpointer data) {
    call *run = data;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(source), result, &error);
    run->text = error ? g_strdup_printf("script error: %s", error->message)
                      : jsc_value_is_string(value) ? jsc_value_to_string(value) : g_strdup("script result is not a string");
    if (value) g_object_unref(value);
    g_clear_error(&error);
    run->done = true;
}

static bool callDone(void *run) { return ((call *)run)->done; }

// Runs the body of an async function in the page and returns the string that it returns; the caller releases it with g_free.
static char *run(WebKitWebView *view, const char *body) {
    call result = {false, NULL};
    webkit_web_view_call_async_javascript_function(view, body, -1, NULL, NULL, NULL, NULL, called, &result);
    eventWait(body, callDone, &result);
    return result.text;
}

// A request of the page: the JSON text {status, type, length, body} of the response of fetch(address, options).
static char *request(WebKitWebView *view, const char *address, const char *options) {
    char *body = g_strdup_printf("const response = await fetch('%s', %s);"
                                 "return JSON.stringify({ status: response.status, type: response.headers.get('content-type'),"
                                 " length: response.headers.get('content-length'), body: await response.text() });",
        address, options);
    char *answer = run(view, body);
    g_free(body);
    return answer;
}

// The string or number member of a JSON object text as text, or "" when it has none; the caller releases it with g_free.
static char *member(const char *object, const char *name) {
    JsonParser *parser = json_parser_new();
    char *found = NULL;
    if (json_parser_load_from_data(parser, object, -1, NULL) && json_parser_get_root(parser) &&
        JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser))) {
        JsonObject *root = json_node_get_object(json_parser_get_root(parser));
        JsonNode *node = json_object_has_member(root, name) ? json_object_get_member(root, name) : NULL;
        if (node && JSON_NODE_HOLDS_VALUE(node) && json_node_get_value_type(node) == G_TYPE_STRING)
            found = g_strdup(json_node_get_string(node));
        else if (node) found = json_to_string(node, FALSE);
    }
    g_object_unref(parser);
    return found ? found : g_strdup("");
}

static bool isIdentifier(const char *text) {
    if (strlen(text) != 32) return false;
    for (const char *character = text; *character; character++)
        if (!g_ascii_isdigit(*character) && !(*character >= 'a' && *character <= 'f')) return false;
    return true;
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

// The page of another origin that a region of the plugin loads.
static void servePage(SoupServer *server, SoupServerMessage *message, const char *path, GHashTable *query, gpointer data) {
    (void)server;
    (void)path;
    (void)query;
    (void)data;
    static const char page[] = "<!doctype html><html><body>web</body></html>";
    soup_server_message_set_status(message, 200, NULL);
    soup_server_message_set_response(message, "text/html", SOUP_MEMORY_STATIC, page, sizeof page - 1);
}

// Checks that the request of a page of another origin was refused with the reason.
static void refusedSender(const char *reason, const char *name) {
    check(testRecordFind("native.record.error", "text", reason) != NULL, name, reason);
}

static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
}
static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }

static bool logged(void *text) { return testRecordFind("native.record.error", "text", text) != NULL; }

// Checks that the answer has the status and the error body, and that the reason is in the log.
static void refused(const char *answer, const char *status, const char *reason, const char *name) {
    char *code = member(answer, "status"), *type = member(answer, "type"), *body = member(answer, "body");
    char *error = member(body, "error");
    check(strcmp(code, status) == 0 && strcmp(type, "application/json") == 0 && strcmp(error, reason) == 0, name, answer);
    check(testRecordFind("native.record.error", "text", reason) != NULL, "the refusal is in the log", reason);
    g_free(code);
    g_free(type);
    g_free(body);
    g_free(error);
}

// Uploads length bytes of a pattern from the page with the content type expression type, or with none when type is NULL, downloads
// them by the id of the answer, and checks the answer {id, length}, the content type of the download and its bytes.
static void uploadChecked(WebKitWebView *view, int length, const char *type, const char *stored, const char *name) {
    char *headers = type ? g_strdup_printf("headers: { 'Content-Type': %s }, ", type) : g_strdup("");
    char *script = g_strdup_printf(
        "const bytes = new Uint8Array(%d); for (let index = 0; index < bytes.length; index++) bytes[index] = (index * 7) %% 251;"
        "const upload = await fetch('/.binary', { method: 'POST', %sbody: bytes }); const answer = await upload.json();"
        "const download = await fetch(`/.binary/${answer.id}`); const back = new Uint8Array(await download.arrayBuffer());"
        "const same = back.length === bytes.length && back.every((value, index) => value === bytes[index]);"
        "return JSON.stringify({ status: upload.status, id: answer.id ?? '', length: answer.length ?? -1,"
        " download: download.status, type: download.headers.get('content-type'), same });",
        length, headers);
    char *answer = run(view, script);
    char *status = member(answer, "status"), *id = member(answer, "id"), *size = member(answer, "length"),
         *download = member(answer, "download"), *downloaded = member(answer, "type"), *same = member(answer, "same");
    char *expected = g_strdup_printf("%d", length);
    check(strcmp(status, "200") == 0 && isIdentifier(id) && strcmp(size, expected) == 0 && strcmp(download, "200") == 0 &&
              strcmp(downloaded, stored) == 0 && strcmp(same, "true") == 0,
          name, answer);
    g_free(expected);
    g_free(status);
    g_free(id);
    g_free(size);
    g_free(download);
    g_free(downloaded);
    g_free(same);
    g_free(answer);
    g_free(script);
    g_free(headers);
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
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callbacks are not installed: %s\n", installed);
        return 1;
    }

    char *root = g_dir_make_tmp("document-binary-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    char *folder = g_build_filename(root, "plugin", NULL);
    g_mkdir(folder, 0700);
    writeFile(folder, "index.html", "<!doctype html><html><body>binary</body></html>");

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body style='margin:0'></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(surface, 0, 0, 320, 240);
    main_webviewSetSurfaceHidden(surface, false);

    WebKitWebView *region = documentCreate(surface, store, folder, "demo", "label", NULL, false, 7);
    check(region != NULL, "a region is created", main_sp_document_last_error());
    main_sp_document_place(region, 0, 0, 0, 0, true);
    check(main_sp_document_load(region, "soksak://demo/index.html"), "the plugin page loads", NULL);
    eventWait("the plugin page loads", loadEnded, "soksak://demo/index.html");
    testRecordsClear();

    // A native put mints an id, and the native take returns the bytes once.
    char put[33] = {0};
    char *putFailure = documentBinaryPut(region, "\1\2\3", 3, "application/octet-stream", put);
    check(!putFailure && isIdentifier(put), "a native put mints a 32-character hexadecimal id", putFailure);
    free(putFailure);
    void *bytes = NULL;
    size_t size = 0;
    const char *taken = documentBinaryTake(region, put, &bytes, &size);
    check(!taken && size == 3 && memcmp(bytes, "\1\2\3", 3) == 0, "the native take returns the bytes of the put", taken);
    free(bytes);
    bytes = NULL;
    taken = documentBinaryTake(region, put, &bytes, &size);
    check(taken && strcmp(taken, "the binary id is not stored") == 0, "a second take of the id fails", taken);

    // The page downloads the bytes of a put once, with the content type of the put and their length.
    putFailure = documentBinaryPut(region, "abc", 3, "text/plain", put);
    free(putFailure);
    char *address = g_strdup_printf("/.binary/%s", put);
    char *answer = request(region, address, "{}");
    char *status = member(answer, "status"), *body = member(answer, "body"), *type = member(answer, "type"),
         *length = member(answer, "length");
    check(strcmp(status, "200") == 0 && strcmp(body, "abc") == 0 && strcmp(type, "text/plain") == 0 && strcmp(length, "3") == 0,
          "the page downloads the bytes of a put with their content type and length", answer);
    g_free(status);
    g_free(body);
    g_free(type);
    g_free(length);
    g_free(answer);
    answer = request(region, address, "{}");
    char *reason = g_strdup_printf("binary id %s is not stored", put);
    refused(answer, "404", reason, "a second download of the id answers not found");
    g_free(reason);
    g_free(answer);
    answer = request(region, address, "{ method: 'POST', body: new Uint8Array([1]) }");
    reason = g_strdup_printf("soksak://demo/.binary/%s does not take POST", put);
    refused(answer, "405", reason, "a download path refuses another method");
    g_free(reason);
    g_free(answer);
    g_free(address);
    answer = request(region, "/.binary", "{}");
    refused(answer, "405", "soksak://demo/.binary does not take GET", "the upload path refuses another method");
    g_free(answer);

    // The page uploads a Uint8Array, as uploadBinary of the plugin API sends it, receives its id and length, and downloads the same
    // bytes once with the content type of the upload. An upload of 16 MiB is taken, and an upload without a content type keeps
    // application/octet-stream.
    uploadChecked(region, 16777216, "'image/png'", "image/png", "the page uploads 16 MiB and downloads the same bytes");
    uploadChecked(region, 3, NULL, "application/octet-stream", "an upload without a content type keeps application/octet-stream");
    answer = request(region, "/.binary", "{ method: 'POST', body: new Uint8Array(0) }");
    refused(answer, "400", "the upload holds no bytes", "an empty upload is refused");
    g_free(answer);
    answer = request(region, "/.binary", "{ method: 'POST', body: new Uint8Array(16777217) }");
    refused(answer, "413", "the upload is over the limit of 16777216 bytes", "an upload over 16 MiB is refused");
    g_free(answer);

    // The store holds 64 MiB: four puts of 16 MiB fill it, and a further byte is refused.
    char *large = g_malloc0(16777217);
    char ids[4][33];
    bool filled = true;
    for (int index = 0; index < 4; index++) {
        char *refusal = documentBinaryPut(region, large, 16777216, "application/octet-stream", ids[index]);
        if (refusal) filled = false;
        free(refusal);
    }
    check(filled, "four puts of 16 MiB fill the store", NULL);
    char spare[33];
    putFailure = documentBinaryPut(region, "x", 1, "text/plain", spare);
    check(putFailure && strcmp(putFailure, "the binary store of the page would hold 67108865 bytes, over the limit of 67108864 bytes") == 0,
          "a put over the bound of the store is refused", putFailure);
    free(putFailure);
    answer = request(region, "/.binary", "{ method: 'POST', body: new Uint8Array([1]) }");
    refused(answer, "413", "the binary store of the page would hold 67108865 bytes, over the limit of 67108864 bytes",
            "an upload over the bound of the store is refused");
    g_free(answer);
    for (int index = 0; index < 4; index++) {
        bytes = NULL;
        taken = documentBinaryTake(region, ids[index], &bytes, &size);
        if (taken || size != 16777216) filled = false;
        free(bytes);
    }
    check(filled, "the takes release the store", NULL);
    putFailure = documentBinaryPut(region, "", 0, "text/plain", spare);
    check(putFailure && strcmp(putFailure, "the put holds no bytes") == 0, "an empty put is refused", putFailure);
    free(putFailure);
    putFailure = documentBinaryPut(region, large, 16777217, "text/plain", spare);
    check(putFailure && strcmp(putFailure, "the put is over the limit of 16777216 bytes") == 0, "a put over 16 MiB is refused",
          putFailure);
    free(putFailure);
    g_free(large);

    // A request for the origin of another plugin is refused.
    const char *foreign = "soksak://other/.binary/00000000000000000000000000000000";
    char *image = g_strdup_printf("new Image().src = '%s'; return '';", foreign);
    g_free(run(region, image));
    g_free(image);
    char *foreignReason = g_strdup_printf("%s is not a binary path of plugin demo", foreign);
    eventWait("the request of another plugin is refused", logged, foreignReason);
    g_free(foreignReason);

    // The binary path refuses each request of a page of another origin in a region of the plugin with 403, before the method
    // and the body: a fetch, which sends the Origin of the page, an image, which sends no Origin and is judged by the main
    // document, an upload and a navigation of the main document to the path. The id of the put stays stored.
    SoupServer *server = soup_server_new(NULL, NULL);
    soup_server_add_handler(server, "/page.html", servePage, NULL, NULL);
    GError *listenError = NULL;
    if (!soup_server_listen_local(server, 0, SOUP_SERVER_LISTEN_IPV4_ONLY, &listenError)) {
        fprintf(stderr, "FAIL: the HTTP server does not listen: %s\n", listenError->message);
        return 1;
    }
    GSList *addresses = soup_server_get_uris(server);
    int port = g_uri_get_port(addresses->data);
    g_slist_free_full(addresses, (GDestroyNotify)g_uri_unref);
    char *webPage = g_strdup_printf("http://127.0.0.1:%d/page.html", port);
    WebKitWebView *web = documentCreate(surface, store, folder, "demo", "label", NULL, false, 8);
    check(web != NULL, "a region of the plugin for a page of another origin is created", main_sp_document_last_error());
    main_sp_document_place(web, 0, 0, 0, 0, true);
    check(main_sp_document_load(web, webPage), "the page of another origin loads", NULL);
    eventWait("the page of another origin loads", loadEnded, webPage);
    char webPut[33] = {0};
    putFailure = documentBinaryPut(web, "web", 3, "text/plain", webPut);
    check(!putFailure, "a native put into the region of the page of another origin", putFailure);
    free(putFailure);
    char *webAddress = g_strdup_printf("soksak://demo/.binary/%s", webPut);
    char *sender = g_strdup_printf("%s is sent by http://127.0.0.1:%d, not by a document of plugin demo", webAddress, port);
    testRecordsClear();
    char *script = g_strdup_printf("try { await fetch('%s'); return 'answered'; } catch (error) { return 'network error'; }",
        webAddress);
    answer = run(web, script);
    check(strcmp(answer, "network error") == 0, "the page of another origin reads no download", answer);
    refusedSender(sender, "a download that the page of another origin fetches is refused");
    g_free(answer);
    g_free(script);
    testRecordsClear();
    script = g_strdup_printf("await new Promise((settle) => { const image = new Image(); image.onload = image.onerror = settle;"
                             " image.src = '%s'; }); return '';", webAddress);
    g_free(run(web, script));
    g_free(script);
    refusedSender(sender, "a download that an image of the page of another origin loads is refused");
    g_free(sender);
    testRecordsClear();
    answer = run(web, "try { await fetch('soksak://demo/.binary', { method: 'POST', body: new Uint8Array([1, 2, 3]) });"
                      " return 'answered'; } catch (error) { return 'network error'; }");
    check(strcmp(answer, "network error") == 0, "the page of another origin reads no upload answer", answer);
    g_free(answer);
    sender = g_strdup_printf("soksak://demo/.binary is sent by http://127.0.0.1:%d, not by a document of plugin demo", port);
    refusedSender(sender, "an upload of the page of another origin is refused");
    g_free(sender);
    testRecordsClear();
    script = g_strdup_printf("location.href = '%s'; return '';", webAddress);
    g_free(run(web, script));
    g_free(script);
    eventWait("the navigation to the binary path ends", loadEnded, webAddress);
    sender = g_strdup_printf("%s is sent by http://127.0.0.1:%d, not by a document of plugin demo", webAddress, port);
    refusedSender(sender, "a navigation of the page of another origin to the binary path is refused");
    g_free(sender);
    // A load of the main document at the binary path names no sender document, so it is refused too.
    testRecordsClear();
    g_free(lastState);
    lastState = NULL;
    check(main_sp_document_load(web, webAddress), "the host loads the binary path as the main document", NULL);
    eventWait("the load of the binary path ends", loadEnded, webAddress);
    char *load = g_strdup_printf("%s is a load of the main document, not a request of a document of plugin demo", webAddress);
    refusedSender(load, "a load of the main document at the binary path is refused");
    g_free(load);
    bytes = NULL;
    taken = documentBinaryTake(web, webPut, &bytes, &size);
    check(!taken && size == 3 && memcmp(bytes, "web", 3) == 0, "the refused requests keep the id stored", taken);
    free(bytes);
    main_sp_document_close(web);
    g_free(webAddress);
    g_free(webPage);

    // Closing the region releases its ids, and the native operations of a closed region are refused.
    main_sp_document_close(region);
    taken = documentBinaryTake(region, put, &bytes, &size);
    check(taken && strcmp(taken, "the document region is closed") == 0, "a take of a closed region is refused", taken);
    putFailure = documentBinaryPut(region, "x", 1, "text/plain", spare);
    check(putFailure && strcmp(putFailure, "the document region is closed") == 0, "a put of a closed region is refused", putFailure);
    free(putFailure);

    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store ends", stored, storeEnd);
    mainWindowEnd();
    soup_server_disconnect(server);
    g_object_unref(server);
    removeTree(root);
    g_free(lastState);
    return failures ? 1 : 0;
}
