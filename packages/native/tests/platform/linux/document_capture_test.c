// The capture of a document region of Linux (docs/spec/native-surfaces.md#region-capture). A plugin folder serves a document 1000
// pixels tall, red in its top half and blue in its bottom half, which scrolls itself to 300 pixels. The check requires that a still
// writes a PNG of the region rectangle at device pixels, that a scroll writes a PNG of the whole document with the width of the
// region and restores the scroll position, that a second capture waits for the first, that a sequence follows the refresh rate of
// the monitor of the window, and that a region with no document, a hidden region, an unknown mode and a closed region each reply
// with their error text without a file.
#define _GNU_SOURCE
#include "document_view.h"
#include "host_api_document.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "host_callbacks.h"
#include "webview_geometry.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <cairo.h>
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

// The replies of the captures in the order of their arrival, by the context of their call.
static char *replies[8];
static void documentCaptured(uintptr_t context, char *value) {
    if (context >= G_N_ELEMENTS(replies) || replies[context]) {
        fprintf(stderr, "FAIL: capture %lu replied twice or out of range: %s\n", (unsigned long)context, value);
        failures++;
        return;
    }
    replies[context] = g_strdup(value);
}

static bool replied(void *context) { return replies[(uintptr_t)context] != NULL; }

// Captures the region with options into path under the context and returns the reply, which the caller releases with g_free.
static char *capture(void *region, const char *options, const char *path, uintptr_t context, const char *step) {
    documentCapture(region, options, path, context);
    eventWait(step, replied, (void *)context);
    char *reply = replies[context];
    replies[context] = NULL;
    return reply;
}

// The string member of a JSON object text, or "" when it has none; the caller releases it with g_free.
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

// Checks that reply is the error text error and that path holds no file.
static void refused(char *reply, const char *error, const char *path, const char *name) {
    char *text = member(reply, "error");
    check(strcmp(text, error) == 0 && !g_file_test(path, G_FILE_TEST_EXISTS), name, reply);
    g_free(text);
    g_free(reply);
}

// The red, green and blue of the pixel at x, y of an image surface.
static void pixel(cairo_surface_t *image, int x, int y, int rgb[3]) {
    const unsigned char *row = cairo_image_surface_get_data(image) + (size_t)y * (size_t)cairo_image_surface_get_stride(image);
    uint32_t value = ((const uint32_t *)row)[x];
    rgb[0] = (int)((value >> 16) & 0xff);
    rgb[1] = (int)((value >> 8) & 0xff);
    rgb[2] = (int)(value & 0xff);
}

