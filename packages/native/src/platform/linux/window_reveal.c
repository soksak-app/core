// Places a new window, shows it after its first screen is presented, shows a window without taking the input focus from another
// application, and holds the next show for the recording of a new window (window_reveal.h); moves, raises and lowers a window
// (sp_window_move, sp_window_raise and sp_window_lower of window_facts.h), which act on the same top-level window as the placement
// and the show.
#define _GNU_SOURCE
#include "window_reveal.h"
#include "application_log.h"
#include "window_facts.h"
#include "window_facts_linux.h"
#include "window_order.h"

#include <X11/Xatom.h>
#include <X11/Xlib-xcb.h>
#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <math.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <webkit2/webkit2.h>

// Returns a new text that the caller frees with free.
static char *failureText(const char *format, ...) G_GNUC_PRINTF(1, 2);
static char *failureText(const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    char *text = NULL;
    if (vasprintf(&text, format, arguments) < 0) {
        fprintf(stderr, "error: window reveal: no memory for an error text\n");
        abort();
    }
    va_end(arguments);
    return text;
}

// An error that a function without an error channel meets goes to the application log.
static void reportFailure(const char *where, char *failure) {
    sp_log_error(where, failure);
    free(failure);
}

// Sets *top to the X window that stands for window among the windows of the screen, the window that the library places, stacks
// and makes transparent: the X window of a GtkWindow of GDK, or the top-level window that holds a container window
// (sp_window_foreign_top), and *foreign to whether it is the latter. *top is None for a window that is not realized, which has no
// X window and is no container, because wry reparents the GdkWindow of a container after its realize. Returns false and sets
// *failure (freed with free) when the X server answers the read of the window tree with an error.
static bool topLevelOf(GtkWindow *window, Window *top, bool *foreign, char **failure) {
    *top = None;
    *foreign = false;
    GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
    if (native == NULL || !GDK_IS_X11_WINDOW(native)) return true;
    uint32_t foreignTop = 0;
    if (!sp_window_foreign_top(window, &foreignTop, failure)) return false;
    *foreign = foreignTop != 0;
    *top = *foreign ? foreignTop : GDK_WINDOW_XID(native);
    return true;
}

// The child of the root window that holds window, the stacking order of the X server being the order of the children of the root
// window, read through the XCB connection of the Xlib connection of GDK, so an error of the X server, such as for a top-level
// window of another client that it destroyed meanwhile, returns here. Returns None and sets *failure (freed with free) for an
// error.
static Window rootChild(Display *display, Window window, char **failure) {
    XFlush(display);
    uint32_t top = 0;
    if (!sp_window_top(XGetXCBConnection(display), (uint32_t)window, &top, failure)) return None;
    return top;
}

// Sets *front to the top-level window (topLevelOf) of the mapped toplevel window of the application that is highest in the
// stacking order and stands for another top-level window than window, or to None when the application maps no other top-level
// window. The containers of the child web views of one foreign top-level window are one window. Returns false and sets *failure
// (freed with free) when the X server answers a read with an error.
static bool frontmostOther(GtkWindow *window, Display *display, Window root, Window *front, char **failure) {
    *front = None;
    Window own = None;
    bool foreign = false;
    if (!topLevelOf(window, &own, &foreign, failure)) return false;
    Window rootOfRoot, parent, *stack = NULL;
    unsigned int count = 0;
    // The root window exists while the display is open, so the X server answers its tree; Xlib returns zero only for a reply that
    // it could not read.
    if (!XQueryTree(display, root, &rootOfRoot, &parent, &stack, &count)) {
        *failure = failureText("the X server gave no tree of the root window 0x%lx", root);
        return false;
    }
    GList *toplevels = gtk_window_list_toplevels();
    long highest = -1;
    for (GList *item = toplevels; item && *failure == NULL; item = item->next) {
        GtkWidget *other = item->data;
        if (other == GTK_WIDGET(window) || !gtk_widget_get_mapped(other)
            || gtk_window_get_window_type(GTK_WINDOW(other)) != GTK_WINDOW_TOPLEVEL) continue;
        if (!GDK_IS_X11_WINDOW(gtk_widget_get_window(other))) continue;
        Window otherTop = None;
        bool otherForeign = false;
        if (!topLevelOf(GTK_WINDOW(other), &otherTop, &otherForeign, failure)) break;
        if (otherTop == own) continue;
        Window child = rootChild(display, otherTop, failure);
        if (child == None) break;
        for (unsigned int index = 0; index < count; index++) {
            if (stack[index] == child && (long)index > highest) {
                highest = index;
                *front = otherTop;
            }
        }
    }
    g_list_free(toplevels);
    if (stack) XFree(stack);
    return *failure == NULL;
}

