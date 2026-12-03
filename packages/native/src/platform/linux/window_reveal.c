// Shows a window without taking the input focus from another application (window_reveal.h).
#include "window_reveal.h"
#include "window_facts.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>

static bool applicationActive(void) {
    GList *toplevels = gtk_window_list_toplevels();
    bool active = false;
    for (GList *item = toplevels; item; item = item->next) {
        if (gtk_window_is_active(item->data)) active = true;
    }
    g_list_free(toplevels);
    return active;
}

// Reads the parent and the children of window. Xlib returns zero for an error of the request, which the error handler of GDK
// reports and ends the process with before this returns, so a zero that arrives here is a reply that Xlib could not read.
static void queryTree(Display *display, Window window, Window *root, Window *parent, Window **children, unsigned int *count) {
    if (!XQueryTree(display, window, root, parent, children, count)) {
        fprintf(stderr, "window show: the X server gave no tree of window 0x%lx\n", window);
        abort();
    }
}

// The child of the root window that holds window: the window itself without a window manager, and the frame of a reparenting
// window manager otherwise. The stacking order of the X server is the order of the children of the root window.
static Window rootChild(Display *display, Window root, Window window) {
    for (;;) {
        Window rootOfWindow, parent, *children = NULL;
        unsigned int count = 0;
        queryTree(display, window, &rootOfWindow, &parent, &children, &count);
        if (children) XFree(children);
        if (parent == root) return window;
        window = parent;
    }
}

// The X window of the mapped toplevel window of the application other than window that is highest in the stacking order, or None
// when the application maps no other toplevel window.
static Window frontmostOther(GtkWindow *window, Display *display, Window root) {
    Window rootOfRoot, parent, *stack = NULL;
    unsigned int count = 0;
    queryTree(display, root, &rootOfRoot, &parent, &stack, &count);
    GList *toplevels = gtk_window_list_toplevels();
    Window front = None;
    long highest = -1;
    for (GList *item = toplevels; item; item = item->next) {
        GtkWidget *other = item->data;
        if (other == GTK_WIDGET(window) || !gtk_widget_get_mapped(other)
            || gtk_window_get_window_type(GTK_WINDOW(other)) != GTK_WINDOW_TOPLEVEL) continue;
        GdkWindow *surface = gtk_widget_get_window(other);
        if (!GDK_IS_X11_WINDOW(surface)) continue;
        Window child = rootChild(display, root, GDK_WINDOW_XID(surface));
        for (unsigned int index = 0; index < count; index++) {
            if (stack[index] == child && (long)index > highest) {
                highest = index;
                front = GDK_WINDOW_XID(surface);
            }
        }
    }
    g_list_free(toplevels);
    if (stack) XFree(stack);
    return front;
}

// A reparenting window manager owns the stacking of a client window, so the request goes through XReconfigureWMWindow, which
// configures the window directly when it is a child of the root window and otherwise sends the request to the window manager
// (ICCCM 4.1.5). The function returns zero only when it cannot send that request, for a screen number that the display does not
// have, which no window of the display can give.
static void restack(Display *display, int screen, Window window, Window sibling, int mode) {
    XWindowChanges changes = {.sibling = sibling, .stack_mode = mode};
    if (!XReconfigureWMWindow(display, window, screen, CWStackMode | (sibling != None ? CWSibling : 0), &changes)) {
        fprintf(stderr, "window show: the X server took no stacking request for window 0x%lx\n", window);
        abort();
    }
}

// Shows the registered main web view of the window and each of its containers. A framework can leave a container of the main web
// view hidden until it shows the window: tao adds a box that it never shows to a window that is not visible and shows it only
// through gtk_widget_show_all of the window. A map of the window maps only its visible children, so the window would show its
// background without its page. gtk_widget_show_all is not used, because it would also show the widgets that the framework keeps
// hidden, such as a hidden child web view.
static void showMainWebview(GtkWindow *window) {
    GtkWidget *main = sp_window_main_webview(window);
    for (GtkWidget *widget = main; widget && widget != GTK_WIDGET(window); widget = gtk_widget_get_parent(widget)) {
        gtk_widget_show(widget);
    }
}

void sp_window_show(GtkWindow *window) {
    GtkWidget *widget = GTK_WIDGET(window);
    GdkDisplay *display = gtk_widget_get_display(widget);
    showMainWebview(window);
    if (applicationActive()) {
        // gtk_window_present of a hidden window only maps it and leaves the input focus to a window manager, so the window is
        // mapped first and the present of the mapped window raises it and asks for the input focus: through _NET_ACTIVE_WINDOW
        // when a window manager supports it, and from the X server otherwise.
        gtk_window_set_focus_on_map(window, TRUE);
        gtk_widget_show(widget);
        gtk_window_present_with_time(window, gdk_x11_display_get_user_time(display));
        return;
    }
    bool wasMapped = gtk_widget_get_mapped(widget);
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    GdkScreen *screen = gtk_widget_get_screen(widget);
    Window root = GDK_WINDOW_XID(gdk_screen_get_root_window(screen));
    Window front = frontmostOther(window, xdisplay, root);
    // The window manager gives no input focus to a window that it maps with this hint (_NET_WM_USER_TIME 0).
    gtk_window_set_focus_on_map(window, FALSE);
    gtk_widget_show(widget);
    Window shown = GDK_WINDOW_XID(gtk_widget_get_window(widget));
    int number = gdk_x11_screen_get_screen_number(screen);
    if (front != None) restack(xdisplay, number, shown, front, Above);
    else if (!wasMapped) restack(xdisplay, number, shown, None, Below);
}
