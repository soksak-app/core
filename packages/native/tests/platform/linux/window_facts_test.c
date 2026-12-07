// The window facts read the window from GTK and its place among the windows of the X server, and a window shows on the screen
// while a part of it is not covered (docs/spec/hosts.md#linux-state). A read that fails returns its reason through the host API,
// and a window destroyed between the two parts of a read has the order null. The facts mark the web view of a document region
// with document true and count it in documentWebviews, apart from the app DOM (docs/spec/native-surfaces.md), and report the blur
// of the dialog background of each web view in blurred. Each web view row names the web process of its page in process, which the web
// process extension reports, and pageProcess names the process of the main web view.
#define _GNU_SOURCE
#include "document_view.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "webview_input.h"
#include "window_facts.h"
#include "window_facts_linux.h"
#include "window_order.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <gdk/gdkx.h>
#include <glib/gstdio.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <xcb/xcb.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// A client of the X server in another process: on each byte that it reads from commands it maps one more window of 50 × 50 at (10, 10) and
// answers once the X server processed the map; it ends when the check closes its end of the pipe.
static void otherClient(int commands, int answers) {
    xcb_connection_t *connection = xcb_connect(NULL, NULL);
    if (xcb_connection_has_error(connection)) _exit(2);
    xcb_screen_t *screen = xcb_setup_roots_iterator(xcb_get_setup(connection)).data;
    char command;
    while (read(commands, &command, 1) == 1) {
        xcb_window_t window = xcb_generate_id(connection);
        uint32_t values[] = { screen->white_pixel };
        xcb_create_window(connection, XCB_COPY_FROM_PARENT, window, screen->root, 10, 10, 50, 50, 0,
            XCB_WINDOW_CLASS_INPUT_OUTPUT, screen->root_visual, XCB_CW_BACK_PIXEL, values);
        xcb_map_window(connection, window);
        free(xcb_get_input_focus_reply(connection, xcb_get_input_focus(connection), NULL));
        if (write(answers, "m", 1) != 1) _exit(2);
    }
    xcb_disconnect(connection);
    _exit(0);
}

static JsonObject *facts(GtkWindow *window, JsonParser *parser) {
    char *text = sp_window_facts(window, gtk_bin_get_child(GTK_BIN(window)));
    if (text == NULL || !json_parser_load_from_data(parser, text, -1, NULL)) {
        fprintf(stderr, "FAIL: the window facts are no JSON object: %s\n", text ? text : "(null)");
        exit(1);
    }
    sp_facts_free(text);
    return json_node_get_object(json_parser_get_root(parser));
}

static bool orderIs(JsonObject *object, long index, long count, bool otherInFront) {
    JsonNode *node = json_object_get_member(object, "order");
    if (node == NULL || JSON_NODE_HOLDS_NULL(node)) return false;
    JsonObject *order = json_node_get_object(node);
    return json_object_get_int_member(order, "index") == index && json_object_get_int_member(order, "count") == count &&
        json_object_get_boolean_member(order, "otherInFront") == otherInFront;
}

static char *orderText(JsonObject *object) {
    return json_to_string(json_object_get_member(object, "order"), FALSE);
}

static gboolean drawRed(GtkWidget *area, cairo_t *cr, gpointer unused) {
    (void)area, (void)unused;
    cairo_set_source_rgb(cr, 1, 0, 0);
    cairo_paint(cr);
    return TRUE;
}

// The document region of the check reports its state to no one.
static void documentChanged(void *context, const char *state) { (void)context, (void)state; }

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
    if (g_remove(path) != 0) {
        fprintf(stderr, "FAIL: %s is not removed\n", path);
        failures++;
    }
}

static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }
static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
}

// The row of webviews whose view is view, or NULL.
static JsonObject *webviewRow(JsonObject *state, void *view) {
    JsonArray *rows = json_object_get_array_member(state, "webviews");
    for (guint at = 0; at < json_array_get_length(rows); at++) {
        JsonObject *row = json_array_get_object_element(rows, at);
        if (json_object_get_int_member(row, "view") == (gint64)(uintptr_t)view) return row;
    }
    return NULL;
}

typedef struct {
    GtkWindow *window;
    bool onScreen;
} screenState;
static bool screenStateIs(void *context) {
    screenState *state = context;
    return sp_window_on_screen(state->window) == state->onScreen;
}

