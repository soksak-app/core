// A window asks the window manager for full screen through the _NET_WM_STATE client message and is answered when the window
// manager reports the asked state in the _NET_WM_STATE property (window_fullscreen.h, docs/spec/hosts.md#linux-state). Xvfb runs
// no window manager, so the check runs the part of one that the request needs: a client that declares _NET_WM_STATE_FULLSCREEN in
// _NET_SUPPORTED of the root window with a check window (_NET_SUPPORTING_WM_CHECK), as the Extended Window Manager Hints define,
// selects the client messages of the root window and sets the _NET_WM_STATE property of the window that a message names. GDK reads
// the check window once and again only after its destroy, so the window manager of the check declares itself before GTK starts.
#include "host_api_window.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "support/event_wait.h"
#include "support/foreign_window.h"
#include "support/main_window.h"

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <glib-unix.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The window manager of the check: its connection, its check window, and whether it answers the requests.
static Display *manager;
static Window checkWindow;
static bool answering = true;

static Atom atom(const char *name) { return XInternAtom(manager, name, False); }

static void declareManager(void) {
    manager = XOpenDisplay(NULL);
    if (manager == NULL) {
        fprintf(stderr, "FAIL: the window manager of the check opens no connection to the X server\n");
        exit(1);
    }
    Window root = DefaultRootWindow(manager);
    checkWindow = XCreateSimpleWindow(manager, root, -10, -10, 1, 1, 0, 0, 0);
    XChangeProperty(manager, checkWindow, atom("_NET_SUPPORTING_WM_CHECK"), XA_WINDOW, 32, PropModeReplace,
        (unsigned char *)&checkWindow, 1);
    XChangeProperty(manager, root, atom("_NET_SUPPORTING_WM_CHECK"), XA_WINDOW, 32, PropModeReplace,
        (unsigned char *)&checkWindow, 1);
    Atom supported[] = {atom("_NET_SUPPORTED"), atom("_NET_WM_STATE"), atom("_NET_WM_STATE_FULLSCREEN")};
    XChangeProperty(manager, root, atom("_NET_SUPPORTED"), XA_ATOM, 32, PropModeReplace, (unsigned char *)supported, 3);
    XSelectInput(manager, root, SubstructureNotifyMask);
    XSync(manager, False);
}

// Sets the _NET_WM_STATE property of window to hold _NET_WM_STATE_FULLSCREEN or nothing.
static void setState(Window window, bool fullscreen) {
    Atom state = atom("_NET_WM_STATE_FULLSCREEN");
    XChangeProperty(manager, window, atom("_NET_WM_STATE"), XA_ATOM, 32, PropModeReplace, (unsigned char *)&state,
        fullscreen ? 1 : 0);
    XSync(manager, False);
}

static bool holdsState(Window window) {
    Atom type = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *data = NULL;
    XGetWindowProperty(manager, window, atom("_NET_WM_STATE"), 0, 16, False, XA_ATOM, &type, &format, &count, &after, &data);
    bool holds = false;
    for (unsigned long index = 0; type == XA_ATOM && index < count; index++)
        holds = holds || ((Atom *)data)[index] == atom("_NET_WM_STATE_FULLSCREEN");
    if (data) XFree(data);
    return holds;
}

static int requests;

static gboolean managerEvents(gint fd, GIOCondition condition, gpointer unused) {
    (void)fd, (void)condition, (void)unused;
    while (XPending(manager)) {
        XEvent event;
        XNextEvent(manager, &event);
        if (event.type != ClientMessage || event.xclient.message_type != atom("_NET_WM_STATE")) continue;
        if ((Atom)event.xclient.data.l[1] != atom("_NET_WM_STATE_FULLSCREEN")) continue;
        requests++;
        if (!answering) continue;
        long action = event.xclient.data.l[0];
        bool now = holdsState(event.xclient.window);
        setState(event.xclient.window, action == 1 || (action == 2 && !now));
    }
    return G_SOURCE_CONTINUE;
}

// The answers of the requests, by the context of each request.
enum { MAX_REQUESTS = 16 };
static struct {
    bool answered;
    int result;
    char message[160];
} answers[MAX_REQUESTS];

static void fullscreenDone(uintptr_t context, int result, char *message) {
    answers[context].answered = true;
    answers[context].result = result;
    snprintf(answers[context].message, sizeof answers[context].message, "%s", message ? message : "");
    printf("request %lu answered %d: %s\n", (unsigned long)context, result, message ? message : "(none)");
}

static bool answeredRequest(void *context) { return answers[(uintptr_t)context].answered; }
static bool answerIs(uintptr_t request, int result, const char *message) {
    return answers[request].answered && answers[request].result == result &&
        strcmp(answers[request].message, message ? message : "") == 0;
}

static bool mapped(void *window) { return gtk_widget_get_mapped(window); }
static bool fullscreenState(void *window) {
    return (gdk_window_get_state(gtk_widget_get_window(window)) & GDK_WINDOW_STATE_FULLSCREEN) != 0;
}
static bool noManager(void *unused) {
    (void)unused;
    return !gdk_x11_screen_supports_net_wm_hint(gdk_screen_get_default(), gdk_atom_intern_static_string("_NET_WM_STATE_FULLSCREEN"));
}

static void direct(sp_main_thread_task task, void *context) { task(context); }

