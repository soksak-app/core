// The document regions of Linux (docs/spec/native-surfaces.md#document-regions): a region is a web view of its own web context
// in the native plane of a surface host, whose website data manager keeps its site data in the directory of its store; a failed
// creation states its cause; the region serves the files of its plugin at soksak://<plugin>/<path> and refuses a file of another
// owner, a path with a dot segment and a missing file with an error record; it loads http, https, file and soksak addresses only,
// reports its state, follows the session history, takes its insets in the plane, hides, zooms its page, follows the appearance,
// blurs its page while a dialog is open and ends with its close and with the end of its surface host, which closes its view too;
// the end of its store reports after the WebKit network process of the store exited.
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

#include <errno.h>
#include <glib/gstdio.h>
#include <json-glib/json-glib.h>
#include <math.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/pidfd.h>
#include <unistd.h>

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

static const unsigned long page = 0xffffff;
static const unsigned long green = 0x00ff00;

// The last state that the region of the context 7 reported, and the number of its reports.
static JsonObject *state;
static int reports;

static void documentChanged(uintptr_t context, char *text) {
    if (context != 7) {
        fprintf(stderr, "FAIL: a state names the context %lu\n", (unsigned long)context);
        exit(1);
    }
    JsonParser *parser = json_parser_new();
    if (!json_parser_load_from_data(parser, text, -1, NULL) || !JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser))) {
        fprintf(stderr, "FAIL: the state is no JSON object: %s\n", text);
        exit(1);
    }
    if (state) json_object_unref(state);
    state = json_object_ref(json_node_get_object(json_parser_get_root(parser)));
    g_object_unref(parser);
    reports++;
}

static const char *stateURL(void) { return state ? json_object_get_string_member(state, "url") : ""; }
static bool stateLoading(void) { return state && json_object_get_boolean_member(state, "loading"); }

static bool loadedURL(void *url) { return state && !stateLoading() && strcmp(stateURL(), url) == 0; }

static bool titled(void *title) { return state && strcmp(json_object_get_string_member(state, "title"), title) == 0; }

// Whether the last load ended with an error that names url.
static bool failed(void *url) {
    if (!state || stateLoading() || JSON_NODE_HOLDS_NULL(json_object_get_member(state, "error"))) return false;
    return strstr(json_object_get_string_member(state, "error"), url) != NULL;
}

typedef struct {
    bool done;
    char *text;
} evaluation;

static void evaluated(GObject *source, GAsyncResult *result, gpointer data) {
    evaluation *call = data;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_evaluate_javascript_finish(WEBKIT_WEB_VIEW(source), result, &error);
    call->text = value ? jsc_value_to_string(value) : g_strdup(error->message);
    if (value) g_object_unref(value);
    g_clear_error(&error);
    call->done = true;
}

static bool evaluationDone(void *call) { return ((evaluation *)call)->done; }

// The text of the value of script in the page of view.
static char *evaluate(WebKitWebView *view, const char *script) {
    evaluation call = {false, NULL};
    webkit_web_view_evaluate_javascript(view, script, -1, NULL, NULL, NULL, evaluated, &call);
    eventWait(script, evaluationDone, &call);
    return call.text;
}

static void writeFile(const char *folder, const char *name, const char *text) {
    char *path = g_build_filename(folder, name, NULL);
    GError *error = NULL;
    if (!g_file_set_contents(path, text, -1, &error)) {
        fprintf(stderr, "FAIL: %s is not written: %s\n", path, error->message);
        exit(1);
    }
    g_free(path);
}

// Whether the pixel left of the edge of the halves is no longer pure red, as the blur draws it.
static bool edgeMixed(void *window) { return mainWindowPixel(window, 149, 100) != 0xff0000; }

// Removes the folder of the check and everything in it.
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

// The number of the marked objects that were finalized. GObject frees the data of an object in its finalization, and clears weak
// pointers and calls weak reference notifies in its dispose, which the destruction of a widget runs while references remain, so
// the free of the mark is the call that tells that no reference keeps the object.
static int finalized;
static void countFinalization(gpointer data) { (*(int *)data)++; }
static void markFinalization(gpointer object) {
    finalized = 0;
    g_object_set_data_full(G_OBJECT(object), "finalization", &finalized, countFinalization);
}

