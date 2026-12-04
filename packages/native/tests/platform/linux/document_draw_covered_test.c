// The covered drawing of the document regions of a Linux window (main_sp_document_draw_covered of
// host_api_document_draw_covered.h, docs/spec/native-surfaces.md#document-regions). A second window covers the window of a region.
// The check requires that the covered drawing of the window starts and ends, that the document of the region, and that of a region
// created while the state is on, is visible and runs its animation frames while the window is covered, and that a handle that names
// no window is refused. WebKitGTK shows the document of a covered window in every state, so the end of the state leaves the
// document visible.
#define _GNU_SOURCE
#include "document_view.h"
#include "host_api_document.h"
#include "host_api_document_draw_covered.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "host_callbacks.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <glib/gstdio.h>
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

// The state of each region by the context of its creation.
static char *states[3];
static void documentChanged(uintptr_t context, char *state) {
    if (context >= G_N_ELEMENTS(states)) return;
    g_free(states[context]);
    states[context] = g_strdup(state);
}

typedef struct {
    uintptr_t context;
    const char *url;
} loadWait;

static bool loadEnded(void *data) {
    loadWait *wait = data;
    const char *state = states[wait->context];
    char *address = g_strdup_printf("{\"url\":\"%s\"", wait->url);
    bool ended = state && g_str_has_prefix(state, address) && strstr(state, "\"loading\":false");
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
    run->text = error ? g_strdup_printf("script error: %s", error->message) : jsc_value_to_string(value);
    if (value) g_object_unref(value);
    g_clear_error(&error);
    run->done = true;
}

static bool callDone(void *run) { return ((call *)run)->done; }

// The visibility of the document after two animation frames of the page: a hidden document runs no animation frame, so the
// answer of a hidden document does not come and the limit of the case ends the check.
static char *renderedVisibility(WebKitWebView *view) {
    call result = {false, NULL};
    webkit_web_view_call_async_javascript_function(view,
        "await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));"
        "return document.visibilityState;",
        -1, NULL, NULL, NULL, NULL, called, &result);
    eventWait("two animation frames of the region", callDone, &result);
    return result.text;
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

static bool covered(void *window) { return !main_sp_window_on_screen((uintptr_t)window); }

// Creates a region in surface that shows the page and waits for its load.
static WebKitWebView *showRegion(void *surface, const char *store, const char *folder, uintptr_t context) {
    WebKitWebView *region = documentCreate(surface, store, folder, "demo", "label", NULL, false, context);
    check(region != NULL, "a region is created", main_sp_document_last_error());
    main_sp_document_place(region, 0, 0, 0, 0, true);
    check(main_sp_document_load(region, "soksak://demo/page.html"), "the page loads", NULL);
    loadWait wait = {context, "soksak://demo/page.html"};
    eventWait("the page loads", loadEnded, &wait);
    return region;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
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

    char *root = g_dir_make_tmp("document-draw-covered-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    char *folder = g_build_filename(root, "plugin", NULL);
    g_mkdir(folder, 0700);
    char *page = g_build_filename(folder, "page.html", NULL);
    if (!g_file_set_contents(page, "<!doctype html><style>html,body{margin:0;height:100%;background:rgb(0,255,0)}</style>", -1, NULL)) {
        fprintf(stderr, "FAIL: %s is not written\n", page);
        return 1;
    }

    mainWindow window = mainWindowCreate(0, 0, 300, 200, "<!doctype html><html><body style='margin:0'></body></html>");
    free(nativeWindowSetMainWebview((uintptr_t)window.window));
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(surface, 0, 0, 300, 150);
    main_webviewSetSurfaceHidden(surface, false);
    WebKitWebView *first = showRegion(surface, store, folder, 1);

    mainWindow cover = mainWindowCreate(0, 0, 300, 200, "<!doctype html><html><body></body></html>");
    gtk_widget_show(GTK_WIDGET(cover.window));
    mainWindowWaitLoaded(cover);
    eventWait("the second window covers the first", covered, window.window);

    check(main_sp_document_draw_covered((uintptr_t)window.window, true), "the covered window draws its document regions", NULL);
    char *visibility = renderedVisibility(first);
    check(strcmp(visibility, "visible") == 0, "the region of the covered window is visible and runs its animation frames",
        visibility);
    g_free(visibility);

    void *later = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(later, 0, 150, 300, 50);
    main_webviewSetSurfaceHidden(later, false);
    WebKitWebView *second = showRegion(later, store, folder, 2);
    visibility = renderedVisibility(second);
    check(strcmp(visibility, "visible") == 0, "a region created while the state is on is visible and runs its animation frames",
        visibility);
    g_free(visibility);

    check(main_sp_document_draw_covered((uintptr_t)window.window, false), "the covered drawing of the window ends", NULL);
    visibility = renderedVisibility(first);
    check(strcmp(visibility, "visible") == 0, "WebKitGTK keeps the document of the covered window visible after the end",
        visibility);
    g_free(visibility);
    check(main_sp_document_draw_covered((uintptr_t)window.window, false), "a second end succeeds", NULL);

    check(!main_sp_document_draw_covered((uintptr_t)first, true), "a handle that names no window is refused", NULL);
    check(!main_sp_document_draw_covered(0, true), "a missing window is refused", NULL);

    main_sp_document_close(first);
    main_sp_document_close(second);
    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store ends", stored, storeEnd);
    mainWindowEnd();
    removeTree(root);
    g_free(page);
    g_free(store);
    g_free(folder);
    g_free(root);
    for (size_t index = 0; index < G_N_ELEMENTS(states); index++) g_free(states[index]);
    return failures ? 1 : 0;
}