// The scale factor of GDK, by which the X server measures the windows in pixels where GDK measures them in its own units.
static int screenScale(GdkScreen *screen) { return gdk_window_get_scale_factor(gdk_screen_get_root_window(screen)); }

// The monitor that holds most of the X window window, and the monitor nearest to its center when no monitor holds a part of it, as
// gdk_display_get_monitor_at_window judges a window of GDK; window can be the top-level window of another client, which has no
// GdkWindow. Returns NULL and sets *failure (freed with free) when the X server gives no geometry of the window.
static GdkMonitor *monitorOf(GdkDisplay *display, GdkScreen *screen, Window window, char **failure) {
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    Window root = GDK_WINDOW_XID(gdk_screen_get_root_window(screen)), rootOfWindow, child;
    int x = 0, y = 0, rootX = 0, rootY = 0;
    unsigned int width = 0, height = 0, border = 0, depth = 0;
    gdk_x11_display_error_trap_push(display);
    Status geometry = XGetGeometry(xdisplay, window, &rootOfWindow, &x, &y, &width, &height, &border, &depth);
    Bool translated = geometry && XTranslateCoordinates(xdisplay, window, root, 0, 0, &rootX, &rootY, &child);
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0 || !geometry || !translated) {
        *failure = failureText("the X server gave no geometry of window 0x%lx (error %d)", window, code);
        return NULL;
    }
    int scale = screenScale(screen);
    GdkRectangle frame = {rootX / scale, rootY / scale, (int)width / scale, (int)height / scale};
    GdkMonitor *best = NULL;
    long bestArea = 0;
    for (int index = 0; index < gdk_display_get_n_monitors(display); index++) {
        GdkMonitor *monitor = gdk_display_get_monitor(display, index);
        GdkRectangle area, part;
        gdk_monitor_get_geometry(monitor, &area);
        if (!gdk_rectangle_intersect(&frame, &area, &part)) continue;
        if ((long)part.width * part.height > bestArea) {
            bestArea = (long)part.width * part.height;
            best = monitor;
        }
    }
    if (best) return best;
    return gdk_display_get_monitor_at_point(display, frame.x + frame.width / 2, frame.y + frame.height / 2);
}

