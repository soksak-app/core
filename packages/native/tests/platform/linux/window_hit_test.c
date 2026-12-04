// The hit test of a window finds the deepest mapped widget at a point in window coordinates, the web view that holds it, and
// whether the point is on the workbench, the registered main web view (window_facts.h, docs/spec/hosts.md#linux-state). The
// window holds an overlay with the web view and a badge over its top left corner, and a strip below the overlay.
#include "host_api_webview.h"
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/foreign_window.h"
#include "support/main_window.h"
#include "window_facts.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <json-glib/json-glib.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// The hit at (x, y) as {view, main, identifier, class, frame}, the text of the answer kept for a failure.
typedef struct {
    gint64 view;
    bool main;
    char identifier[64];
    char class[64];
    bool hit;
    gint64 x, y, width, height;
    char text[1024];
} hitAnswer;

static hitAnswer hitAt(GtkWindow *window, double x, double y) {
    hitAnswer answer = {0};
    char *text = main_sp_window_hit((uintptr_t)window, x, y);
    JsonParser *parser = json_parser_new();
    if (text == NULL || !json_parser_load_from_data(parser, text, -1, NULL) ||
        !JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser))) {
        fprintf(stderr, "FAIL: the hit at %.1f,%.1f is no JSON object: %s\n", x, y, text ? text : "(null)");
        exit(1);
    }
    snprintf(answer.text, sizeof answer.text, "%s", text);
    printf("hit at %.1f,%.1f: %s\n", x, y, text);
    free(text);
    JsonObject *object = json_node_get_object(json_parser_get_root(parser));
    answer.view = json_object_get_int_member(object, "view");
    answer.main = json_object_get_boolean_member(object, "main");
    snprintf(answer.identifier, sizeof answer.identifier, "%s", json_object_get_string_member(object, "identifier"));
    JsonNode *hit = json_object_get_member(object, "hit");
    answer.hit = hit != NULL && JSON_NODE_HOLDS_OBJECT(hit);
    if (answer.hit) {
        JsonObject *found = json_node_get_object(hit);
        snprintf(answer.class, sizeof answer.class, "%s", json_object_get_string_member(found, "class"));
        JsonObject *frame = json_object_get_object_member(found, "frame");
        answer.x = json_object_get_int_member(frame, "x");
        answer.y = json_object_get_int_member(frame, "y");
        answer.width = json_object_get_int_member(frame, "width");
        answer.height = json_object_get_int_member(frame, "height");
    }
    g_object_unref(parser);
    return answer;
}

static bool frameIs(const hitAnswer *answer, gint64 x, gint64 y, gint64 width, gint64 height) {
    return answer->hit && answer->x == x && answer->y == y && answer->width == width && answer->height == height;
}

static GtkWidget *namedBox(const char *name, int width, int height) {
    GtkWidget *box = gtk_event_box_new();
    gtk_widget_set_name(box, name);
    gtk_widget_set_size_request(box, width, height);
    return box;
}

// Puts the web view of window in an overlay with a badge of 50 × 50 over its top left corner, and a strip of 40 below the overlay.
static void arrange(mainWindow window) {
    GtkWidget *box = gtk_bin_get_child(GTK_BIN(window.window));
    GtkWidget *webview = GTK_WIDGET(window.webview);
    g_object_ref(webview);
    gtk_container_remove(GTK_CONTAINER(box), webview);
    GtkWidget *overlay = gtk_overlay_new();
    gtk_container_add(GTK_CONTAINER(overlay), webview);
    g_object_unref(webview);
    GtkWidget *badge = namedBox("soksak-badge", 50, 50);
    gtk_widget_set_halign(badge, GTK_ALIGN_START);
    gtk_widget_set_valign(badge, GTK_ALIGN_START);
    gtk_overlay_add_overlay(GTK_OVERLAY(overlay), badge);
    gtk_box_pack_start(GTK_BOX(box), overlay, TRUE, TRUE, 0);
    gtk_box_pack_end(GTK_BOX(box), namedBox("soksak-strip", -1, 40), FALSE, FALSE, 0);
    gtk_widget_show_all(box);
}

