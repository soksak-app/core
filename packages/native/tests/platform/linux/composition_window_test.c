// The composition window of a gpuikit window on Linux (packages/native/src/platform/linux/composition_window.h,
// docs/spec/hosts.md#gpuikit-decisions, K2). A client of its own stands for GPUI with the focus proxy of V2: on a connection of its
// own it creates the top-level window, which takes the focus as ICCCM names the Locally Active model (the input hint and
// WM_TAKE_FOCUS), and the focus proxy, an InputOnly child window at (-1, -1) whose keys it selects and whose XI_FocusIn and
// XI_FocusOut it selects with XISelectEvents, which it names in _GPUI_FOCUS_PROXY of its window. It sets _NET_WM_USER_TIME of its window to the time of each key that it reads. It
// moves the focus to the target of the keyboard that the property _GPUI_FOCUS_TARGET of its window names, the proxy without the
// property: at WM_TAKE_FOCUS with the time of the message, at a change of the property with the time of the last activation while
// the focus lies in its window, and, after the events that it read, at a FocusIn that left the focus on its window itself, inside a
// grab of the X server while the focus still lies there, with the time of the event. The stand-in is a fixture: the check judges
// the library against it, and the patch of the GPUI fork tests the moves of GPUI. A second client stands for the window manager: it
// supports _NET_ACTIVE_WINDOW, sets WM_STATE on the windows that it manages, and activates a window with SetInputFocus and, for the
// GPUI window, WM_TAKE_FOCUS, both with the time of the request or, for a request without a time or with a time later than the
// current time of the X server, the time of the activation. The last part destroys the check window of the window manager, so the X
// server answers the focus requests itself. The library makes the composition window in the top-level window with the menu bar of
// the library above the native view (menu_bar.h), and an entry in a surface host stands for a view. After the close
// of the composition window, two container windows that hold an entry each stand for the wry web views of the page workbench in
// the GPUI window (sp_container_window_keyboard). The keys come from XTEST, as the keys of a person come from the X server.
#include "composition_window.h"
#include "host_api_system.h"
#include "host_api_webview.h"
#include "input_inject.h"
#include "host_callbacks.h"
#include "input_virtual.h"
#include "main_thread_linux.h"
#include "menu_bar.h"
#include "support/event_wait.h"
#include "support/foreign_window.h"
#include "support/main_window.h"
#include "webview_geometry.h"
#include "window_facts_linux.h"
#include "window_keyboard.h"
#include "window_reveal.h"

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

// The connection of the GPUI stand-in, its top-level window and focus proxy, the keys that the proxy received, the focus events of
// the top-level window, the time of the last activation and whether the focus lies in the top-level window.
static Display *gpui;
static int gpuiInput;
static Window top;
static Window proxy;
static GString *gpuiKeys;
static Time activation;
static bool holdsFocus;
// The connection of the window manager stand-in, the other window that it manages, and the last window that a client asked it to
// activate through _NET_ACTIVE_WINDOW.
static Display *manager;
static Window other;
static Window checkWindow;
static Window asked;

static Display *library(void) { return GDK_DISPLAY_XDISPLAY(gdk_display_get_default()); }

static Atom atom(Display *display, const char *name) { return XInternAtom(display, name, False); }

// Whether window holds the property named name, as the connection display reads it.
static bool holds(Display *display, Window window, const char *name) {
    Atom type = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *data = NULL;
    if (XGetWindowProperty(display, window, atom(display, name), 0, 4, False, AnyPropertyType, &type, &format, &count, &after,
            &data) != Success)
        return false;
    if (data) XFree(data);
    return type != None;
}

// The target of the keyboard that the property of the GPUI window names, or None without the property.
static Window namedTarget(Display *display) {
    Atom type = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *data = NULL;
    Window target = None;
    if (XGetWindowProperty(display, top, atom(display, "_GPUI_FOCUS_TARGET"), 0, 1, False, XA_WINDOW, &type, &format, &count,
            &after, &data) == Success && type == XA_WINDOW && format == 32 && count == 1)
        target = *(unsigned long *)data;
    if (data) XFree(data);
    return target;
}

// The stand-in moves the focus to the target, the proxy without the property, with time.
static void gpuiMove(Time time) {
    Window target = namedTarget(gpui);
    XSetInputFocus(gpui, target != None ? target : proxy, RevertToParent, time);
}

// Whether the X time a is later than b; the X server counts its time in 32 bits, which wrap.
static bool timeLater(Time a, Time b) { return (int32_t)(uint32_t)(a - b) > 0; }

// Reads the events of the GPUI stand-in: the text and the time of each key press of the proxy, which it records as
// _NET_WM_USER_TIME of its window, the activations, the changes of the target and the focus events of the top-level window. A
// FocusIn that leaves the focus on the top-level window itself, from a window manager that sends no WM_TAKE_FOCUS or from no
// window manager, waits for the end of the events read: a WM_TAKE_FOCUS among them moves the focus with its time first, and then,
// inside a grab of the X server, the stand-in moves the focus that still lies on the top-level window with the time of the FocusIn.
static Time lastKey;
static void readGpui(void) {
    Time focusedAt = CurrentTime;
    while (XPending(gpui)) {
        XEvent event;
        XNextEvent(gpui, &event);
        if (event.type == KeyPress && event.xkey.window == proxy) {
            char text[8] = {0};
            KeySym symbol = NoSymbol;
            if (XLookupString(&event.xkey, text, sizeof text - 1, &symbol, NULL) > 0) g_string_append(gpuiKeys, text);
            lastKey = event.xkey.time;
            unsigned long time = lastKey;
            XChangeProperty(gpui, top, atom(gpui, "_NET_WM_USER_TIME"), XA_CARDINAL, 32, PropModeReplace, (unsigned char *)&time, 1);
            continue;
        }
        if (event.type == ClientMessage && event.xclient.window == top &&
            event.xclient.message_type == atom(gpui, "WM_PROTOCOLS") &&
            (Atom)event.xclient.data.l[0] == atom(gpui, "WM_TAKE_FOCUS")) {
            Time time = (uint32_t)event.xclient.data.l[1];
            if (timeLater(time, activation)) activation = time;
            gpuiMove(time);
            continue;
        }
        if (event.type == PropertyNotify && event.xproperty.window == top &&
            event.xproperty.atom == atom(gpui, "_GPUI_FOCUS_TARGET")) {
            if (holdsFocus && activation != CurrentTime) gpuiMove(activation);
            continue;
        }
        if (event.type != GenericEvent || event.xcookie.extension != gpuiInput || !XGetEventData(gpui, &event.xcookie)) continue;
        const XIFocusInEvent *focus = event.xcookie.data;
        if ((focus->evtype == XI_FocusIn || focus->evtype == XI_FocusOut) && focus->event == top &&
            (focus->mode == XINotifyNormal || focus->mode == XINotifyWhileGrabbed)) {
            if (focus->detail != XINotifyInferior) holdsFocus = focus->evtype == XI_FocusIn;
            if (focus->evtype == XI_FocusIn &&
                (focus->detail == XINotifyAncestor || focus->detail == XINotifyNonlinear || focus->detail == XINotifyInferior))
                focusedAt = focus->time;
        }
        XFreeEventData(gpui, &event.xcookie);
    }
    if (focusedAt != CurrentTime) {
        XGrabServer(gpui);
        Window focus = None;
        int revert = 0;
        XGetInputFocus(gpui, &focus, &revert);
        if (focus == top) {
            if (timeLater(focusedAt, activation)) activation = focusedAt;
            gpuiMove(focusedAt);
        }
        XUngrabServer(gpui);
    }
    XFlush(gpui);
}