// A reparenting window manager owns the stacking of a client window, so the request goes through XReconfigureWMWindow, which
// configures the window directly when it is a child of the root window and otherwise sends the request to the window manager
// (ICCCM 4.1.5). The function returns zero only when it cannot send that request, for a screen number that the display does not
// have, which no window of the display can give.
static void restack(Display *display, int screen, Window window, Window sibling, int mode) {
    XWindowChanges changes = {.sibling = sibling, .stack_mode = mode};
    if (!XReconfigureWMWindow(display, window, screen, CWStackMode | (sibling != None ? CWSibling : 0), &changes)) {
        fprintf(stderr, "window order: the X server took no stacking request for window 0x%lx\n", window);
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

// Whether a window manager that supports _NET_ACTIVE_WINDOW manages the screen of display, which GDK reads from
// _NET_SUPPORTING_WM_CHECK and _NET_SUPPORTED of the root window and reads again when the check window is destroyed.
static bool activationManaged(GdkDisplay *display) {
    return gdk_x11_screen_supports_net_wm_hint(gdk_display_get_default_screen(display),
        gdk_atom_intern_static_string("_NET_ACTIVE_WINDOW"));
}

// Sets *time to the time of the last event of a person in the top-level window top, _NET_WM_USER_TIME of top (EWMH), which the
// framework of the window sets from the presses and keys that it reads, as GPUI does for its windows
// (docs/spec/hosts.md#gpuikit-decisions, V2), and returns whether top has it. GDK reads no event of a window of another client, so
// its own user time does not follow them. The time 0 is a valid X time, so the absence of the property is the result, not a time.
static bool topUserTime(GdkDisplay *display, Window top, guint32 *time) {
    Atom type = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *data = NULL;
    gdk_x11_display_error_trap_push(display);
    int read = XGetWindowProperty(GDK_DISPLAY_XDISPLAY(display), top,
        gdk_x11_get_xatom_by_name_for_display(display, "_NET_WM_USER_TIME"), 0, 1, False, XA_CARDINAL, &type, &format, &count,
        &after, &data);
    // silent: a window that the X server no longer knows has no user time, and the request that follows reports it.
    gdk_x11_display_error_trap_pop_ignored(display);
    bool found = read == Success && type == XA_CARDINAL && format == 32 && count == 1;
    if (found) *time = (guint32)*(unsigned long *)data;
    if (data) XFree(data);
    return found;
}

// Whether the X time a is later than b; the X server counts its time in 32 bits, which wrap.
static bool timeLater(guint32 a, guint32 b) { return (gint32)(a - b) > 0; }

// The time with which the show asks a window manager for the input focus of the foreign top-level window top: the later of the
// user time of GDK and the user time of top, because a window manager may refuse a request whose time precedes the last event of
// a person, and GDK reads no event of top. GDK keeps its user time 0 until it reads a press or a key, as
// gdk_x11_window_set_user_time takes 0 for no time, so either time alone stands when the other is absent.
static guint32 showTime(GdkDisplay *display, Window top) {
    guint32 time = gdk_x11_display_get_user_time(display), topTime = 0;
    if (!topUserTime(display, top, &topTime)) return time;
    return time == 0 || timeLater(topTime, time) ? topTime : time;
}

// Gives the foreign top-level window top the input focus from the X server with time and leaves its place in the stacking order.
// The request runs inside a trap of X errors, so the error of a window that its client destroyed after the library read it ends no
// process. Sets *serial, when serial is not NULL, to the serial of the request on the connection of GDK. Returns false and sets
// *failure (freed with free) when the X server refuses the request.
static bool setTopFocus(GdkDisplay *display, Window top, guint32 time, unsigned long *serial, char **failure) {
    gdk_x11_display_error_trap_push(display);
    // XNextRequest, not the macro NextRequest: with XCB the macro returns the counter that Xlib keeps, which lags the requests
    // sent through XCB on the same connection, such as the reads of sp_window_foreign_top, until a call of XNextRequest updates it.
    if (serial) *serial = XNextRequest(GDK_DISPLAY_XDISPLAY(display));
    XSetInputFocus(GDK_DISPLAY_XDISPLAY(display), top, RevertToParent, time);
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0) {
        *failure = failureText("the X server refused SetInputFocus for the top-level window 0x%lx with error %d", top, code);
        return false;
    }
    return true;
}

// Raises the foreign top-level window top inside a trap of X errors, as setTopFocus gives the focus. Returns false and sets
// *failure (freed with free) when the X server refuses the request.
static bool raiseTop(GdkDisplay *display, Window top, char **failure) {
    gdk_x11_display_error_trap_push(display);
    XRaiseWindow(GDK_DISPLAY_XDISPLAY(display), top);
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0) {
        *failure = failureText("the X server refused RaiseWindow for the top-level window 0x%lx with error %d", top, code);
        return false;
    }
    return true;
}

bool sp_window_focus_top(GdkDisplay *display, unsigned long top, guint32 time, char **failure) {
    *failure = NULL;
    if (!activationManaged(display)) return raiseTop(display, top, failure) && setTopFocus(display, top, time, NULL, failure);
    GdkWindow *surface = gdk_x11_window_foreign_new_for_display(display, top);
    if (!surface) {
        *failure = failureText("GDK made no window for the top-level window 0x%lx", top);
        return false;
    }
    gdk_window_focus(surface, time);
    g_object_unref(surface);
    return true;
}

