// The composition window of a gpuikit window on Linux (packages/native/src/platform/linux/composition_window.h,
// docs/spec/hosts.md#gpuikit-decisions, K2). A client of its own stands for GPUI with the focus proxy of V2: on a connection of its
// own it creates the top-level window and the focus proxy, an InputOnly child window at (-1, -1), selects the keys on the proxy and
// the XInput 2 focus changes on the top-level window, and moves the focus to the proxy with the time of a FocusIn of the top-level
// window that leaves the focus on it. The check judges this stand-in, not GPUI. A second client stands for the window manager: it
// gives the focus to the top-level window as at an activation and to another window as when a person activates that window. The
// library makes the composition window in the top-level window, the check puts a menu bar stand-in above the native view as muda
// puts the menu bar, and an entry in a surface host stands for a view. The keys come from XTEST, as the keys of a person come from
// the X server.
#include "composition_window.h"
#include "host_api_webview.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "webview_geometry.h"
#include "window_keyboard.h"

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/XInput2.h>
#include <X11/extensions/XTest.h>
#include <X11/keysym.h>
#include <gdk/gdkx.h>
#include <glib-unix.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum {
    WIDTH = 640,
    HEIGHT = 480,
    VIEW_X = 100,
    VIEW_Y = 200,
    VIEW_WIDTH = 200,
    VIEW_HEIGHT = 60,
};

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The connection of the GPUI stand-in, its top-level window and focus proxy, the keys that the proxy received and the focus events
// of the top-level window. The connection of the window manager stand-in and the other window that it activates.
static Display *gpui;
static int gpuiInput;
static Window top;
static Window proxy;
static GString *gpuiKeys;
static int topFocusEvents;
static Display *manager;
static Window other;

static Display *library(void) { return GDK_DISPLAY_XDISPLAY(gdk_display_get_default()); }

// Reads the events of the GPUI stand-in: the text of each key press of the proxy, and each focus event of the top-level window. At a
// FocusIn that leaves the focus on the top-level window itself, the stand-in moves the focus to the proxy with the time of the event,
// as V2 makes GPUI do.
static void readGpui(void) {
    while (XPending(gpui)) {
        XEvent event;
        XNextEvent(gpui, &event);
        if (event.type == KeyPress && event.xkey.window == proxy) {
            char text[8] = {0};
            KeySym symbol = NoSymbol;
            if (XLookupString(&event.xkey, text, sizeof text - 1, &symbol, NULL) > 0) g_string_append(gpuiKeys, text);
            continue;
        }
        if (event.type != GenericEvent || event.xcookie.extension != gpuiInput || !XGetEventData(gpui, &event.xcookie)) continue;
        const XIFocusInEvent *focus = event.xcookie.data;
        if ((focus->evtype == XI_FocusIn || focus->evtype == XI_FocusOut) && focus->event == top) {
            topFocusEvents++;
            if (focus->evtype == XI_FocusIn && (focus->mode == XINotifyNormal || focus->mode == XINotifyWhileGrabbed) &&
                (focus->detail == XINotifyAncestor || focus->detail == XINotifyNonlinear || focus->detail == XINotifyInferior))
                XSetInputFocus(gpui, proxy, RevertToParent, focus->time);
        }
        XFreeEventData(gpui, &event.xcookie);
    }
    XFlush(gpui);
}

// The connection of the GPUI stand-in has data: the check reads it, so the source does not stay ready and hold back the sources of
// lower priority, such as the frame clock of GTK.
static gboolean gpuiReadable(gint fd, GIOCondition condition, gpointer data) {
    (void)fd;
    (void)condition;
    (void)data;
    readGpui();
    return G_SOURCE_CONTINUE;
}

static bool gpuiHas(void *text) {
    readGpui();
    return strcmp(gpuiKeys->str, text) == 0;
}