// The window manager stand-in activates window with time: it gives it the focus and, to the GPUI window, sends WM_TAKE_FOCUS.
static void activateAt(Window window, Time time) {
    XSetInputFocus(manager, window, RevertToParent, time);
    if (window == top) {
        XEvent message = {0};
        message.xclient.type = ClientMessage;
        message.xclient.window = top;
        message.xclient.message_type = atom(manager, "WM_PROTOCOLS");
        message.xclient.format = 32;
        message.xclient.data.l[0] = (long)atom(manager, "WM_TAKE_FOCUS");
        message.xclient.data.l[1] = (long)time;
        XSendEvent(manager, top, False, NoEventMask, &message);
    }
    XSync(manager, False);
}

// The time of the X server: the time of the PropertyNotify of a change of a property of the other window, which the window manager
// stand-in selects. The X server gives no event when its clock advances, so a check that needs a later time reads it again.
static Time serverTime(void) {
    Atom probe = atom(manager, "SOKSAK_SERVER_TIME");
    XChangeProperty(manager, other, probe, XA_STRING, 8, PropModeAppend, NULL, 0);
    XEvent event;
    do {
        XWindowEvent(manager, other, PropertyChangeMask, &event);
    } while (event.type != PropertyNotify || event.xproperty.atom != probe);
    return event.xproperty.time;
}

// The window manager stand-in activates window at a time of the X server later than its last activation, as the clicks of a person
// that activate two windows lie at different milliseconds.
static Time lastActivation;
static void activate(Window window) {
    Time time = serverTime();
    while (time <= lastActivation) time = serverTime();
    lastActivation = time;
    activateAt(window, time);
}

// Reads the requests of _NET_ACTIVE_WINDOW and grants each for a window that the stand-in manages with the time of the request, as
// a window manager that passes the time of the event that caused the request; a request without a time or with a time later than
// the current time of the X server takes the current time, because the X server ignores a focus request from the future.
static Time askedTime;
static void readManager(void) {
    while (XPending(manager)) {
        XEvent event;
        XNextEvent(manager, &event);
        if (event.type != ClientMessage || event.xclient.message_type != atom(manager, "_NET_ACTIVE_WINDOW")) continue;
        asked = event.xclient.window;
        askedTime = (uint32_t)event.xclient.data.l[1]; // a 32-bit X time in a long, which Xlib sign-extends
        if (!holds(manager, asked, "WM_STATE")) continue;
        if (askedTime != CurrentTime && !timeLater(askedTime, serverTime())) activateAt(asked, askedTime);
        else activate(asked);
    }
}

// A connection of a stand-in has data: the check reads it, so the source does not stay ready and hold back the sources of lower
// priority, such as the frame clock of GTK.
static gboolean gpuiReadable(gint fd, GIOCondition condition, gpointer data) {
    (void)fd;
    (void)condition;
    (void)data;
    readGpui();
    return G_SOURCE_CONTINUE;
}
static gboolean managerReadable(gint fd, GIOCondition condition, gpointer data) {
    (void)fd;
    (void)condition;
    (void)data;
    readManager();
    return G_SOURCE_CONTINUE;
}

