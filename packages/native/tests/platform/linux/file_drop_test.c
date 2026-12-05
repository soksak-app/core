// The main web view gives the files dropped on it to the receiver of the window and every other drag to WebKitGTK
// (docs/spec/hosts.md#linux-state). A drag source of GTK in the check drags through the X server, as a file manager does: the check
// gives the source the motion and the release of the pointer that GDK reads from the X server, and GTK sends the drag to the web
// view with the XDND protocol.
#include "file_drop_linux.h"
#include "host_api_webview.h"
#include "observe.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// A receiver of the check: its drops and its releases.
typedef struct {
    int drops;
    char *json;
    int releases;
} receiver;

static void dropped(void *context, const char *json) {
    receiver *drop = context;
    drop->drops++;
    g_free(drop->json);
    drop->json = g_strdup(json);
    eventWake();
}
static void released(void *context) {
    ((receiver *)context)->releases++;
    eventWake();
}

// The URIs that the source of the check gives, and whether its drag ended.
static const char *const *sourceUris;
static bool dragEnded;

static void dataGet(GtkWidget *widget, GdkDragContext *context, GtkSelectionData *data, guint info, guint time, gpointer unused) {
    (void)widget, (void)context, (void)info, (void)time, (void)unused;
    gtk_selection_data_set_uris(data, (char **)sourceUris);
}
static void dragEnd(GtkWidget *widget, GdkDragContext *context, gpointer unused) {
    (void)widget, (void)context, (void)unused;
    dragEnded = true;
    eventWake();
}

static bool ended(void *unused) {
    (void)unused;
    return dragEnded;
}
// A wait for a count of deliveries of a source of the entrance of the library (observe.h).
typedef struct {
    const char *source;
    unsigned long long count;
} countWait;
static bool countReached(void *context) {
    countWait *wait = context;
    return sp_observe_count(wait->source) >= wait->count;
}

static bool dragReleased(void *drag) { return *(GdkDragContext **)drag == NULL; }

static bool copies(void *context) { return gdk_drag_context_get_selected_action(context) == GDK_ACTION_COPY; }
static bool dropCount(void *context) { return ((receiver *)context)->drops > 0; }

// Puts a pointer event at the screen point (x, y) in the event queue of GDK, as GDK puts an event that it read from the X server;
// GDK gives the events of the pointer of a drag to the drag before GTK sees them.
static void pointerEvent(GdkEventType type, GtkWidget *source, double x, double y) {
    GdkWindow *surface = gtk_widget_get_window(source);
    GdkEvent *event = gdk_event_new(type);
    event->any.window = g_object_ref(surface);
    gdk_event_set_device(event, gdk_seat_get_pointer(gdk_display_get_default_seat(gdk_window_get_display(surface))));
    if (type == GDK_MOTION_NOTIFY) {
        event->motion.x_root = x;
        event->motion.y_root = y;
        event->motion.time = GDK_CURRENT_TIME;
        event->motion.state = GDK_BUTTON1_MASK;
    } else {
        event->button.x_root = x;
        event->button.y_root = y;
        event->button.button = 1;
        event->button.time = GDK_CURRENT_TIME;
        event->button.state = GDK_BUTTON1_MASK;
    }
    gdk_event_put(event);
    gdk_event_free(event);
}