// The child process of the check that holds the file path open, or 0 when no child holds it. The WebKit network process of a store
// holds the cookie database of the store open while the store lives.
static pid_t childHolding(const char *path) {
    pid_t holder = 0;
    GDir *processes = g_dir_open("/proc", 0, NULL);
    for (const char *name; processes && !holder && (name = g_dir_read_name(processes));) {
        if (!g_ascii_isdigit(name[0])) continue;
        char *statPath = g_build_filename("/proc", name, "stat", NULL);
        char *stat = NULL;
        bool child = false;
        if (g_file_get_contents(statPath, &stat, NULL, NULL)) {
            const char *end = strrchr(stat, ')');
            int parent = 0;
            child = end && sscanf(end + 1, " %*c %d", &parent) == 1 && parent == getpid();
        }
        g_free(stat);
        g_free(statPath);
        if (!child) continue;
        char *fdPath = g_build_filename("/proc", name, "fd", NULL);
        GDir *descriptors = g_dir_open(fdPath, 0, NULL);
        for (const char *fd; descriptors && !holder && (fd = g_dir_read_name(descriptors));) {
            char *link = g_build_filename(fdPath, fd, NULL);
            char *target = g_file_read_link(link, NULL);
            if (target && strcmp(target, path) == 0) holder = atoi(name);
            g_free(target);
            g_free(link);
        }
        if (descriptors) g_dir_close(descriptors);
        g_free(fdPath);
    }
    if (processes) g_dir_close(processes);
    return holder;
}

// Whether the process has ended: it no longer exists, or the kernel reports its end on its process file descriptor while it waits
// for its parent.
static bool processEnded(pid_t pid) {
    int fd = pidfd_open(pid, 0);
    if (fd < 0) return errno == ESRCH;
    struct pollfd ready = {.fd = fd, .events = POLLIN};
    bool ended = poll(&ready, 1, 0) == 1;
    close(fd);
    return ended;
}