// Sets *unfocused to whether no window holds the input focus of the X server for the keys of the top-level window top: the focus
// is None, or it is PointerRoot or the root window while the pointer lies over no child of the root window or over top. The X
// server keeps PointerRoot when no window manager or client set the focus, and leaves the focus on the root window when a focused
// top-level window whose revert mode is RevertToParent, as GDK and GPUI set it, goes away; in both the X server delivers each key
// to the window under the pointer (DeliverFocusedEvent of dix/events.c), so the keyboard belongs to the client of that window.
static void focusUnset(GdkDisplay *display, Window top, bool *unfocused) {
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    Window screenRoot = GDK_WINDOW_XID(gdk_screen_get_root_window(gdk_display_get_default_screen(display)));
    Window focus = None;
    int revert = 0;
    XGetInputFocus(xdisplay, &focus, &revert);
    if (focus != PointerRoot && focus != screenRoot) {
        *unfocused = focus == None;
        return;
    }
    Window root = None, child = None;
    int rootX = 0, rootY = 0, x = 0, y = 0;
    unsigned int mask = 0;
    // The pointer lies on another screen when XQueryPointer returns False; no window of this screen then takes its keys.
    bool here = XQueryPointer(xdisplay, screenRoot, &root, &child, &rootX, &rootY, &x, &y, &mask);
    *unfocused = !here || child == None || child == top;
}

bool sp_window_focus_foreign_top(GtkWindow *window, guint32 time, unsigned long *serial, char **failure) {
    uint32_t top = 0;
    if (!sp_window_foreign_top(window, &top, failure)) return false;
    if (top == 0) {
        *failure = failureText("the window has no foreign top-level window");
        return false;
    }
    return setTopFocus(gtk_widget_get_display(GTK_WIDGET(window)), top, time, serial, failure);
}

// Sets *mapped to whether the X window window is mapped. Returns false and sets *failure (freed with free) when the X server gives
// no attributes of the window.
static bool windowMapped(GdkDisplay *display, Window window, bool *mapped, char **failure) {
    XWindowAttributes attributes;
    gdk_x11_display_error_trap_push(display);
    Status read = XGetWindowAttributes(GDK_DISPLAY_XDISPLAY(display), window, &attributes);
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0 || !read) {
        *failure = failureText("the X server gave no attributes of window 0x%lx (error %d)", window, code);
        return false;
    }
    *mapped = attributes.map_state != IsUnmapped;
    return true;
}

// The hold of the next show (sp_window_show_hold_next): set while it waits for a show, and the held window with the handler of its
// destroy once a show was held. Only the main thread reads and changes it.
static struct {
    bool set;
    sp_window_held held;
    void *context;
    GtkWindow *window;
    gulong destroyHandler;
} showHold;

static void heldDestroyed(GtkWidget *widget, gpointer data) {
    (void)data;
    g_signal_handler_disconnect(widget, showHold.destroyHandler);
    showHold.destroyHandler = 0;
    g_object_unref(showHold.window);
    showHold.window = NULL;
}

bool sp_window_show_hold_next(sp_window_held held, void *context) {
    if (showHold.set || showHold.window) return false;
    showHold.set = true;
    showHold.held = held;
    showHold.context = context;
    return true;
}

GtkWindow *sp_window_show_release_held(void) {
    showHold.set = false;
    GtkWindow *window = showHold.window;
    if (!window) return NULL;
    g_signal_handler_disconnect(window, showHold.destroyHandler);
    showHold.destroyHandler = 0;
    showHold.window = NULL;
    sp_window_show(window);
    gdk_display_sync(gtk_widget_get_display(GTK_WIDGET(window)));
    return window;
}