static bool keyRead(void *before) {
    readGpui();
    return lastKey != *(Time *)before;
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

// Runs the connections of the library and of the stand-ins until none has an event left: a round trip of each connection makes
// the X server handle its requests and send their events, and the stand-ins and the default main context read them.
static void settle(void) {
    for (int round = 0; round < 64; round++) {
        XSync(manager, False);
        XSync(gpui, False);
        XSync(library(), False);
        bool read = XPending(manager) || XPending(gpui);
        readManager();
        readGpui();
        while (g_main_context_iteration(NULL, FALSE)) read = true;
        if (!read) return;
    }
    fprintf(stderr, "FAIL: the connections exchange events after 64 rounds\n");
    exit(1);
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

static bool active(void *window) { return gtk_window_is_active(window); }
static bool inactive(void *window) { return !gtk_window_is_active(window); }

// The changes of the active state of the composition window, which WebKitGTK sends to its web views as the active state of the
// window (ToplevelWindow.cpp).
static int activeChanges;
static void activeChanged(GObject *object, GParamSpec *spec, gpointer data) {
    (void)object;
    (void)spec;
    (void)data;
    activeChanges++;
}

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

// The quit item of the menu bar delivers its id through the callback menu_selected.
static int quits;
static void menuSelected(char *id) {
    if (strcmp(id, "quit") == 0) quits++;
    eventWake();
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
// Whether the child lower of the root window lies below the child upper in the stacking order of the X server.
static bool stackedBelow(Window lower, Window upper) {
    Window root = None, parent = None, *children = NULL;
    unsigned int count = 0;
    if (!XQueryTree(library(), DefaultRootWindow(library()), &root, &parent, &children, &count)) return false;
    int lowerAt = -1, upperAt = -1;
    for (unsigned int i = 0; i < count; i++) {
        if (children[i] == lower) lowerAt = (int)i;
        if (children[i] == upper) upperAt = (int)i;
    }
    if (children) XFree(children);
    return lowerAt >= 0 && upperAt >= 0 && lowerAt < upperAt;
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

// The installed worker runs each task on the calling thread and records that a task of the worker runs.
static bool inWorkerTask;
static void worker(sp_main_thread_task task, void *context) {
    inWorkerTask = true;
    task(context);
    inWorkerTask = false;
}
static void mainThread(sp_main_thread_task task, void *context) { task(context); }

// The top insets that the composition window reports: their count, whether each came in a task of the worker, and the last one.
typedef struct {
    int count;
    bool onWorker;
    double last;
} insets;
static void insetReported(void *context, double inset) {
    insets *seen = context;
    seen->count++;
    seen->onWorker = inWorkerTask;
    seen->last = inset;
    eventWake();
}
static insets reportedInsets;
static bool insetIs(void *context) {
    const double *expected = context;
    return reportedInsets.count > 0 && reportedInsets.last == *expected;
}

// The result of an activation of sp_input_activate, -1 while it runs.
static int activated = -1;
static void activationDone(void *context, sp_activate_result result, const char *frontmost) {
    (void)context;
    (void)frontmost;
    activated = result;
    eventWake();
}
static bool activationEnded(void *data) {
    (void)data;
    return activated >= 0;
}

// Makes the stand-in of the window manager a window manager that supports _NET_ACTIVE_WINDOW (EWMH), before GDK reads the root
// window, and selects the requests that clients send to the root window.
static void startManager(void) {
    Window root = DefaultRootWindow(manager);
    checkWindow = XCreateSimpleWindow(manager, root, -10, -10, 1, 1, 0, 0, 0);
    XChangeProperty(manager, checkWindow, atom(manager, "_NET_SUPPORTING_WM_CHECK"), XA_WINDOW, 32, PropModeReplace,
        (unsigned char *)&checkWindow, 1);
    XChangeProperty(manager, root, atom(manager, "_NET_SUPPORTING_WM_CHECK"), XA_WINDOW, 32, PropModeReplace,
        (unsigned char *)&checkWindow, 1);
    Atom supported = atom(manager, "_NET_ACTIVE_WINDOW");
    XChangeProperty(manager, root, atom(manager, "_NET_SUPPORTED"), XA_ATOM, 32, PropModeReplace, (unsigned char *)&supported, 1);
    XSelectInput(manager, root, SubstructureNotifyMask);
    XSync(manager, False);
}

// The stand-in of the window manager manages window: it sets WM_STATE NormalState on it.
static void manage(Window window) {
    long state[2] = {NormalState, None};
    Atom name = atom(manager, "WM_STATE");
    XChangeProperty(manager, window, name, name, 32, PropModeReplace, (unsigned char *)state, 2);
    XSync(manager, False);
}

int main(int argc, char **argv) {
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
    // The focus and the place of the pointer at the start, which the check restores at its end.
    Window startFocus = None, pointerRoot = None, pointerChild = None;
    int startRevert = RevertToPointerRoot, startPointerX = 0, startPointerY = 0, pointerX = 0, pointerY = 0;
    unsigned int pointerMask = 0;
    XGetInputFocus(manager, &startFocus, &startRevert);
    if (!XQueryPointer(manager, DefaultRootWindow(manager), &pointerRoot, &pointerChild, &startPointerX, &startPointerY, &pointerX,
            &pointerY, &pointerMask)) {
        fprintf(stderr, "FAIL: the pointer lies on another screen at the start\n");
        return 1;
    }
    startManager();
    mainWindowStart(&argc, &argv);
    hostInstallMainThread(worker, mainThread);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    callbacks.menu_selected = menuSelected;
    if (sp_host_callbacks_install(&callbacks) != NULL) {
        fprintf(stderr, "FAIL: the callback table does not install\n");
        return 1;
    }
    gpuiKeys = g_string_new(NULL);
    g_unix_fd_add(ConnectionNumber(gpui), G_IO_IN, gpuiReadable, NULL);
    g_unix_fd_add(ConnectionNumber(manager), G_IO_IN, managerReadable, NULL);

    top = XCreateSimpleWindow(gpui, DefaultRootWindow(gpui), 0, 0, WIDTH, HEIGHT, 0, 0, 0);
    XSelectInput(gpui, top, StructureNotifyMask | PropertyChangeMask);
    Atom protocols[] = {atom(gpui, "WM_TAKE_FOCUS")};
    XSetWMProtocols(gpui, top, protocols, 1);
    XWMHints *hints = XAllocWMHints();
    hints->flags = InputHint;
    hints->input = True;
    XSetWMHints(gpui, top, hints);
    XFree(hints);
    unsigned char focusMask[XIMaskLen(XI_LASTEVENT)] = {0};
    XISetMask(focusMask, XI_FocusIn);
    XISetMask(focusMask, XI_FocusOut);
    XIEventMask focusSelection = {XIAllMasterDevices, sizeof focusMask, focusMask};
    XISelectEvents(gpui, top, &focusSelection, 1);
    XSetWindowAttributes keys = {.event_mask = KeyPressMask | KeyReleaseMask};
    proxy = XCreateWindow(gpui, top, -1, -1, 1, 1, 0, 0, InputOnly, CopyFromParent, CWEventMask, &keys);
    XISelectEvents(gpui, proxy, &focusSelection, 1);
    unsigned long proxyValue = proxy;
    XChangeProperty(gpui, top, atom(gpui, "_GPUI_FOCUS_PROXY"), XA_WINDOW, 32, PropModeReplace, (unsigned char *)&proxyValue, 1);
    XMapWindow(gpui, proxy);
    XMapWindow(gpui, top);
    other = XCreateSimpleWindow(manager, DefaultRootWindow(manager), WIDTH, 0, 100, 100, 0, 0, 0);
    XSelectInput(manager, other, PropertyChangeMask | FocusChangeMask);
    XMapWindow(manager, other);
    XSync(gpui, False);
    XSync(manager, False);
    manage(top);
    manage(other);
    activate(top);
    waitFocus(proxy, "the GPUI stand-in moves the focus to its proxy at the activation");

    char *failure = NULL;
    unsigned long named = None;
    check(sp_composition_window_focus_proxy(top, &named, &failure) && failure == NULL && named == proxy,
          "the library reads the focus proxy that the GPUI window names in _GPUI_FOCUS_PROXY");
    check(!sp_composition_window_focus_proxy(other, &named, &failure) && failure != NULL &&
              strstr(failure, "_GPUI_FOCUS_PROXY") != NULL,
          "a window that names no focus proxy fails with its reason");
    free(failure);
    failure = NULL;
    check(sp_composition_window_create(None, proxy, &failure) == NULL && failure != NULL,
          "a composition window for no X window fails with its reason");
    free(failure);
    failure = NULL;
    check(sp_composition_window_create(top, other, &failure) == NULL && failure != NULL,
          "a composition window whose focus proxy is no child of the GPUI window fails with its reason");
    free(failure);
    failure = NULL;
    check(sp_composition_window_open(other, insetReported, &reportedInsets, &failure) == NULL && failure != NULL &&
              strstr(failure, "_GPUI_FOCUS_PROXY") != NULL,
          "the open of a composition window for a window that names no focus proxy fails with its reason");
    free(failure);
    failure = NULL;
    GtkWindow *window = sp_composition_window_open(top, insetReported, &reportedInsets, &failure);
    if (!window) {
        fprintf(stderr, "FAIL: the composition window is not created: %s\n", failure ? failure : "(no reason)");
        return 1;
    }
    Window own = GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(window)));
    check(sp_composition_window_is(window), "the library records the composition window");
    check(!sp_container_window_keyboard(window, true, &failure) && failure != NULL,
          "a composition window, which names its own target, is no container window of a web view");
    free(failure);
    failure = NULL;
    check(parentOf(own) == top, "the composition window is a child of the GPUI window");
    check(gdk_window_get_window_type(gtk_widget_get_window(GTK_WIDGET(window))) == GDK_WINDOW_TOPLEVEL,
          "GDK created the window of the composition window as a top-level window");
    sizeWait full = {own, WIDTH, HEIGHT};
    eventWait("the composition window takes the size of the GPUI window", sized, &full);
    check(true, "the composition window has the size of the GPUI window");
    settle();
    check(namedTarget(library()) == proxy && focusOf() == proxy,
          "a new composition window names the proxy as the target and the workbench holds the keyboard");
    check(gtk_window_is_active(window), "the composition window is active while the focus lies on the proxy of its GPUI window");
    g_signal_connect(window, "notify::is-active", G_CALLBACK(activeChanged), NULL);

    GtkWidget *box = gtk_bin_get_child(GTK_BIN(window));
    GtkWidget *native = sp_window_native_view(window);
    check(GTK_IS_BOX(box) && gtk_widget_get_parent(native) == box && sp_window_composition(window) == native,
          "the composition window holds the native view in a vertical box");

    // The menu bar of the library at the top of the box, with the key of its quit item as an accelerator of the window.
    char *menuFailure = NULL;
    check(sp_menu_bar_set("[{\"title\":\"Soksak\",\"items\":[{\"title\":\"Quit\",\"id\":\"quit\",\"key\":\"cmd+q\"}]}]",
              &menuFailure),
          "the menu bar of the application is set");
    free(menuFailure);
    GList *children = gtk_container_get_children(GTK_CONTAINER(box));
    GtkWidget *bar = children->data;
    g_list_free(children);
    check(GTK_IS_MENU_BAR(bar), "the menu bar of the library is the first child of the box of the composition window");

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
    double barHeight = barPlace.height;
    eventWait("the composition window reports the height of the menu bar as the top inset", insetIs, &barHeight);
    check(reportedInsets.onWorker, "the composition window reports the top inset of the workbench in a task of the worker");
    int overViewX = VIEW_X + VIEW_WIDTH / 2, overViewY = barPlace.height + VIEW_Y + VIEW_HEIGHT / 2;
    int overWorkbenchX = 20, overWorkbenchY = HEIGHT - 20;

    settle();
    type(XK_a, false, overViewX, overViewY);
    eventWait("the proxy receives the key typed over the view", gpuiHas, "a");
    check(strcmp(gtk_entry_get_text(GTK_ENTRY(entry)), "") == 0,
          "a key typed over a view while the workbench holds the keyboard goes to the proxy of GPUI");
    type(XK_b, false, overWorkbenchX, overWorkbenchY);
    eventWait("the proxy receives the key typed over the workbench", gpuiHas, "ab");
    check(true, "a key typed over the workbench while the workbench holds the keyboard goes to the proxy of GPUI");

    // A keyboard grab of another client takes the keyboard while the focus stays in the GPUI window, on the proxy and then on the
    // composition window: the composition window is inactive while the grab lasts, as GDK makes a toplevel inactive, and active
    // again after it.
    check(XGrabKeyboard(manager, other, False, GrabModeAsync, GrabModeAsync, CurrentTime) == GrabSuccess,
          "another client grabs the keyboard while the focus lies on the proxy");
    XSync(manager, False);
    settle();
    check(focusOf() == proxy && !gtk_window_is_active(window),
          "the composition window is inactive while a keyboard grab of another client lasts and the focus lies on the proxy");
    XUngrabKeyboard(manager, CurrentTime);
    XSync(manager, False);
    settle();
    check(gtk_window_is_active(window), "the composition window is active again after the keyboard grab with the focus on the proxy");
    gtk_widget_grab_focus(entry);
    waitFocus(own, "a view takes the keyboard before a keyboard grab of another client");
    check(XGrabKeyboard(manager, other, False, GrabModeAsync, GrabModeAsync, CurrentTime) == GrabSuccess,
          "another client grabs the keyboard while the focus lies on the composition window");
    XSync(manager, False);
    settle();
    check(focusOf() == own && !gtk_window_is_active(window),
          "the composition window is inactive while a keyboard grab of another client lasts and the focus lies on it");
    XUngrabKeyboard(manager, CurrentTime);
    XSync(manager, False);
    settle();
    check(gtk_window_is_active(window),
          "the composition window is active again after the keyboard grab with the focus on the composition window");
    sp_window_focus_workbench(window);
    waitFocus(proxy, "the workbench takes the keyboard again after the keyboard grabs");
    settle();

    // An activation during a keyboard grab of another client with the focus on the proxy: the application is not active, so the
    // activation moves no focus of the X server and makes the composition window the virtual key window, as for any other window,
    // and the end of the grab gives the GPUI window the focus, which ends the virtual key window.
    check(XGrabKeyboard(manager, other, False, GrabModeAsync, GrabModeAsync, CurrentTime) == GrabSuccess,
          "another client grabs the keyboard before an activation of the composition window");
    XSync(manager, False);
    settle();
    check(!main_sp_application_active(), "the application is not active while a keyboard grab of another client lasts");
    activated = -1;
    sp_input_activate(window, activationDone, NULL);
    settle();
    check(activated == SP_ACTIVATE_DONE && sp_input_virtual_is(window) && focusOf() == proxy,
          "the activation of a composition window during a keyboard grab of another client makes it the virtual key window");
    XUngrabKeyboard(manager, CurrentTime);
    XSync(manager, False);
    settle();
    check(gtk_window_is_active(window) && !sp_input_virtual_any(),
          "the end of the keyboard grab ends the virtual key window and the composition window is active");

    // The focus enters the GPUI window during a keyboard grab of another client: the composition window stays inactive until the
    // grab ends, as GDK counts no focus change while a grab lasts.
    activate(other);
    waitFocus(other, "another client takes the focus before a keyboard grab");
    settle();
    check(XGrabKeyboard(manager, other, False, GrabModeAsync, GrabModeAsync, CurrentTime) == GrabSuccess,
          "another client grabs the keyboard while it holds the focus");
    XSync(manager, False);
    settle();
    XSetInputFocus(manager, top, RevertToParent, CurrentTime);
    XSync(manager, False);
    settle();
    check(focusOf() == proxy && !gtk_window_is_active(window),
          "the composition window is inactive when the focus enters the GPUI window during a keyboard grab of another client");
    XUngrabKeyboard(manager, CurrentTime);
    XSync(manager, False);
    settle();
    check(gtk_window_is_active(window), "the composition window is active after the keyboard grab that the focus entered");
    activeChanges = 0;

    // GDK has read no press and no key, which went to GPUI, so its user time is 0, which stands for no time: the show asks with the
    // user time of the GPUI window alone, here a time in the second half of the 32 bits of the X time, which 0 would follow.
    const guint32 lateGpuiTime = 0x80000010u;
    unsigned long gpuiTime = lateGpuiTime;
    XChangeProperty(gpui, top, atom(gpui, "_NET_WM_USER_TIME"), XA_CARDINAL, 32, PropModeReplace, (unsigned char *)&gpuiTime, 1);
    XSync(gpui, False);
    check(gdk_x11_display_get_user_time(gdk_display_get_default()) == 0, "GDK has no user time before it reads a press or a key");
    asked = None;
    askedTime = CurrentTime;
    sp_window_show(window);
    settle();
    check(asked == top && askedTime == lateGpuiTime,
          "the show before GDK reads a press or a key asks the window manager with the user time of the GPUI window");

    gtk_widget_grab_focus(entry);
    waitFocus(own, "GPUI moves the focus to the composition window when a view takes the keyboard");
    check(namedTarget(library()) == own, "a view that takes the keyboard names the composition window as the target");
    type(XK_c, false, overWorkbenchX, overWorkbenchY);
    waitEntry(entry, "c", "the view receives the key typed over the workbench");
    readGpui();
    check(strcmp(gpuiKeys->str, "ab") == 0, "a key typed over the workbench while a view holds the keyboard goes to the view");
    int one = 1;
    type(XK_q, true, overWorkbenchX, overWorkbenchY);
    eventWait("the accelerator of the menu runs", quitRan, &one);
    check(true, "an accelerator of the composition window runs while a view holds the keyboard");

    sp_window_focus_workbench(window);
    waitFocus(proxy, "GPUI moves the focus to the proxy when the workbench takes the keyboard");
    check(gtk_window_get_focus(window) == NULL, "the composition window has no focus widget while the workbench holds the keyboard");
    settle();
    check(gtk_window_is_active(window) && activeChanges == 0,
          "the composition window stays active without a change while the focus moves between a view and the proxy");
    type(XK_d, false, overViewX, overViewY);
    eventWait("the proxy receives the key after the move to the workbench", gpuiHas, "abd");

    // The focus widget leaves without a move of the workbench: GTK removes the focus of a widget that it hides.
    gtk_widget_grab_focus(entry);
    waitFocus(own, "the view takes the keyboard before it hides");
    gtk_widget_hide(entry);
    waitFocus(proxy, "GPUI moves the focus to the proxy when the focus widget hides");
    check(gtk_window_get_focus(window) == NULL, "the removal of the focus widget gives the keyboard to the workbench");
    gtk_widget_show(entry);
    eventWait("the view stand-in shows again", mapped, entry);

    // The show of GTK gives the first widget that takes the keyboard the focus; the entry is such a widget.
    gtk_widget_hide(GTK_WIDGET(window));
    settle();
    gtk_widget_show(GTK_WIDGET(window));
    settle();
    check(gtk_window_get_focus(window) == NULL && namedTarget(library()) == proxy && focusOf() == proxy,
          "the show of a composition window gives no view the keyboard");
    gtk_widget_grab_focus(entry);
    waitFocus(own, "the view takes the keyboard before the window hides");
    gtk_widget_hide(GTK_WIDGET(window));
    settle();
    check(namedTarget(library()) == proxy && focusOf() == proxy,
          "the hide of a composition window whose view holds the keyboard gives the keyboard to the workbench");
    gtk_widget_show(GTK_WIDGET(window));
    waitFocus(own, "the show of a composition window whose view held the keyboard gives the view the keyboard");
    check(gtk_window_get_focus(window) == entry, "the show keeps the focus widget of the composition window");

    // A change of the target while another window holds the focus moves no focus.
    activate(other);
    waitFocus(other, "another window takes the focus");
    eventWait("the composition window becomes inactive when another client takes the focus", inactive, window);
    check(true, "the composition window is inactive while another client holds the focus");
    sp_window_focus_workbench(window);
    gtk_widget_grab_focus(entry);
    settle();
    check(focusOf() == other, "a change of the target takes no focus from another window");

    // An activation while a view holds the keyboard gives the focus to the composition window, and one while the workbench holds
    // it to the proxy.
    activate(top);
    waitFocus(own, "the activation of the GPUI window gives the focus to the view that holds the keyboard");
    check(true, "the activation gives the focus to the composition window while a view holds the keyboard");
    activate(other);
    waitFocus(other, "another window takes the focus before the workbench takes the keyboard");
    sp_window_focus_workbench(window);
    activate(top);
    waitFocus(proxy, "the activation of the GPUI window gives the focus to the proxy");
    settle();
    check(focusOf() == proxy, "the activation leaves the focus on the proxy while the workbench holds the keyboard");
    check(gtk_window_is_active(window), "the composition window becomes active when the focus enters its GPUI window on the proxy");

    // A view takes the keyboard after an activation whose time is later than every event that GDK read: GPUI moves the focus with
    // the time of the activation, which the X server accepts.
    activate(other);
    waitFocus(other, "another window takes the focus before the late activation");
    activate(top);
    waitFocus(proxy, "the late activation gives the focus to the proxy");
    gtk_widget_grab_focus(entry);
    waitFocus(own, "a view takes the keyboard after an activation that GDK did not read");
    check(true, "a view takes the keyboard after an activation that GDK did not read");

    // The window operations take the GPUI window as the top-level window of the composition window. The show asks the window
    // manager with the later of the user time of GDK and the user time of the GPUI window, which GPUI sets from its keys.
    uint32_t number = 0;
    check(sp_window_number(window, &number, &failure) && number == top, "the window number of a composition window is its GPUI window");
    free(failure);
    failure = NULL;
    sp_window_focus_workbench(window);
    waitFocus(proxy, "the workbench takes the keyboard before the show");
    Time keyBefore = lastKey;
    type(XK_e, false, overWorkbenchX, overWorkbenchY);
    eventWait("GPUI reads a key of the workbench", keyRead, &keyBefore);
    asked = None;
    askedTime = CurrentTime;
    sp_window_show(window);
    settle();
    check(asked == top, "the show of a composition window of an active application asks the window manager for the GPUI window");
    check(askedTime != CurrentTime && !timeLater(lastKey, askedTime),
          "the show asks the window manager with a time no earlier than the last key of the workbench");

    // An activation of a composition window while another window of the application holds the focus moves the focus to the GPUI
    // window with SetInputFocus, asks no window manager and raises no window, and GPUI gives the focus to the target. A person typed
    // in the other window, which GDK read.
    GtkWidget *plain = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_move(GTK_WINDOW(plain), WIDTH, 200);
    gtk_window_set_default_size(GTK_WINDOW(plain), 100, 100);
    gtk_widget_show_all(plain);
    eventWait("the other window of the application shows", mapped, plain);
    Window plainWindow = GDK_WINDOW_XID(gtk_widget_get_window(plain));
    gtk_widget_grab_focus(entry);
    waitFocus(own, "the view takes the keyboard before the other window of the application");
    activate(plainWindow);
    eventWait("the other window of the application becomes active", active, plain);
    type(XK_f, false, overWorkbenchX, overWorkbenchY);
    XRaiseWindow(manager, other);
    XSync(manager, False);
    settle();
    check(stackedBelow(top, other), "the GPUI window lies below another window before the activation of an active application");
    asked = None;
    activated = -1;
    sp_input_activate(window, activationDone, NULL);
    settle();
    check(asked == None, "the activation of a composition window of an active application asks no window manager");
    if (activated == -1) eventWait("the activation of the composition window ends", activationEnded, NULL);
    check(activated == SP_ACTIVATE_DONE && focusOf() == own,
          "the activation of a composition window whose view holds the keyboard makes it the key window");
    check(stackedBelow(top, other), "the activation of a composition window of an active application raises no window");
    sp_window_focus_workbench(window);
    activate(plainWindow);
    eventWait("the other window of the application becomes active again", active, plain);
    type(XK_g, false, overWorkbenchX, overWorkbenchY);
    settle();
    asked = None;
    activated = -1;
    sp_input_activate(window, activationDone, NULL);
    settle();
    if (activated == -1) eventWait("the activation of the composition window without a view ends", activationEnded, NULL);
    check(activated == SP_ACTIVATE_DONE && focusOf() == proxy,
          "the activation of a composition window whose workbench holds the keyboard makes it the key window");
    check(gtk_window_is_active(window),
          "the activation of a composition window whose workbench holds the keyboard ends with the composition window active");

    // The window manager activates another window after the last key of a person, and the application then activates the
    // composition window without a key between: the request needs a time later than that focus change, which no user time gives.
    activate(plainWindow);
    eventWait("the other window of the application becomes active without a key", active, plain);
    settle();
    asked = None;
    activated = -1;
    sp_input_activate(window, activationDone, NULL);
    settle();
    bool granted = asked == None && focusOf() == proxy;
    check(granted, "the activation of a composition window after a focus change without a key moves the focus with a time that "
                   "the X server grants");
    if (granted) {
        eventWait("the activation of the composition window after a focus change ends", activationEnded, NULL);
        check(activated == SP_ACTIVATE_DONE, "the activation of a composition window after a focus change makes it the key window");
    }

    // A window manager that refuses the focus change returns the focus before GDK reads the focus changes, as KWin restores the
    // focus at a FocusIn that its focus stealing prevention does not allow: the activation ends as lost.
    activate(plainWindow);
    eventWait("the other window of the application becomes active before a refused activation", active, plain);
    settle();
    activated = -1;
    sp_input_activate(window, activationDone, NULL);
    XSetInputFocus(manager, plainWindow, RevertToParent, CurrentTime);
    XSync(manager, False);
    settle();
    check(activated == SP_ACTIVATE_LOST && focusOf() == plainWindow && !gtk_window_is_active(window),
          "the activation of a composition window whose focus a window manager returns before GDK reads it ends as lost");

    // The focus leaves the GPUI window for another window of the application, and the activation runs before GDK reads that change
    // out, which the X server makes in the same millisecond as the request of the activation: the change precedes the request and
    // ends no activation, which makes the window the key window. The X time has a resolution of a millisecond, so repeated runs give
    // the change and the request the same time.
    int unreadRuns = 0, unreadDone = 0;
    for (int run = 0; run < 20; run++) {
        activate(top);
        settle();
        if (!sp_composition_window_key(window) || !gtk_window_is_active(window)) continue;
        XSetInputFocus(manager, plainWindow, RevertToParent, CurrentTime);
        XSync(manager, False);
        activated = -1;
        sp_input_activate(window, activationDone, NULL);
        settle();
        if (activated == -1) eventWait("the activation right after an unread focus change ends", activationEnded, NULL);
        unreadRuns++;
        if (activated == SP_ACTIVATE_DONE && focusOf() == proxy && sp_composition_window_key(window)) unreadDone++;
    }
    check(unreadRuns == 20 && unreadDone == unreadRuns,
          "the activation of a composition window right after an unread focus change out of its GPUI window makes it the key window");

    // A keyboard grab of another client starts before GDK reads it, the activation moves the focus into the GPUI window during the
    // grab, and the focus leaves to another client during the grab: the activation ends as lost.
    activate(plainWindow);
    eventWait("the other window of the application becomes active before an activation during a grab", active, plain);
    settle();
    check(XGrabKeyboard(manager, other, False, GrabModeAsync, GrabModeAsync, CurrentTime) == GrabSuccess,
          "another client grabs the keyboard before GDK reads it");
    XSync(manager, False);
    activated = -1;
    sp_input_activate(window, activationDone, NULL);
    XSync(library(), False);
    XSetInputFocus(manager, other, RevertToParent, CurrentTime);
    XSync(manager, False);
    XUngrabKeyboard(manager, CurrentTime);
    XSync(manager, False);
    settle();
    check(activated == SP_ACTIVATE_LOST && focusOf() == other,
          "the activation of a composition window whose focus leaves during a keyboard grab of another client ends as lost");

    // An application that is not really active: another client holds the focus. The activation moves no focus of the X server,
    // takes the keyboard from no other client and makes the composition window the virtual key window, as for any other window.
    activate(other);
    waitFocus(other, "another client takes the focus before the activation of an application that is not active");
    settle();
    check(!main_sp_application_active(), "the application is not active while another client holds the focus");
    asked = None;
    activated = -1;
    sp_input_activate(window, activationDone, NULL);
    settle();
    if (activated == -1) eventWait("the activation of an application that is not active ends", activationEnded, NULL);
    check(asked == None && focusOf() == other,
          "the activation of a composition window of an application that is not active moves no focus of the X server");
    check(activated == SP_ACTIVATE_DONE && sp_input_virtual_is(window),
          "the activation of a composition window of an application that is not active makes it the virtual key window");
    // The focus of the X server in the GPUI window ends the virtual key window, and the composition window stays active without a
    // change.
    activeChanges = 0;
    activate(top);
    waitFocus(proxy, "the GPUI window takes the focus again after the activation of an application that is not active");
    settle();
    const char *reason = sp_input_virtual_end_reason();
    check(!sp_input_virtual_any() && reason && strcmp(reason, "the X server focused a window of the application") == 0,
          "the focus of the X server in the GPUI window ends the virtual key window of the composition window");
    check(gtk_window_is_active(window) && activeChanges == 0,
          "the composition window stays active without a change when the focus of the X server ends its virtual key window");

    // The virtual key window is another toplevel of the application: the focus of the X server in the GPUI window ends it, gives it
    // the focus change out and makes the composition window active.
    activate(other);
    waitFocus(other, "another client takes the focus before another toplevel becomes the virtual key window");
    settle();
    check(sp_input_virtual_enter(GTK_WINDOW(plain)) && !gtk_window_is_active(window),
          "another toplevel of the application becomes the virtual key window");
    activate(top);
    waitFocus(proxy, "the GPUI window takes the focus while another toplevel is the virtual key window");
    settle();
    check(!sp_input_virtual_any() && !gtk_window_is_active(GTK_WINDOW(plain)) && gtk_window_is_active(window),
          "the focus of the X server in the GPUI window ends the virtual key window of another toplevel, which becomes inactive");

    // A GPUI window without _NET_WM_USER_TIME: the show asks with the user time of GDK, here a time in the second half of the 32
    // bits of the X time, which a missing user time of 0 would precede.
    XDeleteProperty(gpui, top, atom(gpui, "_NET_WM_USER_TIME"));
    XSync(gpui, False);
    const guint32 lateUserTime = 0x80000010u;
    gdk_x11_window_set_user_time(gtk_widget_get_window(plain), lateUserTime);
    asked = None;
    askedTime = CurrentTime;
    sp_window_show(window);
    settle();
    check(asked == top && askedTime == lateUserTime,
          "the show of a GPUI window without a user time asks the window manager with the user time of GDK");

    // Without a window manager: the X server answers the focus requests itself, and GDK reads the end of the window manager when
    // its check window is destroyed.
    XDestroyWindow(manager, checkWindow);
    XDeleteProperty(manager, DefaultRootWindow(manager), atom(manager, "_NET_SUPPORTING_WM_CHECK"));
    XDeleteProperty(manager, DefaultRootWindow(manager), atom(manager, "_NET_SUPPORTED"));
    XSync(manager, False);
    settle();
    activate(plainWindow);
    eventWait("the other window of the application becomes active without a window manager", active, plain);
    XRaiseWindow(manager, other);
    XSync(manager, False);
    settle();
    check(stackedBelow(top, other), "the GPUI window lies below another window before an activation without a window manager");
    asked = None;
    activated = -1;
    sp_input_activate(window, activationDone, NULL);
    settle();
    bool given = asked == None && focusOf() == proxy;
    check(given, "without a window manager the activation of a composition window gives its GPUI window the focus at once");
    if (given) {
        eventWait("the activation of the composition window without a window manager ends", activationEnded, NULL);
        check(activated == SP_ACTIVATE_DONE, "without a window manager the activation of a composition window makes it the key window");
    }
    check(stackedBelow(top, other), "without a window manager the activation of a composition window raises no window");
    activate(other);
    waitFocus(other, "another window takes the focus before a show without a window manager");
    // The library judges the application active from the focus changes that GDK read, as GTK does.
    settle();
    sp_window_show(window);
    settle();
    check(focusOf() == other, "without a window manager the show of a composition window takes no focus that another window holds");
    // With the focus PointerRoot the X server delivers each key to the window under the pointer: the show takes no keyboard of the
    // client of another window under the pointer.
    gtk_widget_destroy(plain);
    XRaiseWindow(manager, other);
    XWarpPointer(manager, None, other, 0, 0, 0, 0, 50, 50);
    XSetInputFocus(manager, PointerRoot, RevertToPointerRoot, CurrentTime);
    XSync(manager, False);
    settle();
    check(!main_sp_application_active(), "the application is not active while the pointer lies over another window under PointerRoot");
    sp_window_show(window);
    settle();
    check(focusOf() == PointerRoot,
          "without a window manager the show of a composition window takes no keyboard of another window under the pointer");

    // With the focus PointerRoot and the pointer over the root window alone, no window of the application holds the keyboard.
    XWarpPointer(manager, None, DefaultRootWindow(manager), 0, 0, 0, 0, WIDTH + 150, HEIGHT + 150);
    XSetInputFocus(manager, PointerRoot, RevertToPointerRoot, CurrentTime);
    XSync(manager, False);
    settle();
    check(stackedBelow(top, other) && !main_sp_application_active(),
          "the GPUI window lies below another window of an inactive application before a show without a window manager");
    sp_window_show(window);
    settle();
    check(focusOf() == proxy,
          "without a window manager the show of a composition window gives the focus that no window holds to its GPUI window");
    check(stackedBelow(top, other),
          "without a window manager the show of a composition window of an inactive application keeps the place of its GPUI window");

    // The focus on the root window, which RevertToParent leaves when a focused top-level window goes away: the X server delivers
    // each key to the window under the pointer, as under PointerRoot.
    XWarpPointer(manager, None, other, 0, 0, 0, 0, 50, 50);
    XSetInputFocus(manager, DefaultRootWindow(manager), RevertToParent, CurrentTime);
    XSync(manager, False);
    settle();
    sp_window_show(window);
    settle();
    check(focusOf() == DefaultRootWindow(manager),
          "without a window manager the show of a composition window takes no keyboard of another window under the pointer while "
          "the focus lies on the root window");
    XWarpPointer(manager, None, DefaultRootWindow(manager), 0, 0, 0, 0, WIDTH + 150, HEIGHT + 150);
    XSync(manager, False);
    settle();
    check(!main_sp_application_active(), "the application is not active while the focus lies on the root window");
    sp_window_show(window);
    settle();
    check(focusOf() == proxy,
          "without a window manager the show of a composition window gives the focus that lies on the root window to its GPUI window");

    // With the focus PointerRoot and the pointer over a view, GDK makes the composition window active by the pointer, while its GPUI
    // window has no focus. The activation moves the focus to the GPUI window, whose focus change out with the detail Pointer comes
    // first and takes no focus, and makes the composition window the key window.
    XWarpPointer(manager, None, top, 0, 0, 0, 0, overViewX, overViewY);
    XSync(manager, False);
    settle();
    XSetInputFocus(manager, PointerRoot, RevertToPointerRoot, CurrentTime);
    XSync(manager, False);
    settle();
    check(focusOf() == PointerRoot && !sp_composition_window_key(window),
          "the GPUI window has no focus under PointerRoot with the pointer over a view");
    activated = -1;
    sp_input_activate(window, activationDone, NULL);
    settle();
    if (activated == -1) eventWait("the activation under PointerRoot ends", activationEnded, NULL);
    check(activated == SP_ACTIVATE_DONE && focusOf() == proxy && sp_composition_window_key(window),
          "without a window manager the activation of a composition window under PointerRoot with the pointer over a view makes "
          "it the key window");

    // A top-level window that its client destroyed after the library read it: the raise and the focus run inside a trap of X
    // errors, so the request fails with its reason and the process goes on.
    Window ended = XCreateSimpleWindow(gpui, DefaultRootWindow(gpui), 0, 0, 10, 10, 0, 0, 0);
    XMapWindow(gpui, ended);
    XSync(gpui, False);
    XDestroyWindow(gpui, ended);
    XSync(gpui, False);
    bool focusedEnded = sp_window_focus_top(gdk_display_get_default(), ended, GDK_CURRENT_TIME, &failure);
    check(!focusedEnded && failure != NULL && strstr(failure, "RaiseWindow") != NULL,
          "without a window manager the focus of a destroyed top-level window fails with the refused request");
    free(failure);
    failure = NULL;

    XResizeWindow(gpui, top, 500, 400);
    XSync(gpui, False);
    sizeWait resized = {own, 500, 400};
    eventWait("the composition window follows the size of the GPUI window", sized, &resized);
    eventWait("GTK lays out the composition window in its new size", allocatedHeight400, window);
    check(true, "the composition window follows the size of the GPUI window and GTK lays it out");

    activate(top);
    gtk_widget_grab_focus(entry);
    waitFocus(own, "the view takes the keyboard before the close");
    check(sp_composition_window_close(window, &failure) && failure == NULL, "the composition window closes");
    free(failure);
    failure = NULL;
    int insetsAtClose = reportedInsets.count;
    eventWait("the close of the composition window removes its window from the GPUI window", holdsOnlyProxy, NULL);
    waitFocus(proxy, "GPUI moves the focus to the proxy at the close of the composition window");
    check(namedTarget(library()) == None, "the close of the composition window removes the target and leaves the focus proxy of GPUI");

    // The container windows of web views in the GPUI window, as wry makes them for the main web view of the page workbench and for
    // a child web view, each with an entry for its web view: the container that takes the focus names itself as the target of the
    // keyboard, and the keys go to its entry wherever the pointer lies.
    GtkWindow *mainContainer = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    GtkWidget *mainEntry = gtk_entry_new();
    gtk_container_add(GTK_CONTAINER(mainContainer), mainEntry);
    foreignContainer(mainContainer, top, 0, 0, VIEW_WIDTH, VIEW_HEIGHT);
    check(reportedInsets.count == insetsAtClose, "a closed composition window reports no further top inset");
    check(!sp_composition_window_close(mainContainer, &failure) && failure != NULL &&
              strstr(failure, "no composition window") != NULL,
          "the close of a window that is no composition window fails with its reason");
    free(failure);
    failure = NULL;
    GtkWindow *childContainer = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    GtkWidget *childEntry = gtk_entry_new();
    gtk_container_add(GTK_CONTAINER(childContainer), childEntry);
    foreignContainer(childContainer, top, VIEW_X, VIEW_Y, VIEW_WIDTH, VIEW_HEIGHT);
    Window mainOwn = GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(mainContainer)));
    Window childOwn = GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(childContainer)));
    settle();
    check(focusOf() == proxy && namedTarget(library()) == None,
          "the workbench of GPUI holds the keyboard while no container window takes it");
    check(sp_container_window_keyboard(childContainer, false, &failure) && failure == NULL && namedTarget(library()) == None,
          "a container window that does not take the keyboard at once names no target");
    check(sp_container_window_keyboard(mainContainer, true, &failure) && failure == NULL,
          "the main container window takes the keyboard of its GPUI window");
    waitFocus(mainOwn, "GPUI moves the focus to the main container window that the library names");
    check(namedTarget(library()) == mainOwn, "the main container window names itself as the target of the keyboard");
    type(XK_a, false, VIEW_X + VIEW_WIDTH / 2, VIEW_Y + VIEW_HEIGHT / 2);
    waitEntry(mainEntry, "a", "the entry of the main container window receives the key typed over the child container window");
    check(strcmp(gtk_entry_get_text(GTK_ENTRY(childEntry)), "") == 0,
          "a key typed over another container window goes to the container window that holds the keyboard");
    // GTK emits set-focus for the focus widget of a window that is not active, as WebKit grabs the focus at a press. GDK makes a
    // container window inactive at the focus change out that it reads, so each grab follows the reading of the focus changes.
    settle();
    gtk_widget_grab_focus(childEntry);
    waitFocus(childOwn, "a widget of the child container window takes the focus and GPUI moves the focus to its window");
    type(XK_b, false, 10, 10);
    waitEntry(childEntry, "b", "the entry of the child container window receives the key typed over the main container window");
    settle();
    gtk_widget_grab_focus(mainEntry);
    waitFocus(mainOwn, "the focus widget of the main container window takes the keyboard again");
    check(sp_container_window_keyboard(mainContainer, true, &failure) && failure == NULL && namedTarget(library()) == mainOwn,
          "a second call for a container window that holds the keyboard keeps it");
    gtk_widget_destroy(mainEntry);
    waitFocus(proxy, "the removal of the focus widget of the main container window gives the keyboard to the proxy");
    check(namedTarget(library()) == None, "the removal of the focus widget deletes the target of the keyboard");
    settle();
    gtk_widget_grab_focus(childEntry);
    waitFocus(childOwn, "the child container window takes the keyboard before its unmap");
    gtk_widget_hide(GTK_WIDGET(childContainer));
    waitFocus(proxy, "the unmap of the container window that holds the keyboard gives the keyboard to the proxy");
    check(namedTarget(library()) == None, "the unmap of the container window deletes the target of the keyboard");

    GtkWindow *unrealized = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    check(!sp_container_window_keyboard(unrealized, true, &failure) && failure != NULL,
          "a GtkWindow without an X window fails with its reason");
    free(failure);
    failure = NULL;
    gtk_widget_destroy(GTK_WIDGET(unrealized));
    GtkWindow *outside = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    foreignContainer(outside, other, 0, 0, 20, 20);
    check(!sp_container_window_keyboard(outside, true, &failure) && failure != NULL && strstr(failure, "_GPUI_FOCUS_PROXY") != NULL,
          "a container window in a window that names no focus proxy fails with its reason");
    free(failure);
    failure = NULL;
    foreignContainerEnd(outside);
    foreignContainerEnd(childContainer);
    foreignContainerEnd(mainContainer);
    settle();

    XDestroyWindow(gpui, top);
    XDestroyWindow(manager, other);
    // The check ends the focus and the pointer that it moved: the focus and the place of the pointer return to those at its start,
    // so no window of a later check in the display session takes the keys of the pointer focus.
    XWarpPointer(manager, None, DefaultRootWindow(manager), 0, 0, 0, 0, startPointerX, startPointerY);
    XSetInputFocus(manager, startFocus, startRevert, CurrentTime);
    XSync(manager, False);
    XCloseDisplay(gpui);
    XCloseDisplay(manager);
    mainWindowEnd();
    return failures ? 1 : 0;
}