static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }
static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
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

    char *root = g_dir_make_tmp("document-region-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    char *folder = g_build_filename(root, "plugin", NULL);
    g_mkdir(folder, 0700);
    writeFile(folder, "index.html", "<!doctype html><html><body style='margin:0;background:#00ff00'></body></html>");
    writeFile(folder, "second.html", "<!doctype html><html><head><title>second</title></head><body style='margin:0'></body></html>");
    // Half red and half blue, so the blur of a dialog mixes the colours at their edge.
    writeFile(folder, "halves.html", "<!doctype html><html><body style='margin:0;height:100vh;"
                                     "background:linear-gradient(to right,#ff0000 50%,#0000ff 50%)'></body></html>");
    writeFile(root, "outside.html", "<!doctype html><html><body>outside</body></html>");

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body style='margin:0;background:#ffffff'></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    check(failure == NULL, "the main web view is registered", failure);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    mainWindowWaitPixel(window.window, 40, 50, page, "the page shows");
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(surface, 0, 0, 320, 240);
    main_webviewSetSurfaceHidden(surface, false);

    // A failed creation states its cause, and the next creation clears it.
    main_sp_document_fail_creation_for_test("the injected failure");
    check(documentCreate(surface, store, folder, "demo", "label", NULL, false, 7) == NULL &&
              strcmp(main_sp_document_last_error(), "the injected failure") == 0,
          "an injected failure fails the creation with its cause", main_sp_document_last_error());
    check(documentCreate(NULL, store, folder, "demo", "label", NULL, false, 7) == NULL &&
              strcmp(main_sp_document_last_error(), "the surface is missing") == 0,
          "a creation without a surface fails", main_sp_document_last_error());
    check(documentCreate(window.webview, store, folder, "demo", "label", NULL, false, 7) == NULL &&
              strcmp(main_sp_document_last_error(), "the surface has no native plane") == 0,
          "a creation in a view that is no surface host fails", main_sp_document_last_error());
    check(documentCreate(surface, store, folder, "demo", "label", NULL, true, 7) == NULL &&
              strcmp(main_sp_document_last_error(), "a document region does not share a process") == 0,
          "a region that shares a process fails", main_sp_document_last_error());
    check(documentCreate(surface, "relative/data", folder, "demo", "label", NULL, false, 7) == NULL &&
              strstr(main_sp_document_last_error(), "is not an absolute path") != NULL,
          "a relative store directory fails", main_sp_document_last_error());
    check(!g_file_test(store, G_FILE_TEST_EXISTS), "a failed creation makes no store directory", NULL);

    WebKitWebView *region = documentCreate(surface, store, folder, "demo", "label", NULL, false, 7);
    check(region != NULL && main_sp_document_last_error()[0] == '\0', "a region is created", main_sp_document_last_error());
    check(WEBKIT_IS_WEB_VIEW(region) && gtk_widget_get_parent(GTK_WIDGET(region)) == sp_surface_native_plane(surface),
          "the region is a web view in the native plane of its surface", NULL);
    check(g_file_test(store, G_FILE_TEST_IS_DIR), "the creation makes the store directory", NULL);
    WebKitWebContext *context = webkit_web_view_get_context(region);
    WebKitWebsiteDataManager *manager = webkit_web_context_get_website_data_manager(context);
    check(context != webkit_web_view_get_context(window.webview) && !webkit_website_data_manager_is_ephemeral(manager) &&
              g_str_has_prefix(webkit_website_data_manager_get_base_data_directory(manager), store),
          "the region has a web context of its own whose data manager keeps its data in the store", NULL);
    check(!gtk_widget_get_visible(GTK_WIDGET(region)), "a new region is hidden", NULL);

    // An address that is no web address is refused, and the region loads nothing.
    check(!main_sp_document_load(region, "javascript:alert(1)") && !main_sp_document_load(region, "ftp://example.com/") &&
              !main_sp_document_load(region, "not an address"),
          "a load of an address that is no web address is refused", NULL);
    check(reports == 0, "a refused load reports no state", NULL);

    main_sp_document_place(region, 10, 20, 30, 40, true);
    check(main_sp_document_load(region, "soksak://demo/index.html"), "a load of a plugin address runs", NULL);
    eventWait("the plugin page loads", loadedURL, "soksak://demo/index.html");
    check(json_object_get_int_member(state, "navigations") == 1, "the state counts the navigation once", NULL);
    mainWindowWaitPixel(window.window, 15, 25, green, "the region shows its page inside its insets");
    check(mainWindowPixel(window.window, 5, 25) == page && mainWindowPixel(window.window, 15, 15) == page &&
              mainWindowPixel(window.window, 295, 100) == page && mainWindowPixel(window.window, 100, 205) == page,
          "the region draws nothing outside its insets", NULL);
    GtkAllocation allocation;
    gtk_widget_get_allocation(GTK_WIDGET(region), &allocation);
    check(allocation.x == 10 && allocation.y == 20 && allocation.width == 280 && allocation.height == 180,
          "the region takes the rectangle of its insets in the plane", NULL);

    // The insets apply again when the frame of the surface changes.
    main_webviewSetFrame(surface, 0, 0, 300, 220);
    mainWindowWaitPixel(window.window, 265, 175, green, "the region follows the frame of its surface");
    mainWindowWaitPixel(window.window, 275, 100, page, "the region keeps its right inset in the smaller surface");
    main_webviewSetFrame(surface, 0, 0, 320, 240);

    main_sp_document_place(region, 10, 20, 30, 40, false);
    mainWindowWaitPixel(window.window, 15, 25, page, "a region placed as not visible hides");
    main_sp_document_place(region, 10, 20, 30, 40, true);
    mainWindowWaitPixel(window.window, 15, 25, green, "a region placed as visible shows again");

    // A refused page request is an error record with its address, and the load fails.
    testRecordsClear();
    check(main_sp_document_load(region, "soksak://demo/missing.html"), "a load of a missing plugin file runs", NULL);
    eventWait("the load of a missing file fails", failed, "soksak://demo/missing.html");
    check(testRecordFind("native.record.error", "text", "plugin file not found: soksak://demo/missing.html") != NULL,
          "a missing plugin file is an error record with its address", NULL);
    check(main_sp_document_load(region, "soksak://demo/../outside.html"), "a load of a dot segment runs", NULL);
    eventWait("the load of a dot segment fails", failed, "soksak://demo/outside.html");
    check(main_sp_document_load(region, "soksak://other/index.html"), "a load of another owner runs", NULL);
    eventWait("the load of another owner fails", failed, "soksak://other/index.html");
    check(testRecordFind("native.record.error", "text", "plugin file not found: soksak://other/index.html") != NULL,
          "a file of another owner is not found", NULL);

    // The session history, and going back, forward and to an entry.
    check(main_sp_document_load(region, "soksak://demo/second.html"), "a second page loads", NULL);
    eventWait("the second page loads", loadedURL, "soksak://demo/second.html");
    eventWait("the state holds the title", titled, "second");
    check(json_object_get_boolean_member(state, "canGoBack") && !json_object_get_boolean_member(state, "canGoForward"),
          "the state can go back and not forward", NULL);
    JsonObject *history = json_object_get_object_member(state, "history");
    JsonArray *entries = json_object_get_array_member(history, "entries");
    guint count = json_array_get_length(entries);
    check(count >= 2 && json_object_get_int_member(history, "index") == (gint64)count - 1 &&
              strcmp(json_object_get_string_member(json_array_get_object_element(entries, count - 1), "url"),
                  "soksak://demo/second.html") == 0,
          "the history ends with the current entry", NULL);
    check(main_sp_document_go(region, 0, 0), "going back runs", NULL);
    eventWait("going back loads the first page", loadedURL, "soksak://demo/index.html");
    check(json_object_get_boolean_member(state, "canGoForward"), "after going back the state can go forward", NULL);
    check(!main_sp_document_go(region, 4, 0) && !main_sp_document_go(region, 4, 50) && !main_sp_document_go(region, 9, 0),
          "an entry offset of 0, outside the history or an unknown action does not run", NULL);
    check(main_sp_document_go(region, 4, 1), "going to the next entry runs", NULL);
    eventWait("going to the next entry loads the second page", loadedURL, "soksak://demo/second.html");
    check(main_sp_document_go(region, 2, 0), "a reload runs", NULL);
    eventWait("the reload loads the second page", loadedURL, "soksak://demo/second.html");
    check(main_sp_document_go(region, 3, 0), "a stop runs", NULL);

    // The zoom of the page is the text scale.
    check(!main_sp_document_zoom(region, 0) && !main_sp_document_zoom(region, NAN), "a zoom that is not positive is refused", NULL);
    check(main_sp_document_zoom(region, 2), "a zoom of 2 is applied", NULL);
    char *width = evaluate(region, "String(innerWidth)");
    check(strcmp(width, "140") == 0, "the page of a zoom of 2 lays out half of the width in CSS pixels", width);
    g_free(width);
    main_sp_document_zoom(region, 1);

    // The appearance of the document follows the appearance that the host sets.
    main_sp_document_appearance(region, true);
    char *dark = evaluate(region, "String(matchMedia('(prefers-color-scheme: dark)').matches)");
    check(strcmp(dark, "true") == 0, "a dark appearance makes the document prefer the dark scheme", dark);
    g_free(dark);
    main_sp_document_appearance(region, false);
    char *light = evaluate(region, "String(matchMedia('(prefers-color-scheme: dark)').matches)");
    check(strcmp(light, "false") == 0, "a light appearance makes the document prefer the light scheme", light);
    g_free(light);

    // The blur of a dialog mixes the colours at the edge of the halves and leaves the middle of each half.
    check(main_sp_document_load(region, "soksak://demo/halves.html"), "the page of halves loads", NULL);
    eventWait("the page of halves loads", loadedURL, "soksak://demo/halves.html");
    mainWindowWaitPixel(window.window, 149, 100, 0xff0000, "the left half shows red");
    mainWindowWaitPixel(window.window, 151, 100, 0x0000ff, "the right half shows blue");
    main_sp_document_background(region, true);
    eventWait("the blur mixes the edge", edgeMixed, window.window);
    unsigned long left = mainWindowPixel(window.window, 149, 100), right = mainWindowPixel(window.window, 151, 100);
    check(left != 0xff0000 && right != 0x0000ff && (left & 0xff) != 0 && (right >> 16) != 0, "the blur mixes the colours at the edge",
          NULL);
    check(mainWindowPixel(window.window, 60, 100) == 0xff0000, "the blur keeps the middle of a half", NULL);
    main_sp_document_background(region, false);
    mainWindowWaitPixel(window.window, 149, 100, 0xff0000, "the end of the blur shows the edge again");

    // The close removes the region and reports no state after it.
    markFinalization(region);
    int before = reports;
    main_sp_document_close(region);
    check(finalized == 1, "the close releases the web view of the region", NULL);
    mainWindowWaitPixel(window.window, 15, 25, page, "the closed region draws nothing");
    check(reports == before, "a closed region reports no state", NULL);

    // The store ends after the WebKit network process of its web context ended, which holds its cookie database, so nothing writes
    // into its directory afterward. A store that is ending counts as open, refuses a second end and creates no document.
    char *resolvedStore = realpath(store, NULL);
    char *cookies = g_build_filename(resolvedStore ? resolvedStore : store, "cookies.sqlite", NULL);
    free(resolvedStore);
    pid_t network = childHolding(cookies);
    check(network > 0, "a WebKit network process holds the cookie database of the store", cookies);
    markFinalization(context);
    sp_document_store_close(store, storeClosed, NULL);
    check(storeEnd[0] == '\0' && sp_document_store_is_open(store), "a store that is ending counts as open", storeEnd);
    sp_document_store_close(store, storeClosed, NULL);
    check(strcmp(storeEnd, "the store of the directory is already ending") == 0, "a store that is ending refuses a second end",
          storeEnd);
    storeEnd[0] = '\0';
    check(documentCreate(surface, store, folder, "demo", "label", NULL, false, 7) == NULL &&
              strstr(main_sp_document_last_error(), "is ending") != NULL,
          "a store that is ending creates no document", main_sp_document_last_error());
    eventWait("the store ends", stored, storeEnd);
    check(strcmp(storeEnd, "closed") == 0 && finalized == 1, "the store of the directory ends and releases its web context",
          storeEnd);
    check(network > 0 && processEnded(network), "the WebKit network process of the store ended before the store end", cookies);
    g_free(cookies);
    storeEnd[0] = '\0';
    sp_document_store_close(store, storeClosed, NULL);
    check(strstr(storeEnd, "no data store of the directory") != NULL, "a directory without a store is refused", storeEnd);

    // The end of a surface host closes the documents that it holds, a region of its plane and its view, as their close does, so no
    // record of an open document keeps a web view of a host that ended. The check holds a reference to each web view, so it reads
    // their records after the end; GObject notifies a weak pointer at the dispose, so a mark of the data of each web view tells its
    // finalization.
    char *hostStore = g_build_filename(root, "host-data", NULL);
    void *ending = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetSurfaceHidden(ending, false);
    void *held = documentCreate(ending, hostStore, folder, "demo", "label", NULL, false, 7);
    void *heldView = documentCreate(ending, hostStore, folder, "demo", "label", "", false, 7);
    check(held && heldView, "the region and the view of the ending surface are created", main_sp_document_last_error());
    finalized = 0;
    g_object_set_data_full(g_object_ref(held), "finalization", &finalized, countFinalization);
    g_object_set_data_full(g_object_ref(heldView), "finalization", &finalized, countFinalization);
    main_sp_surface_close(ending);
    // A put without an id buffer reaches no web view: it names a closed document or refuses the missing buffer of an open one.
    char *refusal = sp_document_binary_put(held, "a", 1, "text/plain", NULL);
    check(refusal && strcmp(refusal, "the document region is closed") == 0, "the end of a surface host closes the region of its plane",
          refusal);
    free(refusal);
    refusal = sp_document_binary_put(heldView, "a", 1, "text/plain", NULL);
    check(refusal && strcmp(refusal, "the document region is closed") == 0, "the end of a surface host closes its view", refusal);
    free(refusal);
    // A close of a document after the end of its surface host names a closed region, so the library refuses it with an error
    // record (docs/spec/host-contract.md#contract-cases).
    testRecordsClear();
    main_sp_document_close(held);
    const test_record *closeRefusal = testRecordFind("native.record.error", "text", "the close names no open document region");
    const char *closeWhere = closeRefusal ? testRecordString(closeRefusal, "where") : NULL;
    check(closeWhere && strcmp(closeWhere, "document view") == 0,
          "a close of a document after the end of its surface host is refused with an error record", NULL);
    g_object_unref(held);
    g_object_unref(heldView);
    check(finalized == 2, "the end of a surface host releases the web views of its documents", NULL);
    storeEnd[0] = '\0';
    sp_document_store_close(hostStore, storeClosed, NULL);
    eventWait("the store of the ended host ends", stored, storeEnd);
    check(strcmp(storeEnd, "closed") == 0, "the store of the documents of an ended surface host ends", storeEnd);
    g_free(hostStore);

    mainWindowEnd();
    removeTree(root);
    return failures ? 1 : 0;
}
