// The state and the operations of a foreign top-level window (packages/native/src/platform/linux/foreign_top.h,
// docs/spec/hosts.md#linux-state): a top-level X window that a client of its own creates and maps, as GPUI creates its window
// through a connection of its own. Xvfb runs no window manager, so the position, the size and the input focus are the ones that
// the library requests, the check sets _NET_WM_STATE as a window manager sets it, and the check selects the redirection of the
// root window to read the requests that the library sends a window manager.
#include "foreign_top.h"
#include "main_thread_linux.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { TOP_X = 10, TOP_Y = 20, TOP_WIDTH = 640, TOP_HEIGHT = 480 };

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// Reads the state of top; ends the check when the read fails.
static sp_foreign_top_state stateOf(uint32_t top) {
    sp_foreign_top_state state;
    char *failure = NULL;
    if (!sp_foreign_top_read(top, &state, &failure)) {
        fprintf(stderr, "FAIL: the state of window 0x%x is not read: %s\n", top, failure ? failure : "(no reason)");
        exit(1);
    }
    return state;
}

// Ends the check when an operation fails.
static void succeeded(bool done, char *failure, const char *what) {
    if (done && failure == NULL) return;
    fprintf(stderr, "FAIL: %s: %s\n", what, failure ? failure : "(no reason)");
    exit(1);
}

// Sets _NET_WM_STATE of window to the states named in states, as a window manager sets it on a client window that it manages.
static void setStates(Display *client, Window window, const char *const *states, int count) {
    Atom atoms[4];
    for (int at = 0; at < count; at++) atoms[at] = XInternAtom(client, states[at], False);
    XChangeProperty(client, window, XInternAtom(client, "_NET_WM_STATE", False), XA_ATOM, 32, PropModeReplace,
                    (unsigned char *)atoms, count);
    XSync(client, False);
}

// The text of the property name of window, of the type type, or NULL; the caller frees it with free.
static char *propertyText(Display *client, Window window, const char *name, Atom type) {
    XSync(client, False);
    Atom actual = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *data = NULL;
    if (XGetWindowProperty(client, window, XInternAtom(client, name, False), 0, 1024, False, type, &actual, &format, &count,
                           &after, &data) != Success)
        return NULL;
    char *text = actual == type && format == 8 ? strndup((const char *)data, count) : NULL;
    if (data) XFree(data);
    return text;
}

// The installed worker runs each task on the calling thread and records that a task of the worker runs.
static bool inWorkerTask;
static void worker(sp_main_thread_task task, void *context) {
    inWorkerTask = true;
    task(context);
    inWorkerTask = false;
}
static void mainThread(sp_main_thread_task task, void *context) { task(context); }

// The changes that the observation reported, in order, and the changes that it reported outside a task of the worker.
typedef struct {
    int changes[64];
    int count;
    int outsideWorker;
} observed;
static void changed(void *context, uint32_t top, int change) {
    (void)top;
    observed *seen = context;
    if (seen->count < 64) seen->changes[seen->count++] = change;
    if (!inWorkerTask) seen->outsideWorker++;
}
typedef struct {
    observed *seen;
    int change;
    int from;
} changeWait;
// Whether the observation reported the change at or after the index from.
static bool reported(void *context) {
    changeWait *wait = context;
    for (int at = wait->from; at < wait->seen->count; at++) {
        if (wait->seen->changes[at] == wait->change) return true;
    }
    return false;
}
static void waitChange(observed *seen, int change, int from, const char *what) {
    changeWait wait = {seen, change, from};
    eventWait(what, reported, &wait);
}

// Whether surface is a foreign GdkWindow of the X window top: GDK made it for an X window of another client, so it does not own it.
static bool isForeignWindowOf(GdkWindow *surface, Window top) {
    return GDK_IS_X11_WINDOW(surface) && GDK_WINDOW_XID(surface) == top && gdk_window_get_window_type(surface) == GDK_WINDOW_FOREIGN;
}

