// The page focus of a web view (webview_input.h): a page that its opener focuses takes the keyboard of the window while the page
// focus of its web view is allowed; once it is ignored, the request leaves the keyboard where it is and records
// native.webview.page_focus_refused, while a press of a person and a move of the library still give the web view the keyboard, and
// a handle that is no web view is refused with its reason.
#include "webview_input.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "support/records.h"
#include <X11/extensions/XTest.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

// The box of the window, which takes the web view that the page of the main web view opens.
static GtkWidget *box;
static GtkWidget *opened;

static GtkWidget *createOpened(WebKitWebView *opener, WebKitNavigationAction *action, gpointer data) {
    (void)action;
    (void)data;
    opened = webkit_web_view_new_with_related_view(opener);
    gtk_widget_set_size_request(opened, 120, 80);
    gtk_box_pack_start(GTK_BOX(box), opened, FALSE, FALSE, 0);
    gtk_widget_show(opened);
    return opened;
}

typedef struct {
    GtkWindow *window;
    GtkWidget *widget;
} focusWait;

static bool focused(void *context) {
    focusWait *wait = context;
    return gtk_window_get_focus(wait->window) == wait->widget;
}

static bool active(void *window) { return gtk_window_is_active(window); }

static bool openedRealized(void *context) {
    (void)context;
    return opened && gtk_widget_get_realized(opened);
}

static bool refusalRecorded(void *context) {
    (void)context;
    return testRecordFind("native.webview.page_focus_refused", NULL, NULL) != NULL;
}

static void run(WebKitWebView *view, const char *script) {
    webkit_web_view_evaluate_javascript(view, script, -1, NULL, NULL, NULL, NULL, NULL);
}

// Presses and releases the left button of the X server at the center of widget, as the mouse of a person does.
static void press(GtkWidget *widget) {
    GdkWindow *window = gtk_widget_get_window(widget);
    int x = 0, y = 0;
    gdk_window_get_origin(window, &x, &y);
    Display *display = GDK_WINDOW_XDISPLAY(window);
    XTestFakeMotionEvent(display, -1, x + gtk_widget_get_allocated_width(widget) / 2, y + gtk_widget_get_allocated_height(widget) / 2,
        CurrentTime);
    XTestFakeButtonEvent(display, 1, True, CurrentTime);
    XTestFakeButtonEvent(display, 1, False, CurrentTime);
    XFlush(display);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    check(testRecordsStoreEverything(), "the ring stores every record", NULL);

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    box = gtk_bin_get_child(GTK_BIN(window.window));
    gtk_widget_set_size_request(GTK_WIDGET(window.webview), 320, 120);
    GtkWidget *entry = gtk_entry_new();
    gtk_box_pack_start(GTK_BOX(box), entry, FALSE, FALSE, 0);
    gtk_widget_show(entry);
    webkit_settings_set_javascript_can_open_windows_automatically(webkit_web_view_get_settings(window.webview), TRUE);
    g_signal_connect(window.webview, "create", G_CALLBACK(createOpened), NULL);
    // A page of an address with an origin opens a page that it can focus; a page without a base address has an opaque origin.
    webkit_web_view_load_html(window.webview, "<!doctype html><html><body></body></html>", "http://localhost/");
    gtk_widget_show(GTK_WIDGET(window.window));
    mainWindowWaitLoaded(window);
    // WebKit gives the keyboard to a page that its opener focuses only in an active window, so the X server focuses the window, as
    // a window manager does.
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window.window));
    XSetInputFocus(GDK_WINDOW_XDISPLAY(surface), GDK_WINDOW_XID(surface), RevertToNone, CurrentTime);
    eventWait("the focus of the window by the X server", active, window.window);

    run(window.webview, "window.opened = window.open('about:blank'); 0");
    eventWait("the opened page has a web view", openedRealized, NULL);
    check(true, "the page of the main web view opens a page in a web view", NULL);

    // The page focus of a web view is allowed until the library ignores it.
    gtk_widget_grab_focus(entry);
    run(window.webview, "window.opened.focus(); 0");
    focusWait toOpened = {window.window, opened};
    eventWait("the focused page takes the keyboard", focused, &toOpened);
    check(true, "the page that its opener focuses takes the keyboard while its page focus is allowed", NULL);

    gtk_widget_grab_focus(entry);
    char *error = NULL;
    check(sp_webview_ignore_page_focus(opened, &error), "the page focus of the web view is ignored", error);
    free(error);
    error = NULL;
    check(sp_webview_ignore_page_focus(opened, &error), "a second call changes nothing", error);
    free(error);
    testRecordsClear();
    run(window.webview, "window.opened.focus(); 0");
    eventWait("the page focus is refused", refusalRecorded, NULL);
    check(gtk_window_get_focus(window.window) == entry, "the focused page leaves the keyboard where it is", NULL);

    // A press of a person gives the web view the keyboard.
    press(opened);
    eventWait("the pressed web view takes the keyboard", focused, &toOpened);
    check(true, "a press of a person gives the web view the keyboard", NULL);

    // The library gives the web view the keyboard.
    gtk_widget_grab_focus(entry);
    sp_widget_take_focus(opened);
    check(gtk_window_get_focus(window.window) == opened, "the library gives the web view the keyboard", NULL);

    GtkWidget *label = g_object_ref_sink(gtk_label_new("label"));
    error = NULL;
    bool answered = sp_webview_ignore_page_focus(label, &error);
    check(!answered && error && strcmp(error, "the page focus names no web view") == 0, "a handle that is no web view is refused",
        error);
    free(error);
    g_object_unref(label);

    XSetInputFocus(GDK_WINDOW_XDISPLAY(surface), PointerRoot, RevertToNone, CurrentTime);
    mainWindowEnd();
    return failures == 0 ? 0 : 1;
}
