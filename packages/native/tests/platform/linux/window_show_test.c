// A window that the host shows goes on the screen with its page drawn, in front with the input focus while the application is
// active, and without taking the input focus from another application otherwise (packages/native/src/platform/linux/window_reveal.h).
// Xvfb runs no window manager, so the stacking order and the input focus are the ones that the library requests.
#include "host_api_webview.h"
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static Display *display(void) { return GDK_DISPLAY_XDISPLAY(gdk_display_get_default()); }
static Window xid(GtkWindow *window) { return GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(window))); }

// The place of an X window among the children of the root window, from the bottom, or -1.
static long stackIndex(Window window) {
    Window root, parent, *children = NULL;
    unsigned int count = 0;
    if (!XQueryTree(display(), DefaultRootWindow(display()), &root, &parent, &children, &count)) return -1;
    long found = -1;
    for (unsigned int index = 0; index < count; index++) {
        if (children[index] == window) found = index;
    }
    if (children) XFree(children);
    return found;
}

static bool active(void *window) { return gtk_window_is_active(window); }
static bool anyActive(void) {
    GList *toplevels = gtk_window_list_toplevels();
    bool any = false;
    for (GList *item = toplevels; item; item = item->next) any = any || gtk_window_is_active(item->data);
    g_list_free(toplevels);
    return any;
}
static bool noneActive(void *unused) {
    (void)unused;
    return !anyActive();
}

static const char *page(const char *color) {
    static char html[256];
    snprintf(html, sizeof html, "<!doctype html><html><body style='margin:0;background:%s'></body></html>", color);
    return html;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);

    // An active application: a window of the application has the input focus.
    mainWindow first = mainWindowCreate(0, 0, 320, 240, page("#00ff00"));
    // The present of a mapped window asks the X server for the input focus when no window manager runs.
    gtk_widget_show(GTK_WIDGET(first.window));
    gtk_window_present(first.window);
    eventWait("the first window takes the input focus", active, first.window);
    mainWindow second = mainWindowCreate(40, 40, 320, 240, page("#0000ff"));
    main_sp_window_show((uintptr_t)second.window);
    eventWait("the shown window takes the input focus", active, second.window);
    check(stackIndex(xid(second.window)) > stackIndex(xid(first.window)),
          "an active application shows the window in front of its other windows");
    mainWindowWaitLoaded(second);
    mainWindowWaitPixel(second.window, 100, 100, 0x0000ff, "the page of the shown window is drawn");
    check(mainWindowPixel(second.window, 100, 100) == 0x0000ff, "the shown window draws the page of its web view");

    // Another application takes the input focus: a client of its own connection maps a window and focuses it.
    Display *other = XOpenDisplay(NULL);
    if (!other) {
        fprintf(stderr, "FAIL: the other client opens no connection to the X server\n");
        return 1;
    }
    Window foreign = XCreateSimpleWindow(other, DefaultRootWindow(other), 900, 500, 100, 100, 0, 0, 0);
    XMapWindow(other, foreign);
    XSync(other, False);
    XSetInputFocus(other, foreign, RevertToNone, CurrentTime);
    XSync(other, False);
    eventWait("the application loses the input focus to the other client", noneActive, NULL);

    mainWindow third = mainWindowCreate(80, 80, 320, 240, page("#ff0000"));
    main_sp_window_show((uintptr_t)third.window);
    Window focus;
    int revert;
    XGetInputFocus(display(), &focus, &revert);
    long thirdPlace = stackIndex(xid(third.window));
    check(gtk_widget_get_mapped(GTK_WIDGET(third.window)) && focus == foreign && !anyActive(),
          "an application that is not active shows the window and leaves the input focus with the other application");
    check(thirdPlace == stackIndex(xid(second.window)) + 1 && thirdPlace < stackIndex(foreign),
          "an application that is not active orders the window directly above its own frontmost window, below the other "
          "application");
    mainWindowWaitPixel(third.window, 100, 100, 0xff0000, "the page of the window shown behind the other application is drawn");

    gtk_widget_hide(GTK_WIDGET(first.window));
    gtk_widget_hide(GTK_WIDGET(second.window));
    gtk_widget_hide(GTK_WIDGET(third.window));
    mainWindow fourth = mainWindowCreate(120, 120, 320, 240, page("#ffff00"));
    main_sp_window_show((uintptr_t)fourth.window);
    check(gtk_widget_get_mapped(GTK_WIDGET(fourth.window)) && stackIndex(xid(fourth.window)) == 0,
          "an application that is not active and shows no other window orders the window behind every window");
    // The fourth window is the only mapped window of the application, so a second show leaves it where it is.
    XRaiseWindow(display(), xid(fourth.window));
    XSync(display(), False);
    long raised = stackIndex(xid(fourth.window));
    main_sp_window_show((uintptr_t)fourth.window);
    check(stackIndex(xid(fourth.window)) == raised, "a show of the only window of the application leaves it where it is");
    XGetInputFocus(display(), &focus, &revert);
    check(focus == foreign, "the shows of an application that is not active never take the input focus");

    // tao creates a window that is not visible with a vertical box that it never shows, and wry shows the main web view in it; tao
    // shows the box only through gtk_widget_show_all of the window. A widget that the framework keeps hidden beside the main web
    // view stays hidden.
    mainWindow fifth = mainWindowCreate(160, 160, 320, 240, page("#ff00ff"));
    GtkWidget *box = gtk_widget_get_parent(GTK_WIDGET(fifth.webview));
    gtk_widget_hide(box);
    GtkWidget *hidden = gtk_label_new("hidden");
    gtk_box_pack_start(GTK_BOX(box), hidden, FALSE, FALSE, 0);
    char *failure = nativeWindowSetMainWebview((uintptr_t)fifth.window);
    if (failure) {
        fprintf(stderr, "FAIL: the main web view is not registered: %s\n", failure);
        return 1;
    }
    main_sp_window_show((uintptr_t)fifth.window);
    check(gtk_widget_get_mapped(GTK_WIDGET(fifth.window)) && gtk_widget_get_mapped(GTK_WIDGET(fifth.webview)),
          "a show maps the main web view of a window whose framework left its container hidden");
    check(!gtk_widget_get_visible(hidden), "a show leaves a widget that the framework keeps hidden hidden");
    mainWindowWaitPixel(fifth.window, 100, 100, 0xff00ff, "the page of the window with a hidden container is drawn");

    XDestroyWindow(other, foreign);
    XCloseDisplay(other);
    mainWindowEnd();
    return failures ? 1 : 0;
}