// Reads the next client message of the type type that the client received, or ends the check when it received none.
static XClientMessageEvent nextMessage(Display *client, const char *type) {
    XSync(client, False);
    XEvent event;
    Atom wanted = XInternAtom(client, type, False);
    while (XCheckTypedEvent(client, ClientMessage, &event)) {
        if (event.xclient.message_type == wanted) return event.xclient;
    }
    fprintf(stderr, "FAIL: the client received no %s message\n", type);
    exit(1);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    hostInstallMainThread(worker, mainThread);

    // The top-level window of the framework, which a client of its own creates and maps, as GPUI does.
    Display *framework = XOpenDisplay(NULL);
    if (!framework) {
        fprintf(stderr, "FAIL: the client of the framework opens no connection to the X server\n");
        return 1;
    }
    Window root = DefaultRootWindow(framework);
    Window top = XCreateSimpleWindow(framework, root, TOP_X, TOP_Y, TOP_WIDTH, TOP_HEIGHT, 0, 0, 0);
    Window inner = XCreateSimpleWindow(framework, top, 0, 0, 100, 100, 0, 0, 0);
    XMapWindow(framework, inner);
    XMapWindow(framework, top);
    XSync(framework, False);

    sp_foreign_top_state state = stateOf((uint32_t)top);
    check(state.x == TOP_X && state.y == TOP_Y && state.width == TOP_WIDTH && state.height == TOP_HEIGHT,
          "the state gives the position of the window on the root window and its size");
    check(!state.focused && !state.maximized && !state.fullscreen && !state.hidden,
          "a window without the input focus and without _NET_WM_STATE has none of the states");

    const char *maximized[] = {"_NET_WM_STATE_MAXIMIZED_VERT", "_NET_WM_STATE_MAXIMIZED_HORZ"};
    setStates(framework, top, maximized, 2);
    state = stateOf((uint32_t)top);
    check(state.maximized && !state.fullscreen && !state.hidden, "both maximized states make the window maximized");
    setStates(framework, top, maximized, 1);
    check(!stateOf((uint32_t)top).maximized, "the vertical maximized state alone does not make the window maximized");
    const char *others[] = {"_NET_WM_STATE_FULLSCREEN", "_NET_WM_STATE_HIDDEN"};
    setStates(framework, top, others, 2);
    state = stateOf((uint32_t)top);
    check(!state.maximized && state.fullscreen && state.hidden, "the full screen and the hidden state are read");
    setStates(framework, top, NULL, 0);

    // The title is the UTF-8 text of _NET_WM_NAME.
    char *failure = NULL, *title = NULL;
    succeeded(sp_foreign_top_title((uint32_t)top, &title, &failure), failure, "the title of a window without a title");
    check(title != NULL && strcmp(title, "") == 0, "a window without _NET_WM_NAME has an empty title");
    free(title);
    const char *text = "Fen\xc3\xaatre 1";
    succeeded(sp_foreign_top_set_title((uint32_t)top, text, &failure), failure, "the title change");
    char *name = propertyText(framework, top, "_NET_WM_NAME", XInternAtom(framework, "UTF8_STRING", False));
    char *wmName = propertyText(framework, top, "WM_NAME", XA_STRING);
    check(name != NULL && strcmp(name, text) == 0, "the title change sets _NET_WM_NAME");
    check(wmName != NULL && strcmp(wmName, text) == 0, "the title change sets WM_NAME");
    free(name);
    free(wmName);
    succeeded(sp_foreign_top_title((uint32_t)top, &title, &failure), failure, "the title");
    check(title != NULL && strcmp(title, text) == 0, "the title reads _NET_WM_NAME");
    free(title);

    observed seen = {{0}, 0, 0};
    succeeded(sp_foreign_top_observe((uint32_t)top, changed, &seen, &failure), failure, "the observation");

    // Without a window manager the focus request focuses the window from the X server.
    int from = seen.count;
    succeeded(sp_foreign_top_focus((uint32_t)top, &failure), failure, "the focus request");
    waitChange(&seen, SP_FOREIGN_TOP_FOCUSED, from, "the focus of the window");
    check(stateOf((uint32_t)top).focused, "the window that holds the input focus is focused");
    from = seen.count;
    XSetInputFocus(framework, inner, RevertToParent, CurrentTime);
    XSync(framework, False);
    check(stateOf((uint32_t)top).focused, "the input focus in a window inside the window keeps the window focused");
    XSetInputFocus(framework, PointerRoot, RevertToPointerRoot, CurrentTime);
    XSync(framework, False);
    waitChange(&seen, SP_FOREIGN_TOP_UNFOCUSED, from, "the end of the focus of the window");
    check(seen.changes[from] == SP_FOREIGN_TOP_UNFOCUSED,
          "a focus change inside the window reports no change before the focus leaves the window");
    check(!stateOf((uint32_t)top).focused, "the window that lost the input focus is not focused");

    // Without a window manager a configuration of the window applies at once.
    from = seen.count;
    succeeded(sp_foreign_top_resize((uint32_t)top, 300, 200, &failure), failure, "the resize");
    waitChange(&seen, SP_FOREIGN_TOP_RESIZED, from, "the resize of the window");
    state = stateOf((uint32_t)top);
    check(state.width == 300 && state.height == 200, "the resize changes the size of the window");
    from = seen.count;
    succeeded(sp_foreign_top_move((uint32_t)top, 100, 50, &failure), failure, "the move");
    waitChange(&seen, SP_FOREIGN_TOP_MOVED, from, "the move of the window");
    check(seen.changes[from] == SP_FOREIGN_TOP_MOVED, "a move that keeps the size reports no resize");
    state = stateOf((uint32_t)top);
    check(state.x == 100 && state.y == 50 && state.width == 300 && state.height == 200,
          "the move changes the position of the window and keeps its size");

    // The check takes the place of a window manager, which receives the requests of the state of a client window.
    XSelectInput(framework, root, SubstructureRedirectMask | SubstructureNotifyMask);
    XSync(framework, False);
    succeeded(sp_foreign_top_maximize((uint32_t)top, true, &failure), failure, "the maximize request");
    XClientMessageEvent message = nextMessage(framework, "_NET_WM_STATE");
    check(message.window == top && message.format == 32 && message.data.l[0] == 1 &&
              (Atom)message.data.l[1] == XInternAtom(framework, "_NET_WM_STATE_MAXIMIZED_VERT", False) &&
              (Atom)message.data.l[2] == XInternAtom(framework, "_NET_WM_STATE_MAXIMIZED_HORZ", False) &&
              message.data.l[3] == 1,
          "the maximize request asks the window manager to add both maximized states from an application");
    succeeded(sp_foreign_top_maximize((uint32_t)top, false, &failure), failure, "the unmaximize request");
    message = nextMessage(framework, "_NET_WM_STATE");
    check(message.window == top && message.data.l[0] == 0, "the unmaximize request asks the window manager to remove them");
    XSelectInput(framework, root, NoEventMask);

    // The parent of a dialog: a GtkWindow on the foreign GdkWindow of top, for which GTK makes a dialog transient.
    void *parent = NULL;
    succeeded(sp_foreign_top_parent((uint32_t)top, &parent, &failure), failure, "the parent of a dialog");
    check(GTK_IS_WINDOW(parent) && gtk_widget_get_realized(parent) && !gtk_widget_get_visible(parent),
          "the parent is a realized GtkWindow that is not shown");
    GdkWindow *surface = parent ? gtk_widget_get_window(parent) : NULL;
    check(surface != NULL && isForeignWindowOf(surface, top), "the GdkWindow of the parent is the foreign window of top");
    GtkWidget *dialog = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    gtk_window_set_transient_for(GTK_WINDOW(dialog), GTK_WINDOW(parent));
    gtk_widget_realize(dialog);
    Window transient = None;
    XSync(GDK_DISPLAY_XDISPLAY(gdk_display_get_default()), False);
    check(XGetTransientForHint(framework, GDK_WINDOW_XID(gtk_widget_get_window(dialog)), &transient) && transient == top,
          "a dialog transient for the parent names top as WM_TRANSIENT_FOR");
    gtk_window_set_transient_for(GTK_WINDOW(dialog), NULL);
    gtk_widget_destroy(dialog);
    succeeded(sp_foreign_top_parent_release(parent, &failure), failure, "the release of the parent");
    XSync(GDK_DISPLAY_XDISPLAY(gdk_display_get_default()), False);
    XSync(framework, False);
    XEvent stray;
    check(!XCheckTypedEvent(framework, ClientMessage, &stray), "the release of the parent sends top no close request");
    XWindowAttributes attributes;
    check(XGetWindowAttributes(framework, top, &attributes) && attributes.map_state == IsViewable,
          "top stays mapped after the release of the parent");
    GtkWidget *other = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    check(!sp_foreign_top_parent_release(other, &failure) && failure != NULL,
          "the release of a window that sp_foreign_top_parent did not make is refused with a reason");
    free(failure);
    failure = NULL;
    gtk_widget_destroy(other);
    void *none = NULL;
    check(!sp_foreign_top_parent(0x7fffffff, &none, &failure) && failure != NULL && none == NULL,
          "the parent of a window that the X server does not know is refused with a reason");
    free(failure);
    failure = NULL;

    // The close request goes to the client that created the window.
    succeeded(sp_foreign_top_close((uint32_t)top, &failure), failure, "the close request");
    message = nextMessage(framework, "WM_PROTOCOLS");
    check(message.window == top && (Atom)message.data.l[0] == XInternAtom(framework, "WM_DELETE_WINDOW", False),
          "the close request sends WM_DELETE_WINDOW to the window");

    from = seen.count;
    XDestroyWindow(framework, top);
    XSync(framework, False);
    waitChange(&seen, SP_FOREIGN_TOP_DESTROYED, from, "the destruction of the window");
    char outside[96];
    snprintf(outside, sizeof outside, "%d of %d changes outside a task of the worker", seen.outsideWorker, seen.count);
    check(seen.outsideWorker == 0, seen.outsideWorker == 0 ? "every change runs in a task of the worker" : outside);
    sp_foreign_top_state gone;
    check(!sp_foreign_top_read((uint32_t)top, &gone, &failure) && failure != NULL,
          "the state of a window that the X server no longer knows is refused with a reason");
    free(failure);
    failure = NULL;
    check(!sp_foreign_top_observe((uint32_t)top, changed, &seen, &failure) && failure != NULL,
          "the observation of a window that the X server no longer knows is refused with a reason");
    free(failure);

    XCloseDisplay(framework);
    mainWindowEnd();
    return failures ? 1 : 0;
}