void sp_window_show(GtkWindow *window) {
    // The handle 0 names no window: a framework can show a window before it exists, and the show has nothing to put on screen.
    if (!window) return;
    GtkWidget *widget = GTK_WIDGET(window);
    if (showHold.set && !gtk_widget_get_mapped(widget)) {
        showHold.set = false;
        showHold.window = g_object_ref(window);
        showHold.destroyHandler = g_signal_connect(window, "destroy", G_CALLBACK(heldDestroyed), NULL);
        showHold.held(showHold.context, window);
        return;
    }
    GdkDisplay *display = gtk_widget_get_display(widget);
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    showMainWebview(window);
    Window top = None;
    bool foreign = false;
    char *failure = NULL;
    if (!topLevelOf(window, &top, &foreign, &failure)) {
        reportFailure("window show", failure);
        return;
    }
    if (sp_application_active()) {
        // gtk_window_present of a hidden window only maps it and leaves the input focus to a window manager, so the window is
        // mapped first and the present of the mapped window raises it and asks for the input focus: through _NET_ACTIVE_WINDOW
        // when a window manager supports it, and from the X server otherwise. A container window is a child window of its
        // top-level window, which the present would raise among the children of that window, so the top-level window is raised and
        // focused instead, without a window manager at the current time of the X server: the user time of GDK precedes the focus
        // changes that GDK did not read, which would make the X server ignore the request.
        gtk_window_set_focus_on_map(window, TRUE);
        gtk_widget_show(widget);
        if (!foreign) gtk_window_present_with_time(window, gdk_x11_display_get_user_time(display));
        else if (!sp_window_focus_top(display, top, activationManaged(display) ? showTime(display, top) : GDK_CURRENT_TIME, &failure))
            reportFailure("window show", failure);
        return;
    }
    // The framework of a container window maps its top-level window itself.
    bool wasMapped = gtk_widget_get_mapped(widget);
    if (foreign && !windowMapped(display, top, &wasMapped, &failure)) {
        reportFailure("window show", failure);
        return;
    }
    GdkScreen *screen = gtk_widget_get_screen(widget);
    Window root = GDK_WINDOW_XID(gdk_screen_get_root_window(screen));
    Window front = None;
    if (!frontmostOther(window, xdisplay, root, &front, &failure)) {
        reportFailure("window show", failure);
        return;
    }
    // The window manager gives no input focus to a window that it maps with this hint (_NET_WM_USER_TIME 0).
    gtk_window_set_focus_on_map(window, FALSE);
    gtk_widget_show(widget);
    Window shown = foreign ? top : GDK_WINDOW_XID(gtk_widget_get_window(widget));
    int number = gdk_x11_screen_get_screen_number(screen);
    if (front != None) restack(xdisplay, number, shown, front, Above);
    else if (!wasMapped) restack(xdisplay, number, shown, None, Below);
    // Without a window manager no window takes the focus that no window holds, and the X server then delivers each key to the
    // window under the pointer, so the framework of the top-level window of a container window, such as GPUI, receives no focus
    // event and routes no key. The show of an application that is not active gives the focus to such a window then, without a
    // raise, which would undo the place that the show gave it; it takes no focus that another window holds and no keyboard of the
    // client of another window under the pointer (focusUnset). The read and the request run inside a grab of the X server, so no
    // focus change of another client comes between them, and the ungrab of GDK flushes the connection.
    if (!foreign || activationManaged(display)) return;
    bool unfocused = false;
    gdk_x11_display_grab(display);
    focusUnset(display, top, &unfocused);
    bool focused = !unfocused || setTopFocus(display, top, GDK_CURRENT_TIME, NULL, &failure);
    gdk_x11_display_ungrab(display);
    if (!focused) reportFailure("window show", failure);
}