typedef struct {
    GtkWindow *window;
    void *view;
    gint64 old;
} processWait;

// The process member of the row of view in the facts of window, or -1 when the row or its member is missing.
static gint64 rowProcess(GtkWindow *window, void *view, gint64 *page) {
    JsonParser *parser = json_parser_new();
    JsonObject *state = facts(window, parser);
    JsonObject *row = webviewRow(state, view);
    gint64 process = row != NULL && json_object_has_member(row, "process") ? json_object_get_int_member(row, "process") : -1;
    if (page != NULL)
        *page = json_object_has_member(state, "pageProcess") ? json_object_get_int_member(state, "pageProcess") : -1;
    g_object_unref(parser);
    return process;
}

// The row of the web view names a process other than old, 0 after the end of a process and a process id otherwise.
static bool processChanged(void *context) {
    processWait *wait = context;
    gint64 process = rowProcess(wait->window, wait->view, NULL);
    return process >= 0 && process != wait->old && (wait->old > 0 || process > 0);
}

// The process process is a web process of WebKitGTK: the kernel names its command WebKitWebProcess, cut to 15 bytes.
static bool webProcess(gint64 process) {
    char *path = g_strdup_printf("/proc/%" G_GINT64_FORMAT "/comm", process);
    char *command = NULL;
    bool named = g_file_get_contents(path, &command, NULL, NULL) && g_str_has_prefix(command, "WebKitWebProces");
    g_free(command);
    g_free(path);
    return named;
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--other-client") == 0) otherClient(STDIN_FILENO, STDOUT_FILENO);
    // sp_window_order_in reads the rows as darwin's reads the window list: one level at a time, the own process left out.
    sp_window_row rows[] = {
        { .window = 1, .x = 0, .y = 0, .width = 10, .height = 10, .overrideRedirect = true, .pid = 7 },
        { .window = 2, .x = 500, .y = 0, .width = 10, .height = 10, .pid = 7 },
        { .window = 3, .x = 0, .y = 0, .width = 10, .height = 10, .pid = 5 },
        { .window = 4, .x = 5, .y = 5, .width = 10, .height = 10, .pid = 5 },
        { .window = 5, .x = 0, .y = 0, .width = 10, .height = 10, .pid = 5 },
    };
    sp_window_order order;
    check(sp_window_order_in(rows, 5, 4, 5, &order) && order.index == 2 && order.count == 4 && !order.otherInFront,
        "the order counts the windows of the level in front and leaves out a window of another process that does not meet it",
        NULL);
    rows[1].x = 8;
    check(sp_window_order_in(rows, 5, 4, 5, &order) && order.otherInFront,
        "a window of another process of the level in front that meets the window is in front of it", NULL);
    check(sp_window_order_in(rows, 5, 1, 5, &order) && order.index == 0 && order.count == 1,
        "an override-redirect window is ordered among the override-redirect windows", NULL);
    check(!sp_window_order_in(rows, 5, 9, 5, &order), "a window that the rows do not hold has no order", NULL);

    // The other client runs in a process of this executable that GLib starts before GTK, with only its pipes to the check, so the
    // web and network processes of every web view of the check start while it runs. g_spawn_async_with_pipes returns the ends of
    // the check without close-on-exec, so each WebKit process that starts later would hold the end of the command pipe, the client
    // would read no end of its commands, and the wait for the client would not end; GSubprocess opens the ends close-on-exec.
    GError *spawnError = NULL;
    GSubprocess *other = g_subprocess_new(G_SUBPROCESS_FLAGS_STDIN_PIPE | G_SUBPROCESS_FLAGS_STDOUT_PIPE, &spawnError,
        "/proc/self/exe", "--other-client", NULL);
    if (other == NULL) {
        fprintf(stderr, "FAIL: the client of the other process does not start: %s\n", spawnError->message);
        return 1;
    }

    mainWindowStart(&argc, &argv);
    mainWindow paged = mainWindowCreate(0, 0, 320, 240, "<body style=\"margin:0;background:rgb(20,120,200)\"></body>");
    const char *registration = NULL;
    if (!sp_window_register_main(paged.window, paged.webview, &registration)) {
        fprintf(stderr, "FAIL: the main web view is not registered: %s\n", registration);
        return 1;
    }
    check(!sp_window_on_screen(paged.window), "a window that is not shown is not on screen", NULL);
    gtk_widget_show(GTK_WIDGET(paged.window));
    mainWindowWaitLoaded(paged);
    screenState shown = { paged.window, true };
    eventWait("the window is on screen", screenStateIs, &shown);
    check(true, "a shown window that no window covers is on screen", NULL);

    // The web process extension reports the process of the page of the web view once the page is created, the end of the
    // process clears it, and the page of a later load reports its new process.
    gint64 page = -1;
    gint64 process = rowProcess(paged.window, paged.webview, &page);
    check(process >= 0 && page >= 0, "the facts carry the process of each web view and pageProcess", NULL);
    if (process >= 0 && page >= 0) {
        processWait started = { paged.window, paged.webview, 0 };
        eventWait("the main web view reports its web process", processChanged, &started);
        process = rowProcess(paged.window, paged.webview, &page);
        check(webProcess(process) && page == process,
            "the row of the main web view and pageProcess name the web process of its page", NULL);
        webkit_web_view_terminate_web_process(paged.webview);
        processWait ended = { paged.window, paged.webview, process };
        eventWait("the main web view reports the end of its web process", processChanged, &ended);
        check(rowProcess(paged.window, paged.webview, &page) == 0 && page == 0,
            "the end of the web process of the main web view clears its process", NULL);
        webkit_web_view_reload(paged.webview);
        processWait restarted = { paged.window, paged.webview, 0 };
        eventWait("the main web view reports its new web process", processChanged, &restarted);
        gint64 next = rowProcess(paged.window, paged.webview, &page);
        check(webProcess(next) && next != process && page == next,
            "the page of a load after the end of the process names its new web process", NULL);
    }

    JsonParser *parser = json_parser_new();
    JsonObject *state = facts(paged.window, parser);
    JsonObject *frame = json_object_get_object_member(state, "frame");
    JsonObject *content = json_object_get_object_member(state, "content");
    check(json_object_get_int_member(frame, "x") == 0 && json_object_get_int_member(frame, "y") == 0 &&
              json_object_get_int_member(frame, "width") == 320 && json_object_get_int_member(frame, "height") == 240 &&
              json_object_get_int_member(content, "width") == 320 && json_object_get_int_member(content, "height") == 240,
        "the facts hold the frame of the window on the screen and the size of its content", NULL);
    JsonArray *webviews = json_object_get_array_member(state, "webviews");
    JsonObject *webview = json_array_get_length(webviews) == 1 ? json_array_get_object_element(webviews, 0) : NULL;
    check(webview != NULL && json_object_get_int_member(webview, "view") == (gint64)(uintptr_t)paged.webview &&
              json_object_get_boolean_member(webview, "main") && !json_object_get_boolean_member(webview, "document") &&
              json_object_get_int_member(webview, "width") == 320 && json_object_get_int_member(webview, "height") == 240 &&
              json_object_get_int_member(state, "appDomWebviews") == 1,
        "the facts list the registered main web view with its frame in the window", NULL);
    check(json_object_get_int_member(state, "display") == 0 && JSON_NODE_HOLDS_NULL(json_object_get_member(state, "refreshRate")),
        "the window is on display 0, whose refresh rate Xvfb does not report", NULL);
    char *text = orderText(state);
    check(orderIs(state, 0, 1, false) && !json_object_get_boolean_member(state, "occluded"),
        "a window alone on the screen is the front of its level and not occluded", text);
    g_free(text);

    GtkWindow *cover = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_move(cover, 0, 0);
    gtk_window_set_default_size(cover, 400, 300);
    GtkWidget *area = gtk_drawing_area_new();
    g_signal_connect(area, "draw", G_CALLBACK(drawRed), NULL);
    gtk_container_add(GTK_CONTAINER(cover), area);
    gtk_widget_show_all(GTK_WIDGET(cover));
    screenState covered = { paged.window, false };
    eventWait("the cover hides the window", screenStateIs, &covered);
    state = facts(paged.window, parser);
    text = orderText(state);
    check(orderIs(state, 1, 2, false) && json_object_get_boolean_member(state, "occluded"),
        "a window that a window of its own process covers is behind it and occluded, with no window of another process in front",
        text);
    g_free(text);

    char answer;
    gsize answered = 0;
    if (!g_output_stream_write_all(g_subprocess_get_stdin_pipe(other), "w", 1, NULL, NULL, &spawnError) ||
        !g_input_stream_read_all(g_subprocess_get_stdout_pipe(other), &answer, 1, &answered, NULL, &spawnError) || answered != 1) {
        fprintf(stderr, "FAIL: the client of the other process maps no window: %s\n",
            spawnError ? spawnError->message : "the pipe ended");
        return 1;
    }
    state = facts(paged.window, parser);
    text = orderText(state);
    check(orderIs(state, 2, 3, true), "a window of another process in front of a part of the window is in front of it", text);
    g_free(text);

    gtk_widget_destroy(GTK_WIDGET(cover));
    shown.onScreen = true;
    eventWait("the window shows again where the cover was", screenStateIs, &shown);
    check(true, "a window shows on screen while a window of another process covers only a part of it", NULL);

    GtkWidget *unrealized = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_container_add(GTK_CONTAINER(unrealized), gtk_drawing_area_new());
    long orderWindow = -1;
    char *error = NULL;
    void *read = main_sp_window_facts_begin((uintptr_t)unrealized, &orderWindow, &error);
    check(read == NULL && orderWindow == 0 && error != NULL &&
              strcmp(error, "the window is not realized or the view that holds its surfaces is not in it") == 0,
        "a read of the facts of a window that is not realized fails with its reason", error);
    free(error);
    gtk_widget_destroy(unrealized);

    char *finished = sp_window_facts_finish(NULL, 0, &error);
    check(finished == NULL && error != NULL && strcmp(error, "there is no read of the window facts to finish") == 0,
        "the end of a read that has no facts fails with its reason", error);
    free(error);

    GtkWidget *gone = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_default_size(GTK_WINDOW(gone), 100, 100);
    gtk_container_add(GTK_CONTAINER(gone), gtk_drawing_area_new());
    gtk_widget_show_all(gone);
    read = main_sp_window_facts_begin((uintptr_t)gone, &orderWindow, &error);
    check(read != NULL && orderWindow > 0 && error == NULL, "the facts of a shown window are read with its window number", error);
    // The X server destroys the window before the order is read through the connection of the library.
    gtk_widget_destroy(gone);
    gdk_display_sync(gdk_display_get_default());
    finished = read != NULL ? sp_window_facts_finish(read, orderWindow, &error) : NULL;
    JsonObject *goneState = finished != NULL && json_parser_load_from_data(parser, finished, -1, NULL)
        ? json_node_get_object(json_parser_get_root(parser))
        : NULL;
    check(goneState != NULL && error == NULL && JSON_NODE_HOLDS_NULL(json_object_get_member(goneState, "order")),
        "a window destroyed between the two parts of a read has the order null", error ? error : finished);
    free(error);
    sp_facts_free(finished);

    GError *endError = NULL;
    check(g_output_stream_close(g_subprocess_get_stdin_pipe(other), NULL, &endError) &&
              g_subprocess_wait_check(other, NULL, &endError),
        "the client of the other process ends at the end of its commands", endError ? endError->message : NULL);
    g_clear_error(&endError);
    g_object_unref(other);

    // A document region is a web view of the window that is not the app DOM: its row has document true, and documentWebviews
    // counts it while appDomWebviews counts the main web view.
    mainWindow composed = mainWindowCreate(0, 0, 320, 240, "<body style=\"margin:0\"></body>");
    char *composition = nativeWindowSetMainWebview((uintptr_t)composed.window);
    if (composition != NULL) {
        fprintf(stderr, "FAIL: the main web view of the composed window is not registered: %s\n", composition);
        return 1;
    }
    gtk_widget_show(GTK_WIDGET(composed.window));
    mainWindowWaitLoaded(composed);
    void *surface = main_sp_surface_create((uintptr_t)composed.window);
    main_webviewSetFrame(surface, 0, 0, 320, 240);
    main_webviewSetSurfaceHidden(surface, false);
    char *root = g_dir_make_tmp("window-facts-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    void *region = sp_document_create(surface, store, NULL, NULL, "label", NULL, false, documentChanged, NULL);
    if (region == NULL) {
        fprintf(stderr, "FAIL: the document region is not created: %s\n", sp_document_last_error());
        return 1;
    }
    sp_document_place(region, 0, 0, 0, 0, true);
    state = facts(composed.window, parser);
    JsonObject *mainRow = webviewRow(state, composed.webview);
    JsonObject *regionRow = webviewRow(state, region);
    text = json_to_string(json_parser_get_root(parser), FALSE);
    check(json_array_get_length(json_object_get_array_member(state, "webviews")) == 2 && mainRow != NULL && regionRow != NULL &&
              json_object_get_boolean_member(mainRow, "main") && !json_object_get_boolean_member(mainRow, "document") &&
              !json_object_get_boolean_member(regionRow, "main") && json_object_get_boolean_member(regionRow, "document"),
        "the facts mark the web view of a document region with document true and the main web view with document false", text);
    check(json_object_get_int_member(state, "appDomWebviews") == 1 && json_object_get_int_member(state, "documentWebviews") == 1,
        "the facts count the web view of a document region in documentWebviews and the main web view in appDomWebviews", text);
    g_free(text);
    // The web view of the region starts its web process with its first load.
    check(sp_document_load(region, "about:blank"), "the document region loads a page", NULL);
    if (rowProcess(composed.window, region, NULL) >= 0) {
        processWait regionStarted = { composed.window, region, 0 };
        eventWait("the web view of the document region reports its web process", processChanged, &regionStarted);
    }
    check(webProcess(rowProcess(composed.window, region, NULL)),
        "the row of the web view of a document region names the web process of its page", NULL);
    // The row of a document web view reports the blur of the dialog background (sp_document_background), and the main web view,
    // whose page draws the blur of its own dialog, carries none.
    for (int blur = 1; blur >= 0; blur--) {
        sp_document_background(region, blur);
        state = facts(composed.window, parser);
        mainRow = webviewRow(state, composed.webview);
        regionRow = webviewRow(state, region);
        text = json_to_string(json_parser_get_root(parser), FALSE);
        check(json_object_has_member(regionRow, "blurred") && json_object_has_member(mainRow, "blurred") &&
                  json_object_get_boolean_member(regionRow, "blurred") == (blur == 1) &&
                  !json_object_get_boolean_member(mainRow, "blurred"),
            blur ? "the row of a blurred document web view reports blurred true and the main web view false"
                 : "the row of a document web view without the blur reports blurred false", text);
        g_free(text);
    }
    // The responder names the surface host that holds the focus widget, the view of its row in nativeSurfaces, and 0 when no
    // surface holds the focus widget, as the main web view does not. The region refuses a grab of its page focus outside the moves
    // of the library (sp_webview_ignore_page_focus), so the case gives it the keyboard through the move of the library.
    sp_widget_take_focus(GTK_WIDGET(region));
    state = facts(composed.window, parser);
    JsonObject *responder = json_object_get_object_member(state, "responder");
    text = json_to_string(json_parser_get_root(parser), FALSE);
    check(json_object_has_member(responder, "surface") &&
              json_object_get_int_member(responder, "surface") == (gint64)(uintptr_t)surface &&
              json_object_get_int_member(responder, "webview") == (gint64)(uintptr_t)region &&
              !json_object_get_boolean_member(responder, "main"),
        "the responder in the web view of a document region names the surface that holds the region", text);
    g_free(text);
    gtk_window_set_focus(composed.window, GTK_WIDGET(composed.webview));
    state = facts(composed.window, parser);
    responder = json_object_get_object_member(state, "responder");
    text = json_to_string(json_parser_get_root(parser), FALSE);
    check(json_object_has_member(responder, "surface") && json_object_get_int_member(responder, "surface") == 0 &&
              json_object_get_boolean_member(responder, "main"),
        "the responder in the main web view names no surface", text);
    g_free(text);
    sp_document_close(region);
    state = facts(composed.window, parser);
    text = json_to_string(json_parser_get_root(parser), FALSE);
    check(json_array_get_length(json_object_get_array_member(state, "webviews")) == 1 &&
              json_object_get_int_member(state, "appDomWebviews") == 1 && json_object_get_int_member(state, "documentWebviews") == 0,
        "the facts of the window after the close of its region list no document web view", text);
    g_free(text);
    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store ends", stored, storeEnd);
    check(strcmp(storeEnd, "closed") == 0, "the store of the region ends", storeEnd);
    gtk_widget_destroy(GTK_WIDGET(composed.window));
    g_object_unref(parser);
    mainWindowEnd();
    // The folder is removed after the network process of the region, which writes in it, has exited.
    removeTree(root);
    g_free(store);
    g_free(root);
    return failures ? 1 : 0;
}
