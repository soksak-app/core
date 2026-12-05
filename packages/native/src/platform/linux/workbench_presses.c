// The presses of the workbench of a gpuikit window on Linux (workbench_presses_linux.h).
#include "workbench_presses_linux.h"

#include <X11/extensions/XInput2.h>
#include <gdk/gdkx.h>

#include "application_log.h"
#include "observe.h"
#include "raw_events_linux.h"
#include "surface_layout_linux.h"
#include "window_keyboard.h"

static const char *const pressSource = "workbench_presses.press";
static const char *const keySource = "workbench_presses.key";

// The composition windows whose presses the library observes, those whose open left press began on the workbench, and the
// composition window of each focus proxy whose key downs the library observes.
static GPtrArray *compositions;
static GHashTable *leftPresses;
static GHashTable *proxies;
static int inputOpcode;

// The X window under the pointer and its ancestors up to the root window, the root window first: the window that the X server
// reports from the root window down (XQueryPointer), which follows the input regions of the windows. Returns false and sets
// *failure when a window of the path ended during the read.
static bool pointerPath(Display *display, GArray *path, char **failure) {
    GdkDisplay *gdkDisplay = gdk_x11_lookup_xdisplay(display);
    Window window = DefaultRootWindow(display);
    gdk_x11_display_error_trap_push(gdkDisplay);
    while (window != None) {
        g_array_append_val(path, window);
        Window root = None, child = None;
        int rootX, rootY, x, y;
        unsigned int mask;
        // silent: a pointer on another screen lies in no window of this screen, which is the answer.
        if (!XQueryPointer(display, window, &root, &child, &rootX, &rootY, &x, &y, &mask)) break;
        window = child;
    }
    int error = gdk_x11_display_error_trap_pop(gdkDisplay);
    if (error != 0) {
        *failure = g_strdup_printf("the X server answered the read of the window under the pointer with error %d", error);
        return false;
    }
    return true;
}

static bool pathHolds(GArray *path, Window window) {
    for (guint index = 0; index < path->len; index++) {
        if (g_array_index(path, Window, index) == window) return true;
    }
    return false;
}

// The X parent of window, the GPUI window of a composition window, or None with *failure when the X server does not answer it.
static Window parentOf(Display *display, Window window, char **failure) {
    Window root = None, parent = None, *children = NULL;
    unsigned int count = 0;
    GdkDisplay *gdkDisplay = gdk_x11_lookup_xdisplay(display);
    gdk_x11_display_error_trap_push(gdkDisplay);
    Status status = XQueryTree(display, window, &root, &parent, &children, &count);
    int error = gdk_x11_display_error_trap_pop(gdkDisplay);
    if (children) XFree(children);
    if (!status || error != 0) {
        *failure = g_strdup_printf("the X server answered the read of the parent of the composition window with error %d", error);
        return None;
    }
    return parent;
}

// The composition window on whose workbench the pointer lies, or NULL.
static GtkWindow *pressedComposition(Display *display) {
    GArray *path = g_array_new(FALSE, FALSE, sizeof(Window));
    char *failure = NULL;
    GtkWindow *found = NULL;
    if (!pointerPath(display, path, &failure)) {
        sp_log_error("workbench press", failure);
        g_free(failure);
        g_array_free(path, TRUE);
        return NULL;
    }
    for (guint index = 0; index < compositions->len && !found; index++) {
        GtkWindow *composition = g_ptr_array_index(compositions, index);
        GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(composition));
        // silent: a composition window that is not mapped is under no pointer.
        if (!surface || !gtk_widget_get_mapped(GTK_WIDGET(composition))) continue;
        Window own = gdk_x11_window_get_xid(surface);
        Window gpui = parentOf(display, own, &failure);
        if (gpui == None) {
            sp_log_error("workbench press", failure);
            g_free(failure);
            failure = NULL;
            continue;
        }
        if (gpui != DefaultRootWindow(display) && pathHolds(path, gpui) && !pathHolds(path, own)) found = composition;
    }
    g_array_free(path, TRUE);
    return found;
}

// Buttons 4 to 7 of X are the steps of a scroll wheel, which press and release at once and are no press.
static bool wheelStep(int detail) { return detail >= 4 && detail <= 7; }

