// The composition window of a gpuikit window on Linux (composition_window.h).
//
// The X server delivers a key to the focus window, and to the window under the pointer or its nearest ancestor that selects the key
// only when that window lies inside the focus window; otherwise the key goes to the focus window alone (DeliverFocusedEvent of
// dix/events.c). The X input focus therefore lies on windows that hold no window under the pointer: the focus proxy of GPUI for
// the workbench, as XEmbed keeps the focus on a focus proxy of the topmost toolkit and GDK on the focus window of each top-level
// window, and the composition window for a view, which holds only windows of GDK. GPUI owns the proxy, reads its keys on its own
// connection and moves the focus to the target that the library names.
#include "composition_window.h"

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/extensions/XInput2.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "application_log.h"
#include "input_virtual.h"
#include "main_thread_linux.h"
#include "menu_bar.h"
#include "observe_glib.h"
#include "webview_geometry.h"
#include "window_facts_linux.h"
#include "workbench_presses_linux.h"

// The record of one composition window: the GtkWindow, the X window of GPUI, the X window of the GtkWindow, the focus proxy of
// GPUI, the target of the keyboard that the property of the GPUI window names, whether the window maps without a focus widget,
// which the show of GTK would give it, and whether the GPUI window has the focus as GDK counts the focus of a toplevel (gpuiChanged).
typedef struct {
    GtkWindow *window;
    Window gpui;
    Window own;
    Window proxy;
    Window target;
    bool mapsUnfocused;
    bool hasFocus;
} compositionWindow;

static const char *const recordKey = "sp-composition-window";
// The data key that marks the GdkWindow of a GPUI window whose size the library follows.
static const char *const gpuiWatchKey = "sp-composition-gpui";
// The records by the X window of GPUI. A filter of GDK finds its record here by the window of its event, so a filter that outlives a
// record finds none.
static GHashTable *byWindow;

static Display *xdisplay(void) { return GDK_DISPLAY_XDISPLAY(gdk_display_get_default()); }

static char *failureText(const char *format, unsigned long window) {
    char text[160];
    snprintf(text, sizeof text, format, window);
    return strdup(text);
}

static compositionWindow *recordOf(Window window) {
    return byWindow ? g_hash_table_lookup(byWindow, GSIZE_TO_POINTER(window)) : NULL;
}

// The property of the GPUI window that names the target of the keyboard, which GPUI reads.
static Atom targetProperty(void) { return XInternAtom(xdisplay(), "_GPUI_FOCUS_TARGET", False); }

// Names target, the proxy or the composition window of record, as the target of the keyboard in the property of the GPUI window.
// GPUI moves the X input focus to it while the focus lies in the GPUI window (composition_window.h).
static void nameTarget(compositionWindow *record, Window target) {
    // silent: the property names target already.
    if (record->target == target) return;
    GdkDisplay *display = gdk_display_get_default();
    unsigned long value = target;
    gdk_x11_display_error_trap_push(display);
    XChangeProperty(xdisplay(), record->gpui, targetProperty(), XA_WINDOW, 32, PropModeReplace, (unsigned char *)&value, 1);
    // The pop of the trap waits for the answer of the X server, so GPUI reads the change without a wait for the next flush of GDK.
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0) {
        char text[128];
        snprintf(text, sizeof text, "the X server refused the target of the keyboard of window 0x%lx with error %d", record->gpui, code);
        sp_log_error("composition keyboard", text);
        return;
    }
    record->target = target;
}

// The target of the keyboard of record: the composition window while it is mapped and has a focus widget, the proxy otherwise. The
// X server refuses the focus for a window that is not viewable, and returns the focus of an unmapped composition window to the GPUI
// window (RevertToParent).
static void nameCurrentTarget(compositionWindow *record) {
    GtkWidget *widget = GTK_WIDGET(record->window);
    bool view = gtk_widget_get_mapped(widget) && gtk_window_get_focus(record->window) != NULL;
    nameTarget(record, view ? record->own : record->proxy);
}