typedef struct {
    GtkWindow *window;
    int width, height;
} allocationWait;
static bool allocated(void *context) {
    allocationWait *wait = context;
    return gtk_widget_get_mapped(GTK_WIDGET(wait->window)) &&
        gtk_widget_get_allocated_width(GTK_WIDGET(wait->window)) == wait->width &&
        gtk_widget_get_allocated_height(GTK_WIDGET(wait->window)) == wait->height;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    mainWindow paged = mainWindowCreate(0, 0, 320, 240, "<body style=\"margin:0;background:#00ff00\"></body>");
    arrange(paged);
    check(main_sp_window_hit((uintptr_t)paged.window, 10, 10) == NULL, "a window that is not realized has no hit test", NULL);
    gtk_widget_show(GTK_WIDGET(paged.window));
    allocationWait shown = {paged.window, 320, 240};
    eventWait("the window is mapped and allocated", allocated, &shown);

    hitAnswer page = hitAt(paged.window, 100, 100);
    check(page.view == (gint64)(uintptr_t)paged.webview && strcmp(page.class, "WebKitWebView") == 0 && frameIs(&page, 0, 0, 320, 200) &&
              strcmp(page.identifier, "") == 0,
          "a point on the web view hits the web view with its frame and no identifier", page.text);
    check(!page.main, "a window without a registered main web view has no workbench in its surface view", page.text);

    hitAnswer badge = hitAt(paged.window, 10.5, 10.5);
    check(strcmp(badge.class, "GtkEventBox") == 0 && strcmp(badge.identifier, "soksak-badge") == 0 &&
              frameIs(&badge, 0, 0, 50, 50) && badge.view == 0,
          "a point on the badge over the web view hits the badge, which no web view holds", badge.text);

    hitAnswer strip = hitAt(paged.window, 160, 230);
    check(strcmp(strip.identifier, "soksak-strip") == 0 && frameIs(&strip, 0, 200, 320, 40) && strip.view == 0,
          "a point on the strip below the overlay hits the strip", strip.text);

    hitAnswer outside = hitAt(paged.window, 400, 100);
    check(!outside.hit && outside.view == 0 && !outside.main && strcmp(outside.identifier, "") == 0,
          "a point outside the window hits nothing", outside.text);
    hitAnswer before = hitAt(paged.window, -1, 100);
    check(!before.hit, "a point left of the window hits nothing", before.text);
    check(main_sp_window_hit((uintptr_t)paged.window, NAN, 10) == NULL, "a point that is not finite has no hit test", NULL);

    char *failure = nativeWindowSetMainWebview((uintptr_t)paged.window);
    if (failure) {
        fprintf(stderr, "FAIL: the main web view is not registered: %s\n", failure);
        return 1;
    }
    page = hitAt(paged.window, 100, 100);
    check(page.main && page.view == (gint64)(uintptr_t)paged.webview, "a point on the registered main web view is on the workbench",
        page.text);
    strip = hitAt(paged.window, 160, 230);
    check(!strip.main, "a point outside the registered main web view is not on the workbench", strip.text);

    // A GtkWindow around a foreign GdkWindow hits in the window coordinates of its top-level window, as its facts give the places
    // of its web views: the container lies at (40, 30) of the top-level window. Each point lies elsewhere, or outside the
    // container, in the coordinates of the container.
    Display *framework = XOpenDisplay(NULL);
    Window top = XCreateSimpleWindow(framework, DefaultRootWindow(framework), 10, 20, 640, 480, 0, 0, 0);
    XMapWindow(framework, top);
    XSync(framework, False);
    mainWindow contained = mainWindowCreate(40, 30, 320, 240, "<body style=\"margin:0;background:#0000ff\"></body>");
    arrange(contained);
    foreignContainer(contained.window, top, 40, 30, 320, 240);
    hitAnswer inner = hitAt(contained.window, 340, 220);
    check(inner.view == (gint64)(uintptr_t)contained.webview && frameIs(&inner, 40, 30, 320, 200),
          "a point in a foreign container hits its web view at its place in the top-level window", inner.text);
    hitAnswer corner = hitAt(contained.window, 50, 40);
    check(strcmp(corner.identifier, "soksak-badge") == 0 && corner.view == 0 && frameIs(&corner, 40, 30, 50, 50),
          "a point on the badge of a foreign container hits the badge at its place in the top-level window", corner.text);
    // The strip has a window of its own, whose parent GDK treats as the root window.
    hitAnswer lower = hitAt(contained.window, 200, 255);
    check(strcmp(lower.identifier, "soksak-strip") == 0 && frameIs(&lower, 40, 230, 320, 40),
          "a point on the strip of a foreign container hits the strip at its place in the top-level window", lower.text);
    hitAnswer beside = hitAt(contained.window, 20, 10);
    check(beside.view == 0 && !beside.hit, "a point of the top-level window outside the foreign container hits no widget of it",
          beside.text);

    foreignContainerEnd(contained.window);
    mainWindowEnd();
    XDestroyWindow(framework, top);
    XCloseDisplay(framework);
    return failures ? 1 : 0;
}
