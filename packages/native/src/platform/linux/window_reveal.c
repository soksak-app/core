// Places a new window, shows it after its first screen is presented, and shows a window without taking the input focus from
// another application (window_reveal.h).
#include "window_reveal.h"
#include "window_facts.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <webkit2/webkit2.h>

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

bool sp_window_place_new(GtkWindow *window, char **error) {
    *error = NULL;
    GtkWidget *widget = GTK_WIDGET(window);
    GdkDisplay *display = gtk_widget_get_display(widget);
    GdkScreen *screen = gtk_widget_get_screen(widget);
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    Window root = GDK_WINDOW_XID(gdk_screen_get_root_window(screen));
    Window front = frontmostOther(window, xdisplay, root);
    // gdk_display_get_monitor_at_window gives the monitor that holds most of the window.
    GdkMonitor *monitor = NULL;
    if (front != None) monitor = gdk_display_get_monitor_at_window(display, gdk_x11_window_lookup_for_display(display, front));
    else monitor = gdk_display_get_primary_monitor(display);
    if (!monitor) {
        *error = strdup("window placement found no monitor");
        return false;
    }
    GdkRectangle area;
    gdk_monitor_get_workarea(monitor, &area);
    int width = 0, height = 0;
    gtk_window_get_size(window, &width, &height);
    gtk_window_move(window, area.x + (int)floor((area.width - width) / 2.0), area.y + (int)floor((area.height - height) / 2.0));
    return true;
}

// A waiter of sp_window_after_reveal.
typedef struct {
    sp_window_revealed done;
    void *context;
} revealWaiter;

// The pending reveal of a window, held as data of the GtkWindow from sp_window_reveal_after_load until the reveal or the destroy
// of the window. Each handler is 0 while it is not connected.
typedef struct {
    GtkWindow *window;
    WebKitWebView *main;
    GdkFrameClock *clock;
    GArray *waiters;
    gulong realizeHandler;
    gulong loadHandler;
    gulong mapHandler;
    gulong paintHandler;
    gulong destroyHandler;
} windowReveal;

static const char *const revealKey = "sp-window-reveal";

static windowReveal *pendingReveal(GtkWindow *window) { return g_object_get_data(G_OBJECT(window), revealKey); }

// Ends the observations of a reveal and frees it; the data of the window runs it when the reveal is removed from the window.
static void revealFree(gpointer data) {
    windowReveal *reveal = data;
    if (reveal->realizeHandler) g_signal_handler_disconnect(reveal->window, reveal->realizeHandler);
    if (reveal->loadHandler) g_signal_handler_disconnect(reveal->main, reveal->loadHandler);
    if (reveal->mapHandler) g_signal_handler_disconnect(reveal->window, reveal->mapHandler);
    if (reveal->destroyHandler) g_signal_handler_disconnect(reveal->window, reveal->destroyHandler);
    if (reveal->paintHandler) g_signal_handler_disconnect(reveal->clock, reveal->paintHandler);
    if (reveal->clock) g_object_unref(reveal->clock);
    g_object_unref(reveal->main);
    g_array_unref(reveal->waiters);
    g_free(reveal);
}

// Removes the reveal from its window, then calls its waiters with revealed, so a waiter that asks for the reveal of the window
// again is answered at once.
static void revealEnd(windowReveal *reveal, bool revealed) {
    GArray *waiters = g_array_ref(reveal->waiters);
    g_object_set_data(G_OBJECT(reveal->window), revealKey, NULL);
    for (guint index = 0; index < waiters->len; index++) {
        revealWaiter waiter = g_array_index(waiters, revealWaiter, index);
        waiter.done(waiter.context, revealed);
    }
    g_array_unref(waiters);
}

static void revealPainted(GdkFrameClock *clock, gpointer data) {
    (void)clock;
    windowReveal *reveal = data;
    gtk_widget_set_opacity(GTK_WIDGET(reveal->window), 1);
    revealEnd(reveal, true);
}