// The GtkWindow follows the size of its GPUI window, in the units of GDK, the X pixels divided by the scale of the display.
static void followSize(const compositionWindow *record, int width, int height) {
    int scale = gdk_window_get_scale_factor(gtk_widget_get_window(GTK_WIDGET(record->window)));
    gtk_window_resize(record->window, MAX(width / scale, 1), MAX(height / scale, 1));
}

// Whether the input focus of the X server lies in the GPUI window of window: on that window, on the proxy or on the composition
// window. Sets *focused; returns false and writes the failure to the application log when the X server answers a read with an error.
static bool gpuiFocused(GtkWindow *window, bool *focused) {
    char *failure = NULL;
    if (sp_window_top_focused(window, focused, &failure)) return true;
    sp_log_error("composition keyboard", failure);
    free(failure);
    return false;
}

// The composition window is active while its GPUI window has the focus (hasFocus), as the window of a view on macOS stays the key
// window while GPUI is the first responder: WebKitGTK takes the active state of its web views from the focus changes of their
// toplevel (ToplevelWindow.cpp), and GDK gives the composition window a focus change only for the focus on the composition window
// itself. The library gives it the focus change in, made in the process, when the GPUI window gets the focus, and the focus change
// out when the GPUI window loses it, unless the composition window is the virtual key window; a virtual key window of the
// application ends when the GPUI window gets the focus.
static void followFocus(compositionWindow *record) {
    bool focused = record->hasFocus;
    // The end of a virtual key window gives another window a focus change out, whose handlers run in this call and can destroy
    // the composition window, which frees record; the reference keeps the window, and its record is read again.
    GtkWindow *window = g_object_ref(record->window);
    bool active = gtk_window_is_active(window);
    if (focused) {
        sp_input_virtual_end_by_focus(window);
        if (!active && g_object_get_data(G_OBJECT(window), recordKey)) sp_input_virtual_focus(window, true);
    } else if (active && !sp_input_virtual_is(window)) {
        sp_input_virtual_focus(window, false);
    }
    g_object_unref(window);
}

// GDK gives the composition window a focus change out when the focus moves from it to the proxy or to the GPUI window, where the
// window stays active (followFocus), and when the focus or a keyboard grab of another window takes it out of the GPUI window. The
// handler, which runs before the handler of GtkWindow and those of WebKitGTK, stops each such change while the GPUI window has the
// focus, so the web views keep their active state without a change out and in. The X server sends the change of a window before
// those of its ancestors, so at a focus or a grab that leaves the GPUI window the change of the GPUI window follows and gives the
// composition window the change out that the handler stopped (followFocus). A focus change made in the process passes.
static gboolean focusOutKept(GtkWidget *widget, GdkEventFocus *event, gpointer data) {
    (void)event;
    (void)data;
    const compositionWindow *record = g_object_get_data(G_OBJECT(widget), recordKey);
    return !sp_input_virtual_delivering() && record && record->hasFocus;
}

bool sp_composition_window_key(GtkWindow *window) {
    const compositionWindow *record = window ? g_object_get_data(G_OBJECT(window), recordKey) : NULL;
    return record && record->hasFocus;
}

// GDK also makes a toplevel active by the pointer focus (has_pointer_focus) while the focus lies on PointerRoot or on the root
// window and the pointer lies in the toplevel, because the X server then delivers the keys to the window under the pointer. The
// library counts no pointer focus of the GPUI window: GPUI selects the keys only on its proxy, which lies outside the visible
// window, so the pointer focus gives the workbench no key, and the composition window, a toplevel of GDK, holds its own pointer
// focus while the pointer lies over a view.
bool sp_composition_window_focus_counted(int detail) {
    return detail == XINotifyAncestor || detail == XINotifyVirtual || detail == XINotifyNonlinear ||
           detail == XINotifyNonlinearVirtual;
}