static GdkFilterReturn rawPress(GdkXEvent *native, GdkEvent *event, gpointer data) {
    (void)event;
    (void)data;
    XEvent *xevent = native;
    // A core key down of a focus proxy is a key down of the workbench: the X server delivers it while the focus lies on the proxy.
    if (xevent->type == KeyPress) {
        if (!g_hash_table_contains(proxies, GSIZE_TO_POINTER(xevent->xkey.window))) return GDK_FILTER_CONTINUE;
        sp_observe_delivered(keySource);
        sp_surface_layout_end_by_input();
        return GDK_FILTER_CONTINUE;
    }
    if (xevent->type != GenericEvent || xevent->xcookie.extension != inputOpcode) return GDK_FILTER_CONTINUE;
    int type = xevent->xcookie.evtype;
    if (type != XI_RawButtonPress && type != XI_RawButtonRelease) return GDK_FILTER_CONTINUE;
    // GDK reads the data of a generic event before it runs the filters.
    XIRawEvent *raw = xevent->xcookie.data;
    if (!raw || wheelStep(raw->detail)) return GDK_FILTER_CONTINUE;
    if (type == XI_RawButtonRelease) {
        if (raw->detail != 1) return GDK_FILTER_CONTINUE;
        GList *pressed = g_hash_table_get_keys(leftPresses);
        g_hash_table_remove_all(leftPresses);
        for (GList *item = pressed; item; item = item->next) {
            sp_window_workbench_left_press(item->data, false);
            sp_window_press_released(item->data, false);
        }
        g_list_free(pressed);
        return GDK_FILTER_CONTINUE;
    }
    GtkWindow *composition = pressedComposition(xevent->xcookie.display);
    if (!composition) return GDK_FILTER_CONTINUE;
    sp_observe_delivered(pressSource);
    sp_surface_layout_end_by_input();
    sp_window_keys_pressed(composition);
    if (raw->detail == 1) {
        sp_window_workbench_left_press(composition, true);
        g_hash_table_add(leftPresses, composition);
    }
    return GDK_FILTER_CONTINUE;
}

static gboolean proxyOf(gpointer key, gpointer value, gpointer composition) {
    (void)key;
    return value == composition;
}

static void compositionDestroyed(GtkWidget *widget, gpointer data) {
    (void)data;
    g_ptr_array_remove(compositions, widget);
    g_hash_table_remove(leftPresses, widget);
    g_hash_table_foreach_remove(proxies, proxyOf, widget);
}

// Selects the core key downs of proxy on the connection of GDK, keeping the events that GDK already selected on it, with Xlib and
// not with gdk_window_set_events, which selects the key masks as XInput 2 events (workbench_presses_linux.h).
static bool selectKeys(Display *display, Window proxy, char **failure) {
    GdkDisplay *gdkDisplay = gdk_x11_lookup_xdisplay(display);
    XWindowAttributes attributes;
    gdk_x11_display_error_trap_push(gdkDisplay);
    Status read = XGetWindowAttributes(display, proxy, &attributes);
    if (read) XSelectInput(display, proxy, attributes.your_event_mask | KeyPressMask);
    int error = gdk_x11_display_error_trap_pop(gdkDisplay);
    if (!read || error != 0) {
        *failure =
            g_strdup_printf("the X server answered the selection of the keys of the focus proxy 0x%lx with error %d", proxy, error);
        return false;
    }
    return true;
}

bool sp_workbench_presses_watch(GtkWindow *composition, Window proxy, char **failure) {
    *failure = NULL;
    if (!GTK_IS_WINDOW(composition) || !gtk_widget_get_realized(GTK_WIDGET(composition))) {
        *failure = g_strdup("the composition window is not realized");
        return false;
    }
    if (!compositions) {
        static const int types[] = {XI_RawButtonPress, XI_RawButtonRelease};
        if (!sp_raw_events_select(types, G_N_ELEMENTS(types), &inputOpcode, failure)) return false;
        sp_observe_counter(pressSource, SP_OBSERVE_RECORD, "the presses of the workbench of a composition window");
        sp_observe_counter(keySource, SP_OBSERVE_RECORD, "the key downs of the workbench of a composition window");
        compositions = g_ptr_array_new();
        leftPresses = g_hash_table_new(NULL, NULL);
        proxies = g_hash_table_new(NULL, NULL);
        gdk_window_add_filter(NULL, rawPress, NULL);
    }
    if (g_ptr_array_find(compositions, composition, NULL)) return true;
    if (!selectKeys(GDK_WINDOW_XDISPLAY(gtk_widget_get_window(GTK_WIDGET(composition))), proxy, failure)) return false;
    g_hash_table_insert(proxies, GSIZE_TO_POINTER(proxy), composition);
    g_ptr_array_add(compositions, composition);
    g_signal_connect(composition, "destroy", G_CALLBACK(compositionDestroyed), NULL);
    return true;
}