static Window focusOf(void) {
    Window focus = None;
    int revert = 0;
    XGetInputFocus(library(), &focus, &revert);
    return focus;
}

typedef struct {
    Window window;
} focusWait;
static bool focusIs(void *context) { return focusOf() == ((focusWait *)context)->window; }

static void waitFocus(Window window, const char *what) {
    focusWait wait = {window};
    eventWait(what, focusIs, &wait);
}

// The window manager stand-in gives the focus to window, at the current time of the X server.
static void activate(Window window) {
    XSetInputFocus(manager, window, RevertToParent, CurrentTime);
    XSync(manager, False);
}

// The time of the X server: the time of the PropertyNotify of a change of a property of window, which the connection display
// selects. The X server gives no event when its clock advances, so a check that needs a later time reads it again.
static Time serverTime(Display *display, Window window) {
    Atom probe = XInternAtom(display, "SOKSAK_SERVER_TIME", False);
    XChangeProperty(display, window, probe, XA_STRING, 8, PropModeAppend, NULL, 0);
    XEvent event;
    do {
        XWindowEvent(display, window, PropertyChangeMask, &event);
    } while (event.type != PropertyNotify || event.xproperty.atom != probe);
    return event.xproperty.time;
}

// Runs the default main context until it has no source ready, after a round trip of the connection of GDK, so the library has read
// every event that the X server sent it before the round trip.
static void readLibrary(void) {
    XSync(library(), False);
    while (g_main_context_iteration(NULL, FALSE)) {
    }
}

// Types the key of symbol, with the control key when control is true, through XTEST with the pointer at (x, y) of the top-level
// window.
static void type(KeySym symbol, bool control, int x, int y) {
    XWarpPointer(gpui, None, top, 0, 0, 0, 0, x, y);
    KeyCode code = XKeysymToKeycode(gpui, symbol);
    KeyCode controlCode = XKeysymToKeycode(gpui, XK_Control_L);
    if (control) XTestFakeKeyEvent(gpui, controlCode, True, CurrentTime);
    XTestFakeKeyEvent(gpui, code, True, CurrentTime);
    XTestFakeKeyEvent(gpui, code, False, CurrentTime);
    if (control) XTestFakeKeyEvent(gpui, controlCode, False, CurrentTime);
    XSync(gpui, False);
}

static bool entryHas(void *entry) {
    const char **expected = g_object_get_data(G_OBJECT(entry), "expected");
    return strcmp(gtk_entry_get_text(GTK_ENTRY(entry)), *expected) == 0;
}
static void waitEntry(GtkWidget *entry, const char *text, const char *what) {
    g_object_set_data(G_OBJECT(entry), "expected", &text);
    eventWait(what, entryHas, entry);
}

// Whether GTK placed the native view, the second widget, at the height of the menu bar, the first widget.
static bool belowBar(void *widgets) {
    GtkWidget **placed = widgets;
    GtkAllocation bar, native;
    gtk_widget_get_allocation(placed[0], &bar);
    gtk_widget_get_allocation(placed[1], &native);
    return bar.height > 1 && native.y == bar.y + bar.height;
}

static bool allocatedHeight400(void *widget) { return gtk_widget_get_allocated_height(widget) == 400; }

static bool mapped(void *widget) { return gtk_widget_get_mapped(widget); }

static int quits;
static gboolean quit(GtkAccelGroup *group, GObject *acceleratable, guint key, GdkModifierType modifiers, gpointer data) {
    (void)group;
    (void)acceleratable;
    (void)key;
    (void)modifiers;
    (void)data;
    quits++;
    eventWake();
    return TRUE;
}
static bool quitRan(void *count) { return quits >= *(int *)count; }