// Waits for the next after-paint of the frame clock of the mapped window and asks the clock for a paint, so a frame comes also
// when nothing of the window changed.
static void revealAfterPaint(windowReveal *reveal) {
    reveal->clock = g_object_ref(gtk_widget_get_frame_clock(GTK_WIDGET(reveal->window)));
    reveal->paintHandler = g_signal_connect(reveal->clock, "after-paint", G_CALLBACK(revealPainted), reveal);
    gdk_frame_clock_request_phase(reveal->clock, GDK_FRAME_CLOCK_PHASE_PAINT);
}

static void revealMapped(GtkWidget *widget, gpointer data) {
    (void)widget;
    windowReveal *reveal = data;
    g_signal_handler_disconnect(reveal->window, reveal->mapHandler);
    reveal->mapHandler = 0;
    revealAfterPaint(reveal);
}

// The load of the main web view ended: the window is revealed after its next paint, which waits for its map.
static void revealLoaded(windowReveal *reveal) {
    if (reveal->loadHandler) {
        g_signal_handler_disconnect(reveal->main, reveal->loadHandler);
        reveal->loadHandler = 0;
    }
    if (gtk_widget_get_mapped(GTK_WIDGET(reveal->window))) revealAfterPaint(reveal);
    else reveal->mapHandler = g_signal_connect(reveal->window, "map", G_CALLBACK(revealMapped), reveal);
}

static void revealLoadChanged(WebKitWebView *view, WebKitLoadEvent event, gpointer data) {
    (void)view;
    if (event == WEBKIT_LOAD_FINISHED) revealLoaded(data);
}

// GTK 3 gives the opacity of a toplevel to its GdkWindow only when the opacity changes while the window is realized, so the
// opacity 0 that was set before the realize is given to the GdkWindow at its realize.
static void revealRealized(GtkWidget *widget, gpointer data) {
    windowReveal *reveal = data;
    g_signal_handler_disconnect(reveal->window, reveal->realizeHandler);
    reveal->realizeHandler = 0;
    gdk_window_set_opacity(gtk_widget_get_window(widget), 0);
}

static void revealDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    revealEnd(data, false);
}

bool sp_window_reveal_after_load(GtkWindow *window, char **error) {
    *error = NULL;
    WebKitWebView *main = sp_window_main_webview(window);
    if (!main) {
        *error = strdup("window reveal needs a registered main webview");
        return false;
    }
    if (pendingReveal(window)) return true;
    gtk_widget_set_opacity(GTK_WIDGET(window), 0);
    windowReveal *reveal = g_new0(windowReveal, 1);
    reveal->window = window;
    reveal->main = g_object_ref(main);
    reveal->waiters = g_array_new(FALSE, FALSE, sizeof(revealWaiter));
    g_object_set_data_full(G_OBJECT(window), revealKey, reveal, revealFree);
    reveal->destroyHandler = g_signal_connect(window, "destroy", G_CALLBACK(revealDestroyed), reveal);
    if (!gtk_widget_get_realized(GTK_WIDGET(window))) {
        reveal->realizeHandler = g_signal_connect_after(window, "realize", G_CALLBACK(revealRealized), reveal);
    }
    // A load that ended before this call still has its URI; a web view that loads, or that has not started a load, reports the
    // end of its load through load-changed.
    if (!webkit_web_view_is_loading(main) && webkit_web_view_get_uri(main)) revealLoaded(reveal);
    else reveal->loadHandler = g_signal_connect(main, "load-changed", G_CALLBACK(revealLoadChanged), reveal);
    return true;
}

void sp_window_after_reveal(GtkWindow *window, sp_window_revealed done, void *context) {
    windowReveal *reveal = pendingReveal(window);
    if (!reveal) {
        done(context, true);
        return;
    }
    revealWaiter waiter = {done, context};
    g_array_append_val(reveal->waiters, waiter);
}