static GdkFilterReturn gpuiChanged(GdkXEvent *xevent, GdkEvent *event, gpointer data) {
    (void)event;
    (void)data;
    XEvent *x = xevent;
    // GDK selects GDK_FOCUS_CHANGE_MASK of a foreign window as XI_FocusIn and XI_FocusOut of XInput 2. The GPUI window receives a
    // focus event when the focus enters or leaves it and when it moves between the window and the proxy or the composition window,
    // and none when it moves between the proxy and the composition window, whose GDK focus change focusOutKept reads.
    // The GPUI window has the focus as GDK counts the focus of a toplevel (_gdk_device_manager_core_handle_focus of
    // gdkdevicemanager-core-x11.c in GTK 3.24.41): a change with the detail Ancestor, Virtual, Nonlinear or NonlinearVirtual gives
    // the focus at a change in and takes it at a change out, whatever its mode, except the mode WhileGrabbed of a change during a
    // grab (sp_composition_window_focus_counted); a change with the detail Inferior moves the focus inside the window, and one with
    // the detail Pointer or PointerRoot concerns the pointer focus. So a keyboard grab of another window takes the
    // focus at its change out with the mode Grab and gives it back at the change in with the mode Ungrab, and a change of the focus
    // during the grab changes nothing.
    if (x->type == GenericEvent && x->xcookie.data &&
        (x->xcookie.evtype == XI_FocusIn || x->xcookie.evtype == XI_FocusOut)) {
        const XIFocusInEvent *focus = x->xcookie.data;
        compositionWindow *record = recordOf(focus->event);
        if (!record) return GDK_FILTER_CONTINUE;
        if (sp_composition_window_focus_counted(focus->detail) && focus->mode != XINotifyWhileGrabbed)
            record->hasFocus = x->xcookie.evtype == XI_FocusIn;
        followFocus(record);
        return GDK_FILTER_CONTINUE;
    }
    if (x->type != ConfigureNotify) return GDK_FILTER_CONTINUE;
    const compositionWindow *record = recordOf(x->xconfigure.window);
    if (record && record->gpui == x->xconfigure.window) followSize(record, x->xconfigure.width, x->xconfigure.height);
    return GDK_FILTER_CONTINUE;
}

// A focus widget of the composition window takes the keyboard to GTK, and its removal (focusWorkbenchNow, the destroy or the hide of
// the widget) gives it to the workbench.
static void focusWidgetSet(GtkWindow *window, GtkWidget *widget, gpointer data) {
    (void)widget;
    (void)data;
    compositionWindow *record = g_object_get_data(G_OBJECT(window), recordKey);
    // silent: the focus widget that the show of GTK picks is removed when the show ends (windowShown).
    if (!record || record->mapsUnfocused) return;
    nameCurrentTarget(record);
}

// The show of a GtkWindow maps it and then gives the first widget that takes the keyboard the focus when the window has no focus
// widget (gtk_window_show of gtkwindow.c). The map records whether the window has none, so the end of the show removes the widget
// that GTK picked: a view takes the keyboard only when it asks for it.
static void windowMapped(GtkWidget *widget, gpointer data) {
    (void)data;
    compositionWindow *record = g_object_get_data(G_OBJECT(widget), recordKey);
    if (record) record->mapsUnfocused = gtk_window_get_focus(GTK_WINDOW(widget)) == NULL;
}

static void windowShown(GtkWidget *widget, gpointer data) {
    (void)data;
    compositionWindow *record = g_object_get_data(G_OBJECT(widget), recordKey);
    if (!record) return;
    if (record->mapsUnfocused) gtk_window_set_focus(GTK_WINDOW(widget), NULL);
    record->mapsUnfocused = false;
    nameCurrentTarget(record);
    followFocus(record);
}

static void windowUnmapped(GtkWidget *widget, gpointer data) {
    (void)data;
    compositionWindow *record = g_object_get_data(G_OBJECT(widget), recordKey);
    if (record) nameCurrentTarget(record);
}