// Drags the URIs from the source to the screen point (x, y) and returns the context of the drag, which is in progress.
static GdkDragContext *dragTo(GtkWidget *source, const char *const *uris, double x, double y) {
    sourceUris = uris;
    dragEnded = false;
    GtkTargetList *targets = gtk_target_list_new(NULL, 0);
    gtk_target_list_add_uri_targets(targets, 0);
    GdkDragContext *context = gtk_drag_begin_with_coordinates(source, targets, GDK_ACTION_COPY, 1, NULL, 450, 50);
    gtk_target_list_unref(targets);
    pointerEvent(GDK_MOTION_NOTIFY, source, x, y);
    return context;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    mainWindow target = mainWindowCreate(0, 0, 300, 200, "<body></body>");
    gtk_widget_show(GTK_WIDGET(target.window));
    mainWindowWaitLoaded(target);
    GtkWidget *sourceWindow = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_move(GTK_WINDOW(sourceWindow), 400, 0);
    gtk_window_set_default_size(GTK_WINDOW(sourceWindow), 100, 100);
    GtkWidget *source = gtk_event_box_new();
    gtk_container_add(GTK_CONTAINER(sourceWindow), source);
    g_signal_connect(source, "drag-data-get", G_CALLBACK(dataGet), NULL);
    g_signal_connect(source, "drag-end", G_CALLBACK(dragEnd), NULL);
    gtk_widget_show_all(sourceWindow);

    receiver first = {0};
    check(windowFileDrop(NULL, 0) == false, "no main web view is refused", NULL);
    check(sp_window_file_drop(target.webview, dropped, released, &first), "the main web view takes the file drop", NULL);

    static const char *const files[] = {"file:///tmp/a%20file.txt", "file://localhost/tmp/b.txt", NULL};
    GdkDragContext *drag = dragTo(source, files, 120, 80);
    eventWait("the answer of the web view to a drag of files", copies, drag);
    check(true, "the web view answers a drag of files with the action copy", NULL);
    pointerEvent(GDK_BUTTON_RELEASE, source, 120, 80);
    eventWait("the drop of the files", dropCount, &first);
    eventWait("the end of the drag", ended, NULL);
    JsonParser *parser = json_parser_new();
    bool parsed = first.json && json_parser_load_from_data(parser, first.json, -1, NULL);
    JsonObject *object = parsed ? json_node_get_object(json_parser_get_root(parser)) : NULL;
    JsonArray *urls = object ? json_object_get_array_member(object, "urls") : NULL;
    check(first.drops == 1 && urls && json_array_get_length(urls) == 2 &&
              strcmp(json_array_get_string_element(urls, 0), "file:///tmp/a%20file.txt") == 0 &&
              strcmp(json_array_get_string_element(urls, 1), "file:///tmp/b.txt") == 0,
        "the receiver gets the file URLs of the drop in their canonical form", first.json);
    check(object && json_object_get_int_member(object, "x") == 120 && json_object_get_int_member(object, "y") == 80,
        "the receiver gets the point of the drop in the coordinates of the web view", first.json);
    g_object_unref(parser);

    static const char *const pages[] = {"about:blank", NULL};
    unsigned long long answers = sp_observe_count("file_drop.data");
    unsigned long long motions = sp_observe_count("file_drop.motion");
    drag = dragTo(source, pages, 120, 80);
    countWait answer = {"file_drop.data", answers + 1};
    eventWait("the answer of the web view to the first motion of a drag of a page", countReached, &answer);
    // The second motion goes to WebKitGTK, after the answer of the first showed that the drag holds no file.
    pointerEvent(GDK_MOTION_NOTIFY, source, 121, 81);
    countWait secondMotion = {"file_drop.motion", motions + 2};
    eventWait("the second motion of the drag of a page", countReached, &secondMotion);
    pointerEvent(GDK_BUTTON_RELEASE, source, 121, 81);
    eventWait("the end of the drag of a page", ended, NULL);
    // GDK moves the icon of a drag that no destination took back to its start before it releases the drag, so the windows of the
    // check stay until that end.
    g_object_add_weak_pointer(G_OBJECT(drag), (gpointer *)&drag);
    eventWait("the release of the drag of a page", dragReleased, &drag);
    check(first.drops == 1, "a drag of another URI goes to WebKitGTK and not to the receiver", NULL);

    receiver second = {0};
    check(sp_window_file_drop(target.webview, dropped, released, &second) && first.releases == 1 && second.releases == 0,
        "a second registration replaces the receiver and releases the first once", NULL);
    gtk_widget_destroy(GTK_WIDGET(target.window));
    check(second.releases == 1 && first.releases == 1, "the disposal of the web view releases its receiver once", NULL);
    g_free(first.json);
    mainWindowEnd();
    return failures ? 1 : 0;
}