bool sp_window_place_new(GtkWindow *window, char **error) {
    *error = NULL;
    GtkWidget *widget = GTK_WIDGET(window);
    GdkDisplay *display = gtk_widget_get_display(widget);
    GdkScreen *screen = gtk_widget_get_screen(widget);
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    Window root = GDK_WINDOW_XID(gdk_screen_get_root_window(screen));
    Window top = None, front = None;
    bool foreign = false;
    if (!topLevelOf(window, &top, &foreign, error) || !frontmostOther(window, xdisplay, root, &front, error)) return false;
    GdkMonitor *monitor = NULL;
    if (front != None) {
        monitor = monitorOf(display, screen, front, error);
        if (!monitor) return false;
    } else {
        monitor = gdk_display_get_primary_monitor(display);
    }
    if (!monitor) {
        *error = strdup("window placement found no monitor");
        return false;
    }
    GdkRectangle area;
    gdk_monitor_get_workarea(monitor, &area);
    if (!foreign) {
        int width = 0, height = 0;
        gtk_window_get_size(window, &width, &height);
        gtk_window_move(window, area.x + (int)floor((area.width - width) / 2.0), area.y + (int)floor((area.height - height) / 2.0));
        return true;
    }
    // gtk_window_move of a container window moves that window inside its parent, so the top-level window is moved instead; a window
    // manager that manages it receives the request and positions its frame with the gravity of the window, as for gtk_window_move.
    int scale = screenScale(screen);
    Window rootOfTop;
    int x = 0, y = 0;
    unsigned int width = 0, height = 0, border = 0, depth = 0;
    gdk_x11_display_error_trap_push(display);
    Status geometry = XGetGeometry(xdisplay, top, &rootOfTop, &x, &y, &width, &height, &border, &depth);
    if (geometry) {
        XMoveWindow(xdisplay, top, (area.x + (int)floor((area.width - (int)width / scale) / 2.0)) * scale,
            (area.y + (int)floor((area.height - (int)height / scale) / 2.0)) * scale);
    }
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0 || !geometry) {
        *error = failureText("the X server did not move the top-level window 0x%lx (error %d)", top, code);
        return false;
    }
    return true;
}

// The X protocol carries the position of a window in 16 bits with a sign.
static bool xCoordinate(double value) { return value >= INT16_MIN && value <= INT16_MAX; }

bool sp_window_move(void *handle, double x, double y) {
    if (handle == NULL || !GTK_IS_WINDOW(handle)) {
        sp_log_error("window move", "the window to move is missing");
        return false;
    }
    GtkWindow *window = handle;
    GdkDisplay *display = gtk_widget_get_display(GTK_WIDGET(window));
    int scale = screenScale(gtk_widget_get_screen(GTK_WIDGET(window)));
    // The position is in screen coordinates, so the window moves to that point plus the origin in the root window.
    int originX = 0, originY = 0;
    char *originFailure = NULL;
    if (!sp_screen_origin(display, &originX, &originY, &originFailure)) {
        reportFailure("window move", originFailure);
        return false;
    }
    x += originX;
    y += originY;
    if (!isfinite(x) || !isfinite(y) || !xCoordinate(round(x) * scale) || !xCoordinate(round(y) * scale)) {
        reportFailure("window move", failureText("the position %g,%g lies outside the coordinates of the X server", x, y));
        return false;
    }
    Window top = None;
    bool foreign = false;
    char *failure = NULL;
    if (!topLevelOf(window, &top, &foreign, &failure)) {
        reportFailure("window move", failure);
        return false;
    }
    // gtk_window_move positions the frame of a window manager with the gravity of the window, which is the top left of the frame
    // for the default gravity, and moves a window that is not realized when GTK realizes it.
    if (!foreign) {
        gtk_window_move(window, (int)round(x), (int)round(y));
        return true;
    }
    // gtk_window_move of a container window moves that window inside its parent, so the top-level window is moved instead; a window
    // manager that manages it receives the request and positions its frame with the gravity of the window.
    gdk_x11_display_error_trap_push(display);
    XMoveWindow(GDK_DISPLAY_XDISPLAY(display), top, (int)round(x) * scale, (int)round(y) * scale);
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0) {
        reportFailure("window move", failureText("the X server did not move the top-level window 0x%lx (error %d)", top, code));
        return false;
    }
    return true;
}