static void windowDestroyed(GtkWidget *widget, gpointer data) {
    (void)data;
    compositionWindow *record = g_object_steal_data(G_OBJECT(widget), recordKey);
    if (!record) return;
    g_hash_table_remove(byWindow, GSIZE_TO_POINTER(record->gpui));
    // Without the property GPUI takes the proxy as the target. The framework destroys the composition window before the GPUI
    // window, so the X server knows the GPUI window here.
    GdkDisplay *display = gdk_display_get_default();
    gdk_x11_display_error_trap_push(display);
    XDeleteProperty(xdisplay(), record->gpui, targetProperty());
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0) {
        char text[128];
        snprintf(text, sizeof text, "the X server kept the target of the keyboard of window 0x%lx with error %d", record->gpui, code);
        sp_log_error("composition keyboard", text);
    }
    g_free(record);
}

// Selects the events of the foreign window xid with mask on the connection of GDK and adds filter, once for each GdkWindow, marked
// with key. The event mask of a connection belongs to that connection, so the selection changes no mask of GPUI. GDK keeps the
// GdkWindow of an X window in its table, and the structure events that gdk_window_set_events selects make GDK forget it at the
// destroy of the X window.
static bool watchForeign(GdkDisplay *display, Window xid, GdkEventMask mask, const char *key, const char *source, const char *target,
    GdkFilterFunc filter) {
    GdkWindow *surface = gdk_x11_window_foreign_new_for_display(display, xid);
    if (!surface) return false;
    bool watched = g_object_get_data(G_OBJECT(surface), key) != NULL;
    if (!watched) {
        gdk_window_set_events(surface, gdk_window_get_events(surface) | mask);
        watched = sp_observe_gdk_filter(source, SP_OBSERVE_COUNT, surface, target, filter, NULL);
        if (watched) g_object_set_data(G_OBJECT(surface), key, GINT_TO_POINTER(1));
    }
    g_object_unref(surface);
    return watched;
}

// Whether the X server knows window, with its parent in *parent and its size in *attributes.
static bool readWindow(GdkDisplay *display, Window window, Window *parent, XWindowAttributes *attributes) {
    if (window == None) return false;
    Window root = None, *children = NULL;
    unsigned int count = 0;
    gdk_x11_display_error_trap_push(display);
    Status read = XGetWindowAttributes(xdisplay(), window, attributes) &&
                  XQueryTree(xdisplay(), window, &root, parent, &children, &count);
    // The trap catches the BadWindow of a window that does not exist, which the status of the read reports.
    gdk_x11_display_error_trap_pop_ignored(display);
    if (children) XFree(children);
    return read;
}

