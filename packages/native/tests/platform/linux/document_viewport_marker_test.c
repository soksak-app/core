// The viewport marker of a document region of Linux (main_sp_document_viewport_marker of host_api_document_viewport_marker.h,
// docs/spec/native-surfaces.md#document-regions). A region that fills its window shows a green page. The check requires that the
// marker draws an opaque cyan border of 2 logical pixels inside the bounds of the web view of the region, above the page, and
// leaves the pixels inside the border and the allocation of the web view as they were; that a second start changes nothing; that
// the stop shows the page at the border again; and that missing outputs, a start without a region and a closed region are refused
// with their error texts, while a stop without a region succeeds.
#define _GNU_SOURCE
#include "document_view.h"
#include "host_api_document.h"
#include "host_api_document_viewport_marker.h"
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

// Calls the marker of document and returns whether it succeeded; *error holds its error text or NULL.
static bool marker(void *document, bool enabled, uint8_t rgb[3], double *width, char **error) {
    *error = NULL;
    return main_sp_document_viewport_marker(document, enabled, rgb, width, error);
}

// Calls the marker of document and checks that it fails with the error text expected.
static void refused(void *document, bool enabled, uint8_t rgb[3], double *width, const char *expected, const char *name) {
    char *error = NULL;
    bool succeeded = marker(document, enabled, rgb, width, &error);
    check(!succeeded && error && strcmp(error, expected) == 0, name, error ? error : "no error");
    free(error);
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

    char *root = g_dir_make_tmp("document-viewport-marker-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    char *folder = g_build_filename(root, "plugin", NULL);
    g_mkdir(folder, 0700);
    char *page = g_build_filename(folder, "green.html", NULL);
    if (!g_file_set_contents(page, "<!doctype html><style>html,body{margin:0;height:100%;background:rgb(0,255,0)}</style>", -1, NULL)) {
        fprintf(stderr, "FAIL: %s is not written\n", page);
        return 1;
    }

    mainWindow window = mainWindowCreate(0, 0, 300, 200, "<!doctype html><html><body style='margin:0'></body></html>");
    free(nativeWindowSetMainWebview((uintptr_t)window.window));
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(surface, 0, 0, 300, 200);
    main_webviewSetSurfaceHidden(surface, false);
    WebKitWebView *region = documentCreate(surface, store, folder, "demo", "label", NULL, false, 1);
    check(region != NULL, "a region is created", main_sp_document_last_error());
    main_sp_document_place(region, 0, 0, 0, 0, true);
    check(main_sp_document_load(region, "soksak://demo/green.html"), "the green page loads", NULL);
    eventWait("the green page loads", loadEnded, "soksak://demo/green.html");
    mainWindowWaitPixel(window.window, 1, 1, 0x00ff00, "the region shows the green page at its edge");
    GtkAllocation before;
    gtk_widget_get_allocation(GTK_WIDGET(region), &before);

    uint8_t rgb[3] = {0};
    double width = 0;
    char *error = NULL;
    check(marker(region, true, rgb, &width, &error) && error == NULL, "the marker starts on the region", error);
    check(rgb[0] == 0 && rgb[1] == 255 && rgb[2] == 255 && width == 2, "the marker states the cyan color and the width 2", NULL);
    mainWindowWaitPixel(window.window, 0, 0, 0x00ffff, "the marker draws cyan at the corner of the region");
    mainWindowWaitPixel(window.window, 1, 100, 0x00ffff, "the marker draws cyan at the left edge of the region");
    mainWindowWaitPixel(window.window, 298, 100, 0x00ffff, "the marker draws cyan at the right edge of the region");
    mainWindowWaitPixel(window.window, 150, 199, 0x00ffff, "the marker draws cyan at the bottom edge of the region");
    unsigned long inside = mainWindowPixel(window.window, 2, 100);
    char *found = g_strdup_printf("0x%06lx", inside);
    check(inside == 0x00ff00, "the pixel inside the border of 2 pixels shows the page", found);
    g_free(found);
    GtkAllocation marked;
    gtk_widget_get_allocation(GTK_WIDGET(region), &marked);
    check(marked.x == before.x && marked.y == before.y && marked.width == before.width && marked.height == before.height,
        "the marker keeps the allocation of the web view", NULL);
    check(marker(region, true, rgb, &width, &error) && error == NULL, "a second start succeeds", error);
    check(mainWindowPixel(window.window, 1, 100) == 0x00ffff, "a second start keeps the marker", NULL);

    check(marker(region, false, rgb, &width, &error) && error == NULL, "the marker stops", error);
    mainWindowWaitPixel(window.window, 1, 100, 0x00ff00, "the stop shows the page at the edge of the region again");
    check(marker(region, false, rgb, &width, &error) && error == NULL, "a second stop succeeds", error);

    refused(region, true, NULL, &width, "viewport marker metadata outputs are required",
        "a start without the color output is refused");
    check(marker(NULL, false, rgb, &width, &error) && error == NULL, "a stop without a region succeeds", error);
    refused(NULL, true, rgb, &width, "the document view is required to enable the viewport marker",
        "a start without a region is refused");
    check(marker(region, true, rgb, &width, &error), "the marker starts again before the close", error);
    main_sp_document_close(region);
    refused(region, true, rgb, &width, "the document view is closed", "a closed region is refused");

    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store ends", stored, storeEnd);
    mainWindowEnd();
    removeTree(root);
    g_free(page);
    g_free(store);
    g_free(folder);
    g_free(root);
    g_free(lastState);
    return failures ? 1 : 0;
}