// Sets *top to the top-level window of window (topLevelOf) when it is ordered in: mapped and not iconified, as the X server
// reports for the top-level window of a container window, whose map state GDK does not follow, and a window manager unmaps an
// iconified client window. Returns false and writes the reason to the application log as where otherwise.
static bool orderedIn(void *handle, const char *where, Window *top) {
    if (handle == NULL || !GTK_IS_WINDOW(handle)) {
        sp_log_error(where, "the window is missing");
        return false;
    }
    GtkWindow *window = handle;
    GdkDisplay *display = gtk_widget_get_display(GTK_WIDGET(window));
    bool foreign = false;
    char *failure = NULL;
    if (!topLevelOf(window, top, &foreign, &failure)) {
        reportFailure(where, failure);
        return false;
    }
    bool shown = false;
    if (*top == None) {
        shown = false;
    } else if (foreign) {
        XWindowAttributes attributes;
        gdk_x11_display_error_trap_push(display);
        Status read = XGetWindowAttributes(GDK_DISPLAY_XDISPLAY(display), *top, &attributes);
        int code = gdk_x11_display_error_trap_pop(display);
        if (code != 0 || !read) {
            reportFailure(where, failureText("the X server gave no attributes of window 0x%lx (error %d)", *top, code));
            return false;
        }
        shown = attributes.map_state == IsViewable;
    } else {
        shown = gtk_widget_get_mapped(GTK_WIDGET(window)) &&
            (gdk_window_get_state(gtk_widget_get_window(GTK_WIDGET(window))) &
                (GDK_WINDOW_STATE_ICONIFIED | GDK_WINDOW_STATE_WITHDRAWN)) == 0;
    }
    if (!shown) sp_log_error(where, "the window is not ordered in: it is not realized, not mapped or iconified");
    return shown;
}

// Raising or lowering the top-level window through the window manager changes neither the input focus nor the active window.
bool sp_window_raise(void *handle) {
    Window top = None;
    if (!orderedIn(handle, "window raise", &top)) return false;
    GtkWidget *widget = GTK_WIDGET(handle);
    restack(GDK_DISPLAY_XDISPLAY(gtk_widget_get_display(widget)), gdk_x11_screen_get_screen_number(gtk_widget_get_screen(widget)),
        top, None, Above);
    return true;
}

bool sp_window_lower(void *handle) {
    Window top = None;
    if (!orderedIn(handle, "window lower", &top)) return false;
    GtkWidget *widget = GTK_WIDGET(handle);
    restack(GDK_DISPLAY_XDISPLAY(gtk_widget_get_display(widget)), gdk_x11_screen_get_screen_number(gtk_widget_get_screen(widget)),
        top, None, Below);
    return true;
}

// Sets the opacity of window. A container window (sp_window_foreign_top) takes it as _NET_WM_WINDOW_OPACITY of its foreign
// top-level window, set as GDK sets it for a top-level window of its own: 0xffffffff × opacity, and no property for the opacity 1,
// which is opaque. A compositing manager reads the opacity of a client window from that window, and the container itself keeps no
// opacity. Any other window keeps its opacity through gtk_widget_set_opacity. Returns false and sets *failure (freed with free)
// when the X server answers with an error.
static bool windowOpacity(GtkWindow *window, double opacity, char **failure) {
    Window top = None;
    bool foreign = false;
    if (!topLevelOf(window, &top, &foreign, failure)) return false;
    if (!foreign) {
        gtk_widget_set_opacity(GTK_WIDGET(window), opacity);
        return true;
    }
    GdkDisplay *display = gtk_widget_get_display(GTK_WIDGET(window));
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(display);
    Atom property = gdk_x11_get_xatom_by_name_for_display(display, "_NET_WM_WINDOW_OPACITY");
    gdk_x11_display_error_trap_push(display);
    if (opacity >= 1) {
        XDeleteProperty(xdisplay, top, property);
    } else {
        unsigned long value = (unsigned long)(opacity * 0xffffffffUL);
        XChangeProperty(xdisplay, top, property, XA_CARDINAL, 32, PropModeReplace, (unsigned char *)&value, 1);
    }
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0) {
        *failure = failureText("the X server did not set the opacity of the top-level window 0x%lx (error %d)", top, code);
        return false;
    }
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
    gulong unrealizeHandler;
    gulong destroyHandler;
} windowReveal;

static const char *const revealKey = "sp-window-reveal";

static windowReveal *pendingReveal(GtkWindow *window) { return g_object_get_data(G_OBJECT(window), revealKey); }