// The size of window in the X server.
static void sizeOf(Window window, int *width, int *height) {
    XWindowAttributes attributes;
    if (!XGetWindowAttributes(library(), window, &attributes)) {
        fprintf(stderr, "FAIL: the X server gives no attributes of window 0x%lx\n", window);
        exit(1);
    }
    *width = attributes.width;
    *height = attributes.height;
}
typedef struct {
    Window window;
    int width, height;
} sizeWait;
static bool sized(void *context) {
    sizeWait *wait = context;
    int width = 0, height = 0;
    sizeOf(wait->window, &width, &height);
    return width == wait->width && height == wait->height;
}

static Window parentOf(Window window) {
    Window root = None, parent = None, *children = NULL;
    unsigned int count = 0;
    if (!XQueryTree(library(), window, &root, &parent, &children, &count)) return None;
    if (children) XFree(children);
    return parent;
}
// Whether the top-level window holds only the focus proxy.
static bool holdsOnlyProxy(void *data) {
    (void)data;
    XSync(library(), False);
    Window root = None, parent = None, *children = NULL;
    unsigned int count = 0;
    if (!XQueryTree(library(), top, &root, &parent, &children, &count)) return false;
    bool only = count == 1 && children[0] == proxy;
    if (children) XFree(children);
    return only;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    int event = 0, error = 0, major = 0, minor = 0;
    gpui = XOpenDisplay(NULL);
    manager = XOpenDisplay(NULL);
    if (!gpui || !manager || !XTestQueryExtension(gpui, &event, &error, &major, &minor) ||
        !XQueryExtension(gpui, "XInputExtension", &gpuiInput, &event, &error)) {
        fprintf(stderr, "FAIL: the stand-ins open no connection with XTEST and XInput\n");
        return 1;
    }
    int xiMajor = 2, xiMinor = 0;
    if (XIQueryVersion(gpui, &xiMajor, &xiMinor) != Success) {
        fprintf(stderr, "FAIL: the X server has no XInput 2\n");
        return 1;
    }
    gpuiKeys = g_string_new(NULL);
    g_unix_fd_add(ConnectionNumber(gpui), G_IO_IN, gpuiReadable, NULL);
    top = XCreateSimpleWindow(gpui, DefaultRootWindow(gpui), 0, 0, WIDTH, HEIGHT, 0, 0, 0);
    XSelectInput(gpui, top, StructureNotifyMask);
    unsigned char focusMask[XIMaskLen(XI_LASTEVENT)] = {0};
    XISetMask(focusMask, XI_FocusIn);
    XISetMask(focusMask, XI_FocusOut);
    XIEventMask focusSelection = {XIAllMasterDevices, sizeof focusMask, focusMask};
    XISelectEvents(gpui, top, &focusSelection, 1);
    XSetWindowAttributes keys = {.event_mask = KeyPressMask | KeyReleaseMask};
    proxy = XCreateWindow(gpui, top, -1, -1, 1, 1, 0, 0, InputOnly, CopyFromParent, CWEventMask, &keys);
    XMapWindow(gpui, proxy);
    XMapWindow(gpui, top);
    other = XCreateSimpleWindow(manager, DefaultRootWindow(manager), WIDTH, 0, 100, 100, 0, 0, 0);
    XSelectInput(manager, other, PropertyChangeMask);
    XMapWindow(manager, other);
    XSync(gpui, False);
    XSync(manager, False);
    activate(top);
    waitFocus(proxy, "the GPUI stand-in moves the focus to its proxy at the activation");

    char *failure = NULL;
    check(sp_composition_window_create(None, proxy, &failure) == NULL && failure != NULL,
          "a composition window for no X window fails with its reason");
    free(failure);
    failure = NULL;
    check(sp_composition_window_create(top, other, &failure) == NULL && failure != NULL,
          "a composition window whose focus proxy is no child of the GPUI window fails with its reason");
    free(failure);
    failure = NULL;
    GtkWindow *window = sp_composition_window_create(top, proxy, &failure);
    if (!window) {
        fprintf(stderr, "FAIL: the composition window is not created: %s\n", failure ? failure : "(no reason)");
        return 1;
    }
    Window own = GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(window)));
    check(sp_composition_window_is(window), "the library records the composition window");
    check(parentOf(own) == top, "the composition window is a child of the GPUI window");
    check(gdk_window_get_window_type(gtk_widget_get_window(GTK_WIDGET(window))) == GDK_WINDOW_TOPLEVEL,
          "GDK created the window of the composition window as a top-level window");
    sizeWait full = {own, WIDTH, HEIGHT};
    eventWait("the composition window takes the size of the GPUI window", sized, &full);
    check(true, "the composition window has the size of the GPUI window");
    readLibrary();
    check(focusOf() == proxy, "the workbench holds the keyboard of a new composition window");

    GtkWidget *box = gtk_bin_get_child(GTK_BIN(window));
    GtkWidget *native = sp_window_native_view(window);
    check(GTK_IS_BOX(box) && gtk_widget_get_parent(native) == box && sp_window_composition(window) == native,
          "the composition window holds the native view in a vertical box");

    // A menu bar stand-in at the top of the box, as muda packs its bar, with the key of its item as an accelerator of the window.
    GtkWidget *bar = gtk_menu_bar_new();
    GtkWidget *item = gtk_menu_item_new_with_label("Quit");
    gtk_menu_shell_append(GTK_MENU_SHELL(bar), item);
    GtkAccelGroup *accelerators = gtk_accel_group_new();
    gtk_accel_group_connect(accelerators, GDK_KEY_q, GDK_CONTROL_MASK, 0, g_cclosure_new(G_CALLBACK(quit), NULL, NULL));
    gtk_window_add_accel_group(window, accelerators);
    gtk_box_pack_start(GTK_BOX(box), bar, FALSE, FALSE, 0);
    gtk_box_reorder_child(GTK_BOX(box), bar, 0);
    gtk_widget_show_all(bar);

    // The view stand-in: an entry in a surface host of the composition.
    void *surface = main_sp_surface_create((uintptr_t)window);
    GtkWidget *entry = gtk_entry_new();
    gtk_widget_set_size_request(entry, VIEW_WIDTH, VIEW_HEIGHT);
    gtk_fixed_put(GTK_FIXED(sp_surface_native_plane(surface)), entry, 0, 0);
    gtk_widget_show(entry);
    main_webviewSetFrame(surface, VIEW_X, VIEW_Y, VIEW_WIDTH, VIEW_HEIGHT);
    main_webviewSetSurfaceHidden(surface, false);
    eventWait("the view stand-in shows", mapped, entry);
    GtkWidget *placed[2] = {bar, native};
    eventWait("GTK lays out the menu bar above the native view", belowBar, placed);
    GtkAllocation barPlace;
    gtk_widget_get_allocation(bar, &barPlace);
    check(barPlace.y == 0, "the native view starts below the menu bar at the top of the window");
    int overViewX = VIEW_X + VIEW_WIDTH / 2, overViewY = barPlace.height + VIEW_Y + VIEW_HEIGHT / 2;
    int overWorkbenchX = 20, overWorkbenchY = HEIGHT - 20;

    readGpui();
    topFocusEvents = 0;
    type(XK_a, false, overViewX, overViewY);
    eventWait("the proxy receives the key typed over the view", gpuiHas, "a");
    check(strcmp(gtk_entry_get_text(GTK_ENTRY(entry)), "") == 0,
          "a key typed over a view while the workbench holds the keyboard goes to the proxy of GPUI");
    type(XK_b, false, overWorkbenchX, overWorkbenchY);
    eventWait("the proxy receives the key typed over the workbench", gpuiHas, "ab");
    check(true, "a key typed over the workbench while the workbench holds the keyboard goes to the proxy of GPUI");

    gtk_widget_grab_focus(entry);
    waitFocus(own, "the focus moves to the composition window when a view takes the keyboard");
    type(XK_c, false, overWorkbenchX, overWorkbenchY);
    waitEntry(entry, "c", "the view receives the key typed over the workbench");
    readGpui();
    check(strcmp(gpuiKeys->str, "ab") == 0, "a key typed over the workbench while a view holds the keyboard goes to the view");
    int one = 1;
    type(XK_q, true, overWorkbenchX, overWorkbenchY);
    eventWait("the accelerator of the menu runs", quitRan, &one);
    check(true, "an accelerator of the composition window runs while a view holds the keyboard");

    sp_window_focus_workbench(window);
    waitFocus(proxy, "the focus moves to the proxy when the workbench takes the keyboard");
    check(gtk_window_get_focus(window) == NULL, "the composition window has no focus widget while the workbench holds the keyboard");
    type(XK_d, false, overViewX, overViewY);
    eventWait("the proxy receives the key after the move to the workbench", gpuiHas, "abd");
    readGpui();
    check(topFocusEvents == 0, "the moves between the proxy and the composition window send the GPUI window no focus event");

    // A move of the keyboard while another window holds the focus.
    readLibrary();
    activate(other);
    waitFocus(other, "another window takes the focus");
    gtk_widget_grab_focus(entry);
    sp_window_focus_workbench(window);
    gtk_widget_grab_focus(entry);
    readLibrary();
    check(focusOf() == other, "a move of the keyboard takes no focus from another window");

    // An activation while a view holds the keyboard: GPUI moves the focus to its proxy, and the library to the composition window.
    activate(top);
    waitFocus(own, "the activation of the GPUI window gives the focus to the view that holds the keyboard");
    check(true, "the activation gives the focus to the composition window while a view holds the keyboard");

    // The window manager activates another window after the GPUI window, before the library reads the FocusIn of the proxy. The
    // move of the library at that FocusIn takes the time of the event, which is earlier than the activation of the other window,
    // so the X server ignores it.
    activate(other);
    waitFocus(other, "another window takes the focus before the race");
    activate(top);
    XSync(gpui, False);
    readGpui();
    XSync(gpui, False);
    Time moved = serverTime(manager, other);
    Time later = serverTime(manager, other);
    // The X server counts its time in milliseconds; the window manager activates the other window at a later millisecond than the
    // move of GPUI, so the time of the move is earlier than the activation.
    while (later == moved) later = serverTime(manager, other);
    activate(other);
    readLibrary();
    check(focusOf() == other, "a move of the library at a stale FocusIn of the proxy takes no focus from a window activated later");

    activate(other);
    sp_window_focus_workbench(window);
    activate(top);
    waitFocus(proxy, "the activation of the GPUI window gives the focus to the proxy");
    readLibrary();
    check(focusOf() == proxy, "the activation leaves the focus on the proxy while the workbench holds the keyboard");

    // A focus that another client gives to the composition window while it has no focus widget moves to the proxy.
    activate(own);
    waitFocus(proxy, "the focus moves from a composition window without a focus widget to the proxy");
    check(true, "a composition window without a focus widget gives the focus that it receives to the proxy");

    XResizeWindow(gpui, top, 500, 400);
    XSync(gpui, False);
    sizeWait resized = {own, 500, 400};
    eventWait("the composition window follows the size of the GPUI window", sized, &resized);
    eventWait("GTK lays out the composition window in its new size", allocatedHeight400, window);
    check(true, "the composition window follows the size of the GPUI window and GTK lays it out");

    gtk_widget_destroy(GTK_WIDGET(window));
    eventWait("the close of the composition window removes its window from the GPUI window", holdsOnlyProxy, NULL);
    check(true, "the close of the composition window leaves the focus proxy of GPUI");

    XDestroyWindow(gpui, top);
    XDestroyWindow(manager, other);
    XCloseDisplay(gpui);
    XCloseDisplay(manager);
    mainWindowEnd();
    return failures ? 1 : 0;
}