GtkWindow *sp_composition_window_create(unsigned long gpui, unsigned long focusProxy, char **error) {
    *error = NULL;
    GdkDisplay *display = gdk_display_get_default();
    if (!display || !GDK_IS_X11_DISPLAY(display)) {
        *error = strdup("GDK has no X11 display");
        return NULL;
    }
    if (recordOf(gpui)) {
        *error = failureText("the GPUI window 0x%lx has a composition window already", gpui);
        return NULL;
    }
    XWindowAttributes attributes, proxyAttributes;
    Window gpuiParent = None, proxyParent = None;
    if (!readWindow(display, gpui, &gpuiParent, &attributes)) {
        *error = failureText("the X window 0x%lx does not exist on the X display of GDK", gpui);
        return NULL;
    }
    if (!readWindow(display, focusProxy, &proxyParent, &proxyAttributes) || proxyParent != gpui) {
        *error = failureText("the focus proxy 0x%lx is no child window of the GPUI window", focusProxy);
        return NULL;
    }
    if (!watchForeign(display, gpui, GDK_STRUCTURE_MASK | GDK_FOCUS_CHANGE_MASK, gpuiWatchKey, "composition.gpui_window",
            "the size and the focus changes of the GPUI window of a composition window", gpuiChanged)) {
        *error = failureText("GDK reads no size and no focus change of the GPUI window 0x%lx", gpui);
        return NULL;
    }
    GdkWindow *parent = gdk_x11_window_foreign_new_for_display(display, gpui);
    if (!parent) {
        *error = failureText("GDK made no window for the GPUI window 0x%lx", gpui);
        return NULL;
    }

    int scale = gdk_window_get_scale_factor(parent);
    GtkWindow *window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_set_default_size(window, MAX(attributes.width / scale, 1), MAX(attributes.height / scale, 1));
    gtk_window_move(window, 0, 0);
    // GDK creates the GdkWindow of a top-level GtkWindow as a child of the root window, with a frame clock, and GTK registers the
    // GtkWindow as its widget, which receives its events.
    gtk_widget_realize(GTK_WIDGET(window));
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    // No window manager manages a window inside the GPUI window, so none answers the frame synchronization of GDK, which would
    // hold the frame clock after the first frame.
    gdk_x11_window_set_frame_sync_enabled(surface, FALSE);
    // A GdkWindow that GDK created keeps its type and its frame clock in a window that GDK did not create.
    gdk_window_reparent(surface, parent, 0, 0);
    g_object_unref(parent);

    compositionWindow *record = g_new0(compositionWindow, 1);
    *record = (compositionWindow){window, gpui, GDK_WINDOW_XID(surface), focusProxy, None, false};
    if (!byWindow) byWindow = g_hash_table_new(NULL, NULL);
    g_hash_table_insert(byWindow, GSIZE_TO_POINTER(gpui), record);
    g_object_set_data(G_OBJECT(window), recordKey, record);
    // The GPUI window can hold the focus before the library reads a focus change of it, so the focus of the X server gives the
    // first state; a keyboard grab of another window that already lasts shows in no such read.
    bool focused = false;
    if (gpuiFocused(window, &focused)) record->hasFocus = focused;
    g_signal_connect(window, "destroy", G_CALLBACK(windowDestroyed), NULL);
    // The handlers of map and show run after the class handlers of GtkWindow, which emit both signals before the show gives a
    // widget the focus.
    sp_observe_signal("composition.map", SP_OBSERVE_COUNT, window, "map", G_CALLBACK(windowMapped), NULL, 0);
    sp_observe_signal("composition.show", SP_OBSERVE_COUNT, window, "show", G_CALLBACK(windowShown), NULL, 0);
    sp_observe_signal("composition.unmap", SP_OBSERVE_COUNT, window, "unmap", G_CALLBACK(windowUnmapped), NULL, G_CONNECT_AFTER);
    sp_observe_signal("composition.focus_widget", SP_OBSERVE_COUNT, window, "set-focus", G_CALLBACK(focusWidgetSet), NULL,
                      G_CONNECT_AFTER);
    // The handler runs before the handlers that WebKitGTK connects when the window receives its first web view.
    sp_observe_signal("composition.focus_out", SP_OBSERVE_COUNT, window, "focus-out-event", G_CALLBACK(focusOutKept), NULL, 0);

    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_container_add(GTK_CONTAINER(window), box);
    gtk_box_pack_start(GTK_BOX(box), sp_window_native_view(window), TRUE, TRUE, 0);
    sp_menu_bar_attach(window, GTK_BOX(box));
    gtk_widget_show_all(GTK_WIDGET(window));
    char *presses = NULL;
    if (!sp_workbench_presses_watch(window, focusProxy, &presses)) {
        *error = strdup(presses ? presses : "the presses of the workbench are not observed");
        g_free(presses);
        gtk_widget_destroy(GTK_WIDGET(window));
        return NULL;
    }
    return window;
}

bool sp_composition_window_is(GtkWindow *window) { return window && g_object_get_data(G_OBJECT(window), recordKey) != NULL; }

// The top inset of an open composition window: the call of the framework adapter and its context, which the native view holds
// until it is destroyed.
typedef struct {
    sp_composition_window_inset inset;
    void *context;
    double value;
} insetCall;

static void insetOnWorker(void *data) {
    const insetCall *call = data;
    call->inset(call->context, call->value);
}

static void nativeViewAllocated(GtkWidget *widget, GdkRectangle *allocation, gpointer data) {
    (void)widget;
    insetCall *call = data;
    call->value = allocation->y;
    hostRunOnWorker(insetOnWorker, call);
}