// Ends the observations of a reveal and frees it; the data of the window runs it when the reveal is removed from the window.
static void revealFree(gpointer data) {
    windowReveal *reveal = data;
    if (reveal->realizeHandler) g_signal_handler_disconnect(reveal->window, reveal->realizeHandler);
    if (reveal->loadHandler) g_signal_handler_disconnect(reveal->main, reveal->loadHandler);
    if (reveal->mapHandler) g_signal_handler_disconnect(reveal->main, reveal->mapHandler);
    if (reveal->destroyHandler) g_signal_handler_disconnect(reveal->window, reveal->destroyHandler);
    if (reveal->unrealizeHandler) g_signal_handler_disconnect(reveal->main, reveal->unrealizeHandler);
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
    char *failure = NULL;
    if (!windowOpacity(reveal->window, 1, &failure)) reportFailure("window reveal", failure);
    revealEnd(reveal, true);
}

static void revealAfterPaint(windowReveal *reveal);

static void revealMapped(GtkWidget *widget, gpointer data) {
    (void)widget;
    windowReveal *reveal = data;
    g_signal_handler_disconnect(reveal->main, reveal->mapHandler);
    reveal->mapHandler = 0;
    revealAfterPaint(reveal);
}

// The unrealize of the main web view destroys its GdkWindow, and GDK disposes the frame clock of a top-level GdkWindow that it
// destroys, which removes the handlers of the clock. GTK 3 unrealizes a widget in its dispose before it emits destroy, so the destroy
// of the window comes after the clock lost the paint handler. The handler of the unrealize runs before the GdkWindow is destroyed,
// so the reveal ends its paint wait there and waits for the next map of the main web view, which comes with a new GdkWindow.
static void revealUnrealized(GtkWidget *widget, gpointer data) {
    (void)widget;
    windowReveal *reveal = data;
    g_signal_handler_disconnect(reveal->main, reveal->unrealizeHandler);
    reveal->unrealizeHandler = 0;
    g_signal_handler_disconnect(reveal->clock, reveal->paintHandler);
    reveal->paintHandler = 0;
    g_clear_object(&reveal->clock);
    reveal->mapHandler = g_signal_connect(reveal->main, "map", G_CALLBACK(revealMapped), reveal);
}

// Waits for the next after-paint of the frame clock that paints the mapped main web view and asks the clock for a paint, so a frame
// comes also when nothing of the window changed. That is the frame clock of the window.
static void revealAfterPaint(windowReveal *reveal) {
    reveal->clock = g_object_ref(gdk_window_get_frame_clock(gtk_widget_get_window(GTK_WIDGET(reveal->main))));
    reveal->paintHandler = g_signal_connect(reveal->clock, "after-paint", G_CALLBACK(revealPainted), reveal);
    reveal->unrealizeHandler = g_signal_connect(reveal->main, "unrealize", G_CALLBACK(revealUnrealized), reveal);
    gdk_frame_clock_request_phase(reveal->clock, GDK_FRAME_CLOCK_PHASE_PAINT);
}

// The load of the main web view ended: the window is revealed after the next paint of the main web view, which waits for the map of
// the main web view, so for the map of the window.
static void revealLoaded(windowReveal *reveal) {
    if (reveal->loadHandler) {
        g_signal_handler_disconnect(reveal->main, reveal->loadHandler);
        reveal->loadHandler = 0;
    }
    if (gtk_widget_get_mapped(GTK_WIDGET(reveal->main))) revealAfterPaint(reveal);
    else reveal->mapHandler = g_signal_connect(reveal->main, "map", G_CALLBACK(revealMapped), reveal);
}

static void revealLoadChanged(WebKitWebView *view, WebKitLoadEvent event, gpointer data) {
    (void)view;
    if (event == WEBKIT_LOAD_FINISHED) revealLoaded(data);
}

// GTK 3 gives the opacity of a toplevel to its GdkWindow only when the opacity changes while the window is realized, so the
// opacity 0 that was set before the realize is given to the GdkWindow at its realize. A window that is not realized is no container
// window, because wry reparents the GdkWindow of a container after its realize.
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
    if (!windowOpacity(window, 0, error)) return false;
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