static bool isColor(cairo_surface_t *image, int x, int y, int red, int blue) {
    int rgb[3];
    pixel(image, x, y, rgb);
    return abs(rgb[0] - red) < 26 && rgb[1] < 26 && abs(rgb[2] - blue) < 26;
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

// Runs the body of a function in the page and returns its result as text; the caller releases it with g_free.
static char *run(WebKitWebView *view, const char *body) {
    call result = {false, NULL};
    webkit_web_view_call_async_javascript_function(view, body, -1, NULL, NULL, NULL, NULL, called, &result);
    eventWait(body, callDone, &result);
    return result.text;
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

static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
}
static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    sp_host_callbacks callbacks = {
#define FIELD(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(FIELD)
#undef FIELD
    };
    callbacks.document_changed = documentChanged;
    callbacks.document_captured = documentCaptured;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callbacks are not installed: %s\n", installed);
        return 1;
    }

    char *root = g_dir_make_tmp("document-capture-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    char *folder = g_build_filename(root, "plugin", NULL);
    g_mkdir(folder, 0700);
    writeFile(folder, "tall.html",
        "<!doctype html><title>Tall</title><style>html,body{margin:0;overflow-x:hidden}div{height:500px}</style>"
        "<div style='background:rgb(255,0,0)'></div><div style='background:rgb(0,0,255)'></div>"
        "<script>scrollTo(0, 300);</script>");

    mainWindow window = mainWindowCreate(0, 0, 500, 400, "<!doctype html><html><body style='margin:0'></body></html>");
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    free(failure);
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    void *surface = main_sp_surface_create((uintptr_t)window.window);
    main_webviewSetFrame(surface, 0, 0, 500, 400);
    main_webviewSetSurfaceHidden(surface, false);

    WebKitWebView *region = documentCreate(surface, store, folder, "demo", "label", NULL, false, 1);
    check(region != NULL, "a region is created", main_sp_document_last_error());
    main_sp_document_place(region, 0, 0, 0, 0, true);

    // A region that has loaded no document replies with its error and writes no file.
    char *emptyPath = g_build_filename(root, "empty.png", NULL);
    refused(capture(region, "{\"mode\":\"still\"}", emptyPath, 0, "the capture of a region without a document replies"),
        "document region has no document", emptyPath, "a region without a document replies with its error and writes no file");

    check(main_sp_document_load(region, "soksak://demo/tall.html"), "the tall page loads", NULL);
    eventWait("the tall page loads", loadEnded, "soksak://demo/tall.html");
    int scale = gtk_widget_get_scale_factor(GTK_WIDGET(region));
    int width = gtk_widget_get_allocated_width(GTK_WIDGET(region)), height = gtk_widget_get_allocated_height(GTK_WIDGET(region));
    char *size = g_strdup_printf("%dx%d at scale %d", width, height, scale);
    check(width == 500 && height == 400, "the region takes the surface", size);

    // A still writes a PNG of the region rectangle at device pixels, which shows the viewport at the scroll position of the page.
    char *stillPath = g_build_filename(root, "still.png", NULL);
    char *reply = capture(region, "{\"mode\":\"still\"}", stillPath, 1, "the still replies");
    char *path = member(reply, "path");
    check(strcmp(path, stillPath) == 0, "the still replies with the path it wrote", reply);
    cairo_surface_t *image = cairo_image_surface_create_from_png(stillPath);
    bool read = cairo_surface_status(image) == CAIRO_STATUS_SUCCESS;
    check(read, "the still is a PNG image", cairo_status_to_string(cairo_surface_status(image)));
    if (read) {
        char *found = g_strdup_printf("%dx%d, expected %s", cairo_image_surface_get_width(image),
            cairo_image_surface_get_height(image), size);
        check(cairo_image_surface_get_width(image) == width * scale && cairo_image_surface_get_height(image) == height * scale,
            "the still has the region rectangle at device pixels", found);
        g_free(found);
        check(isColor(image, 10, 10, 255, 0) && isColor(image, 10, height * scale - 10, 0, 255),
            "the still shows the viewport at the scroll position of the page", NULL);
    }
    cairo_surface_destroy(image);
    g_free(path);
    g_free(reply);

    // A scroll writes a PNG of the whole document with the width of the region and restores the scroll position.
    char *scrollPath = g_build_filename(root, "scroll.png", NULL);
    reply = capture(region, "{\"mode\":\"scroll\"}", scrollPath, 2, "the scroll replies");
    path = member(reply, "path");
    check(strcmp(path, scrollPath) == 0, "the scroll replies with the path it wrote", reply);
    image = cairo_image_surface_create_from_png(scrollPath);
    read = cairo_surface_status(image) == CAIRO_STATUS_SUCCESS;
    check(read, "the scroll is a PNG image", cairo_status_to_string(cairo_surface_status(image)));
    if (read) {
        char *found = g_strdup_printf("%dx%d", cairo_image_surface_get_width(image), cairo_image_surface_get_height(image));
        check(cairo_image_surface_get_width(image) == width * scale && cairo_image_surface_get_height(image) == 1000 * scale,
            "the scroll has the width of the region and the height of the document", found);
        g_free(found);
        check(isColor(image, 10, 10, 255, 0), "the top of the scroll image is the top of the document", NULL);
        check(isColor(image, 10, 490 * scale, 255, 0) && isColor(image, 10, 510 * scale, 0, 255),
            "the steps of the scroll image meet at the middle of the document", NULL);
        check(isColor(image, 10, 1000 * scale - 10, 0, 255), "the bottom of the scroll image is the bottom of the document", NULL);
    }
    cairo_surface_destroy(image);
    g_free(path);
    g_free(reply);
    char *position = run(region, "return String(window.scrollY);");
    check(strcmp(position, "300") == 0, "the scroll restores the scroll position of the page", position);
    g_free(position);

    // A second capture that starts while the first one runs waits for it, and each replies once with its own file.
    char *firstPath = g_build_filename(root, "first.png", NULL), *secondPath = g_build_filename(root, "second.png", NULL);
    documentCapture(region, "{\"mode\":\"scroll\"}", firstPath, 3);
    documentCapture(region, "{\"mode\":\"still\"}", secondPath, 4);
    check(!replies[3] && !replies[4], "the captures reply after their calls return", NULL);
    eventWait("the first capture replies", replied, (void *)3);
    eventWait("the second capture replies", replied, (void *)4);
    char *first = member(replies[3], "path"), *second = member(replies[4], "path");
    check(strcmp(first, firstPath) == 0 && strcmp(second, secondPath) == 0, "both captures reply with their own file", replies[4]);
    g_free(first);
    g_free(second);
    g_clear_pointer(&replies[3], g_free);
    g_clear_pointer(&replies[4], g_free);

    // A sequence takes its minimum interval from the refresh rate of the monitor of the window; a monitor that reports none, as
    // the screen of Xvfb, refuses every sequence.
    GdkWindow *gdkWindow = gtk_widget_get_window(GTK_WIDGET(region));
    GdkMonitor *monitor = gdk_display_get_monitor_at_window(gdk_window_get_display(gdkWindow), gdkWindow);
    int millihertz = monitor ? gdk_monitor_get_refresh_rate(monitor) : 0;
    char *sequencePath = g_build_filename(root, "sequence.png", NULL);
    char *firstFrame = g_build_filename(root, "sequence-1.png", NULL);
    if (millihertz <= 0) {
        refused(capture(region, "{\"mode\":\"sequence\",\"every\":100,\"count\":3}", sequencePath, 5, "the sequence replies"),
            "the window's screen reports no refresh rate, so a sequence has no minimum interval", firstFrame,
            "a monitor without a refresh rate refuses the sequence");
    } else {
        reply = capture(region, "{\"mode\":\"sequence\",\"every\":100,\"count\":3}", sequencePath, 5, "the sequence replies");
        char *count = member(reply, "count");
        check(strcmp(count, "3") == 0 && g_file_test(firstFrame, G_FILE_TEST_EXISTS), "the sequence writes its three frames", reply);
        g_free(count);
        g_free(reply);
        char *fast = g_strdup_printf("sequence every 1 ms is below one display frame of %.3f ms", 1000000.0 / millihertz);
        char *fastPath = g_build_filename(root, "fast.png", NULL);
        refused(capture(region, "{\"mode\":\"sequence\",\"every\":1,\"count\":3}", fastPath, 5, "the fast sequence replies"), fast,
            fastPath, "a sequence faster than one display frame is refused");
        g_free(fast);
        g_free(fastPath);
    }

    // An unknown mode and a hidden region reply with their errors and write no file.
    char *otherPath = g_build_filename(root, "other.png", NULL);
    refused(capture(region, "{\"mode\":\"video\"}", otherPath, 6, "the unknown mode replies"),
        "document capture mode video is not implemented by the linux host", otherPath, "an unknown mode is refused");
    main_sp_document_place(region, 0, 0, 0, 0, false);
    refused(capture(region, "{\"mode\":\"still\"}", otherPath, 6, "the capture of a hidden region replies"),
        "document region is not shown", otherPath, "a hidden region replies with its error and writes no file");

    // A closed region replies with its error.
    main_sp_document_close(region);
    refused(capture(region, "{\"mode\":\"still\"}", otherPath, 7, "the capture of a closed region replies"),
        "the document region is closed", otherPath, "a closed region replies with its error and writes no file");

    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store ends", stored, storeEnd);
    mainWindowEnd();
    removeTree(root);
    g_free(emptyPath);
    g_free(stillPath);
    g_free(scrollPath);
    g_free(firstPath);
    g_free(secondPath);
    g_free(sequencePath);
    g_free(firstFrame);
    g_free(otherPath);
    g_free(size);
    g_free(store);
    g_free(folder);
    g_free(root);
    g_free(lastState);
    return failures ? 1 : 0;
}
