// The window facts read the window from GTK and its place among the windows of the X server, and a window shows on the screen
// while a part of it is not covered (docs/spec/hosts.md#linux-state). A read that fails returns its reason through the host API,
// and a window destroyed between the two parts of a read has the order null.
#define _GNU_SOURCE
#include "host_api_window.h"
#include "window_facts.h"
#include "window_facts_linux.h"
#include "window_order.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <gdk/gdkx.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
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

typedef struct {
    GtkWindow *window;
    bool onScreen;
} screenState;
static bool screenStateIs(void *context) {
    screenState *state = context;
    return sp_window_on_screen(state->window) == state->onScreen;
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

    // The other client runs in a process of this executable that GLib starts, with only its pipes to the check.
    char *arguments[] = { "/proc/self/exe", "--other-client", NULL };
    GPid other = 0;
    int command = -1, answers = -1;
    GError *spawnError = NULL;
    if (!g_spawn_async_with_pipes(NULL, arguments, NULL, G_SPAWN_DO_NOT_REAP_CHILD, NULL, NULL, &other, &command, &answers, NULL,
            &spawnError)) {
        fprintf(stderr, "FAIL: the client of the other process does not start: %s\n", spawnError->message);
        return 1;
    }

    char answer;
    if (write(command, "w", 1) != 1 || read(answers, &answer, 1) != 1) {
        fprintf(stderr, "FAIL: the client of the other process maps no window\n");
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

    close(command);
    int status = 0;
    if (waitpid(other, &status, 0) != other || !WIFEXITED(status) || WEXITSTATUS(status) != 0) {
        fprintf(stderr, "FAIL: the client of the other process ended with status %d\n", status);
        failures++;
    }
    close(answers);
    g_object_unref(parser);
    mainWindowEnd();
    return failures ? 1 : 0;
}