GtkWindow *sp_composition_window_open(unsigned long gpui, sp_composition_window_inset inset, void *context, char **error) {
    unsigned long proxy = None;
    if (!sp_composition_window_focus_proxy(gpui, &proxy, error)) return NULL;
    GtkWindow *window = sp_composition_window_create(gpui, proxy, error);
    if (!window) return NULL;
    GtkWidget *native = sp_window_native_view(window);
    insetCall *call = g_new0(insetCall, 1);
    *call = (insetCall){inset, context, 0};
    g_object_set_data_full(G_OBJECT(native), "sp-composition-inset", call, g_free);
    sp_observe_signal("composition.inset", SP_OBSERVE_COUNT, native, "size-allocate", G_CALLBACK(nativeViewAllocated), call, 0);
    // The window laid out the native view when it showed, before this handler existed, so it lays the view out again, which reports
    // its place below the menu bar.
    gtk_widget_queue_resize(native);
    return window;
}

bool sp_composition_window_close(GtkWindow *window, char **error) {
    *error = NULL;
    if (!sp_composition_window_is(window)) {
        char text[96];
        snprintf(text, sizeof text, "the window %p is no composition window", (void *)window);
        *error = strdup(text);
        return false;
    }
    gtk_widget_destroy(GTK_WIDGET(window));
    return true;
}

bool sp_composition_window_focus_proxy(unsigned long gpui, unsigned long *proxy, char **error) {
    *error = NULL;
    GdkDisplay *display = gdk_display_get_default();
    if (!display || !GDK_IS_X11_DISPLAY(display)) {
        *error = strdup("GDK has no X11 display");
        return false;
    }
    Atom type = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *data = NULL;
    // The trap catches the BadWindow of a window that does not exist, which the status of the read reports.
    gdk_x11_display_error_trap_push(display);
    int read = XGetWindowProperty(xdisplay(), gpui, XInternAtom(xdisplay(), "_GPUI_FOCUS_PROXY", False), 0, 1, False, XA_WINDOW,
        &type, &format, &count, &after, &data);
    gdk_x11_display_error_trap_pop_ignored(display);
    bool named = read == Success && type == XA_WINDOW && format == 32 && count == 1 && data;
    if (named) *proxy = (unsigned long)*(long *)data;
    if (data) XFree(data);
    if (!named) *error = failureText("the X window 0x%lx names no focus proxy in _GPUI_FOCUS_PROXY", gpui);
    return named;
}

// The keyboard of a container window of a web view in a GPUI window (sp_container_window_keyboard): the X window of GPUI, the X
// window of the GtkWindow, and the target of the keyboard that the library named last for each GPUI window, by the X window of
// GPUI. A container window names its own X window and deletes the property, which then names the proxy of GPUI.
typedef struct {
    Window gpui;
    Window own;
} containerKeyboard;

static const char *const containerKeyboardKey = "sp-container-keyboard";
static GHashTable *namedTargets;

static Window namedTargetOf(Window gpui) {
    return namedTargets ? (Window)GPOINTER_TO_SIZE(g_hash_table_lookup(namedTargets, GSIZE_TO_POINTER(gpui))) : None;
}

// Names the X window of record as the target of the keyboard of its GPUI window, or the proxy, by the deletion of the property,
// when named is false and the property names the window of record.
static void containerNamesTarget(const containerKeyboard *record, bool named) {
    Window target = namedTargetOf(record->gpui);
    // silent: the property names the window of record already, or names another target that this window does not hold.
    if (named ? target == record->own : target != record->own) return;
    GdkDisplay *display = gdk_display_get_default();
    gdk_x11_display_error_trap_push(display);
    if (named) {
        unsigned long value = record->own;
        XChangeProperty(xdisplay(), record->gpui, targetProperty(), XA_WINDOW, 32, PropModeReplace, (unsigned char *)&value, 1);
    } else {
        XDeleteProperty(xdisplay(), record->gpui, targetProperty());
    }
    // The pop of the trap waits for the answer of the X server, so GPUI reads the change without a wait for the next flush of GDK.
    int code = gdk_x11_display_error_trap_pop(display);
    if (code != 0) {
        char text[160];
        snprintf(text, sizeof text, "the X server refused the target of the keyboard 0x%lx of window 0x%lx with error %d",
            named ? record->own : None, record->gpui, code);
        sp_log_error("container keyboard", text);
        return;
    }
    if (!namedTargets) namedTargets = g_hash_table_new(NULL, NULL);
    g_hash_table_insert(namedTargets, GSIZE_TO_POINTER(record->gpui), GSIZE_TO_POINTER(named ? record->own : None));
}