int main(int argc, char **argv) {
    declareManager();
    mainWindowStart(&argc, &argv);
    hostInstallMainThread(direct, direct);
    sp_host_callbacks callbacks = {0};
#define INITIALIZE(mode, result, name, parameters, arguments) callbacks.name = unused_##name;
    SP_HOST_CALLBACKS(INITIALIZE)
    callbacks.native_fullscreen_done = fullscreenDone;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callback table is not installed: %s\n", installed);
        return 1;
    }
    guint source = g_unix_fd_add(ConnectionNumber(manager), G_IO_IN, managerEvents, NULL);

    check(!nativeWindowFullscreen(0, true, 0), "a missing window does not support full screen");
    mainWindow shown = mainWindowCreate(100, 100, 320, 240, "<body></body>");
    check(nativeWindowFullscreen((uintptr_t)shown.window, true, 1) && answerIs(1, 1, "the window is not shown"),
          "a window that is not shown refuses full screen in the turn of the request");

    gtk_widget_show(GTK_WIDGET(shown.window));
    eventWait("the window is mapped", mapped, shown.window);
    Window own = GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(shown.window)));
    check(nativeWindowFullscreen((uintptr_t)shown.window, true, 2), "the full screen request of a shown window is accepted");
    check(!answers[2].answered, "the request waits for the window manager");
    eventWait("the window manager reports full screen", answeredRequest, (void *)2);
    check(answerIs(2, 0, NULL) && holdsState(own) && requests == 1,
          "the request is answered once the window manager reports the full screen state");
    eventWait("GDK reports the full screen state of the window", fullscreenState, shown.window);
    check(true, "GDK follows the full screen state that the window manager reports");

    check(nativeWindowFullscreen((uintptr_t)shown.window, true, 3) && answerIs(3, 0, NULL) && requests == 1,
          "a window already in full screen is answered in the turn of the request without a message to the window manager");

    check(nativeWindowFullscreen((uintptr_t)shown.window, false, 4), "the request to leave full screen is accepted");
    eventWait("the window manager reports the end of full screen", answeredRequest, (void *)4);
    check(answerIs(4, 0, NULL) && !holdsState(own), "the request to leave full screen is answered once the state is gone");

    // A window manager that does not answer leaves a request waiting until a later request replaces it.
    answering = false;
    check(nativeWindowFullscreen((uintptr_t)shown.window, true, 5), "a request to a window manager that does not answer is accepted");
    check(nativeWindowFullscreen((uintptr_t)shown.window, false, 6), "a later request is accepted");
    check(answerIs(5, 1, "a later full screen request replaced the request"),
          "a later request answers the earlier one as replaced");
    check(answerIs(6, 0, NULL), "the later request for the current state is answered in its turn");
    check(nativeWindowFullscreen((uintptr_t)shown.window, true, 7) && !answers[7].answered,
          "a request waits while the window manager does not answer");
    gtk_widget_destroy(GTK_WIDGET(shown.window));
    check(answerIs(7, 2, "the window closed during the full screen request"), "the close of the window answers its request");

    // A GtkWindow around a foreign GdkWindow asks for full screen of its top-level window.
    answering = true;
    Display *framework = XOpenDisplay(NULL);
    Window top = XCreateSimpleWindow(framework, DefaultRootWindow(framework), 10, 20, 640, 480, 0, 0, 0);
    XMapWindow(framework, top);
    XSync(framework, False);
    mainWindow contained = mainWindowCreate(40, 30, 320, 240, "<body></body>");
    foreignContainer(contained.window, top, 40, 30, 320, 240);
    check(nativeWindowFullscreen((uintptr_t)contained.window, true, 8), "the request of a window in a foreign top-level window is accepted");
    eventWait("the window manager reports full screen of the top-level window", answeredRequest, (void *)8);
    check(answerIs(8, 0, NULL) && holdsState(top) && !holdsState(GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(contained.window)))),
          "the request of a foreign container asks for full screen of its top-level window");
    check(nativeWindowFullscreen((uintptr_t)contained.window, false, 9), "the request of a foreign container to leave is accepted");
    eventWait("the window manager reports the end of full screen of the top-level window", answeredRequest, (void *)9);
    check(answerIs(9, 0, NULL) && !holdsState(top), "the foreign container leaves full screen");
    XUnmapWindow(framework, top);
    XSync(framework, False);
    check(nativeWindowFullscreen((uintptr_t)contained.window, true, 10) && answerIs(10, 1, "the window is not shown"),
          "a window in an unmapped top-level window refuses full screen");
    XMapWindow(framework, top);
    XSync(framework, False);

    // Without a window manager that supports the state, a request is refused.
    XDestroyWindow(manager, checkWindow);
    XSync(manager, False);
    eventWait("GDK finds no window manager", noManager, NULL);
    check(nativeWindowFullscreen((uintptr_t)contained.window, true, 11) &&
              answerIs(11, 1, "no window manager supports _NET_WM_STATE_FULLSCREEN"),
          "a window without a window manager that supports full screen refuses it");

    g_source_remove(source);
    Window root = DefaultRootWindow(manager);
    XDeleteProperty(manager, root, atom("_NET_SUPPORTING_WM_CHECK"));
    XDeleteProperty(manager, root, atom("_NET_SUPPORTED"));
    XSync(manager, False);
    XCloseDisplay(manager);
    foreignContainerEnd(contained.window);
    mainWindowEnd();
    XDestroyWindow(framework, top);
    XCloseDisplay(framework);
    return failures ? 1 : 0;
}