// A widget of the container window takes the focus: GTK emits set-focus also for the widget that is the focus widget already while
// the window is not active (_gtk_window_internal_set_focus of gtkwindow.c), as WebKit grabs the focus at a press, so the window
// takes the keyboard of its GPUI window; a removal of the focus widget gives the keyboard to the proxy.
static void containerFocusSet(GtkWindow *window, GtkWidget *widget, gpointer data) {
    (void)data;
    const containerKeyboard *record = g_object_get_data(G_OBJECT(window), containerKeyboardKey);
    if (record) containerNamesTarget(record, widget != NULL && gtk_widget_get_mapped(GTK_WIDGET(window)));
}

static void containerUnmapped(GtkWidget *widget, gpointer data) {
    (void)data;
    const containerKeyboard *record = g_object_get_data(G_OBJECT(widget), containerKeyboardKey);
    if (record) containerNamesTarget(record, false);
}

static void containerDestroyed(GtkWidget *widget, gpointer data) {
    (void)data;
    containerKeyboard *record = g_object_steal_data(G_OBJECT(widget), containerKeyboardKey);
    if (!record) return;
    containerNamesTarget(record, false);
    g_free(record);
}

bool sp_container_window_keyboard(GtkWindow *window, bool named, char **error) {
    *error = NULL;
    if (!GTK_IS_WINDOW(window) || sp_composition_window_is(window)) {
        *error = strdup("the window is no container window of a web view");
        return false;
    }
    containerKeyboard *record = g_object_get_data(G_OBJECT(window), containerKeyboardKey);
    if (!record) {
        GdkDisplay *display = gdk_display_get_default();
        GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
        if (!display || !GDK_IS_X11_DISPLAY(display) || !surface) {
            *error = strdup("the container window has no X window of GDK");
            return false;
        }
        Window own = GDK_WINDOW_XID(surface), gpui = None;
        XWindowAttributes attributes;
        if (!readWindow(display, own, &gpui, &attributes)) {
            *error = failureText("the X server does not know the container window 0x%lx", own);
            return false;
        }
        unsigned long proxy = None;
        char *unnamed = NULL;
        if (!sp_composition_window_focus_proxy(gpui, &proxy, &unnamed)) {
            *error = failureText("the X parent 0x%lx of the container window names no focus proxy in _GPUI_FOCUS_PROXY", gpui);
            free(unnamed);
            return false;
        }
        gulong focusSet = sp_observe_signal("container.focus_widget", SP_OBSERVE_COUNT, window, "set-focus",
            G_CALLBACK(containerFocusSet), NULL, G_CONNECT_AFTER);
        gulong unmapped = sp_observe_signal("container.unmap", SP_OBSERVE_COUNT, window, "unmap", G_CALLBACK(containerUnmapped),
            NULL, G_CONNECT_AFTER);
        if (!focusSet || !unmapped) {
            if (focusSet) g_signal_handler_disconnect(window, focusSet);
            if (unmapped) g_signal_handler_disconnect(window, unmapped);
            *error = strdup("the library observes no focus widget and no unmap of the container window");
            return false;
        }
        record = g_new0(containerKeyboard, 1);
        *record = (containerKeyboard){gpui, own};
        g_object_set_data(G_OBJECT(window), containerKeyboardKey, record);
        g_signal_connect(window, "destroy", G_CALLBACK(containerDestroyed), NULL);
    }
    if (named) containerNamesTarget(record, gtk_widget_get_mapped(GTK_WIDGET(window)) && gtk_window_get_focus(window) != NULL);
    return true;
}
