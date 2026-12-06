// A new window stays transparent until the first load of its main web view ended and the window painted after it, and then
// becomes opaque and answers the waits for its reveal (packages/native/src/platform/linux/window_reveal.h). Xvfb runs no
// compositing manager, so the check reads the opacity that the library asks for, _NET_WM_WINDOW_OPACITY of the X window, and not
// the pixels of the screen.
#include "host_api_webview.h"
#include "host_api_window.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "window_reveal.h"

#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The opacity that the window asks the compositing manager for: 0xffffffff × opacity, or -1 when the X window has no
// _NET_WM_WINDOW_OPACITY, which means opaque.
static long requestedOpacity(GtkWindow *window) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    Display *display = GDK_WINDOW_XDISPLAY(surface);
    Atom type = None;
    int format = 0;
    unsigned long count = 0, after = 0;
    unsigned char *data = NULL;
    Atom property = XInternAtom(display, "_NET_WM_WINDOW_OPACITY", False);
    if (XGetWindowProperty(display, GDK_WINDOW_XID(surface), property, 0, 1, False, XA_CARDINAL, &type, &format, &count, &after,
            &data) != Success) {
        fprintf(stderr, "FAIL: the X server gives no property of the window\n");
        exit(1);
    }
    long opacity = type == XA_CARDINAL && count == 1 ? (long)*(unsigned long *)data : -1;
    if (data) XFree(data);
    return opacity;
}

// One wait for the reveal of a window: whether it was answered, its answer, and what held when it was answered.
typedef struct {
    GtkWindow *window;
    bool answered;
    bool revealed;
    bool loaded;
    double opacity;
    int order;
} revealWait;

static int answers;
static void answered(void *context, bool revealed) {
    revealWait *wait = context;
    wait->answered = true;
    wait->revealed = revealed;
    wait->opacity = gtk_widget_get_opacity(GTK_WIDGET(wait->window));
    wait->order = ++answers;
}
static bool waitAnswered(void *context) { return ((revealWait *)context)->answered; }

static bool loadedFlag(GtkWindow *window, WebKitWebView *webview) {
    (void)window;
    return *(bool *)g_object_get_data(G_OBJECT(webview), "loaded");
}

static bool mapped(void *window) { return gtk_widget_get_mapped(window); }

static void registerMain(mainWindow window) {
    char *failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    if (failure) {
        fprintf(stderr, "FAIL: the main web view is not registered: %s\n", failure);
        exit(1);
    }
}

static bool reveal(GtkWindow *window, char **error) {
    *error = NULL;
    return main_sp_window_reveal_after_load((uintptr_t)window, error);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    const char *green = "<!doctype html><html><body style='margin:0;background:#00ff00'></body></html>";

    // A window without a registered main web view has no load to wait for.
    mainWindow unregistered = mainWindowCreate(0, 0, 320, 240, green);
    char *error = NULL;
    check(!reveal(unregistered.window, &error) && error && strcmp(error, "window reveal needs a registered main webview") == 0,
          "a window without a main web view is not revealed and names the cause");
    free(error);
    check(gtk_widget_get_opacity(GTK_WIDGET(unregistered.window)) == 1, "a refused reveal leaves the window opaque");

    // A new window: the reveal precedes the show, and the load ends after both.
    mainWindow window = mainWindowCreate(0, 0, 320, 240, green);
    registerMain(window);
    check(reveal(window.window, &error) && error == NULL, "the reveal of a window with a main web view starts");
    revealWait first = {.window = window.window}, second = {.window = window.window};
    sp_window_after_reveal(window.window, answered, &first);
    sp_window_after_reveal(window.window, answered, &second);
    check(reveal(window.window, &error) && error == NULL, "a second reveal of a waiting window is accepted");
    check(!first.answered, "a wait for a pending reveal is not answered before the reveal");
    main_sp_window_show((uintptr_t)window.window);
    eventWait("the window is mapped", mapped, window.window);
    check(requestedOpacity(window.window) == 0, "the mapped window asks for opacity 0 while its reveal is pending");
    eventWait("the reveal of the window answers its wait", waitAnswered, &first);
    first.loaded = loadedFlag(window.window, window.webview);
    check(first.loaded, "the reveal waits for the end of the load of the main web view");
    check(first.revealed && first.opacity == 1, "the window is opaque when the wait for its reveal is answered");
    check(second.answered && second.revealed && second.order == first.order + 1,
          "the waits for one reveal are answered once each, in the order of the calls");
    check(requestedOpacity(window.window) == -1, "the revealed window asks for no opacity, which is opaque");
    mainWindowWaitPixel(window.window, 100, 100, 0x00ff00, "the revealed window shows its page");
    check(mainWindowPixel(window.window, 100, 100) == 0x00ff00, "the revealed window draws the page of its main web view");
    revealWait after = {.window = window.window};
    sp_window_after_reveal(window.window, answered, &after);
    check(after.answered && after.revealed, "a wait for the reveal of a revealed window is answered at once");

    // A window whose page loaded before the reveal waits for its map and its paint.
    mainWindow loaded = mainWindowCreate(400, 0, 320, 240, green);
    registerMain(loaded);
    mainWindowWaitLoaded(loaded);
    check(reveal(loaded.window, &error) && error == NULL, "the reveal of a window whose page loaded starts");
    revealWait late = {.window = loaded.window};
    sp_window_after_reveal(loaded.window, answered, &late);
    check(!late.answered && gtk_widget_get_opacity(GTK_WIDGET(loaded.window)) == 0,
          "a window whose page loaded stays transparent until it is mapped");
    main_sp_window_show((uintptr_t)loaded.window);
    eventWait("the reveal of the loaded window answers its wait", waitAnswered, &late);
    check(late.revealed && late.opacity == 1 && gtk_widget_get_mapped(GTK_WIDGET(loaded.window)),
          "a window whose page loaded is revealed after its map");

    // A window that is destroyed while its reveal waits for the paint of its main web view answers its waits as not revealed. The
    // destroy unrealizes the main web view, which disposes the frame clock of the window before the destroy signal.
    mainWindow painting = mainWindowCreate(400, 300, 320, 240, green);
    registerMain(painting);
    main_sp_window_show((uintptr_t)painting.window);
    eventWait("the painting window is mapped", mapped, painting.window);
    mainWindowWaitLoaded(painting);
    check(reveal(painting.window, &error) && error == NULL, "the reveal of a mapped window whose page loaded starts");
    revealWait unpainted = {.window = painting.window};
    sp_window_after_reveal(painting.window, answered, &unpainted);
    check(!unpainted.answered, "the reveal of a mapped window waits for the paint of its main web view");
    gtk_widget_destroy(GTK_WIDGET(painting.window));
    check(unpainted.answered && !unpainted.revealed,
          "the destroy of a window that waits for the paint of its reveal answers its wait as not revealed");

    // A window that is destroyed before its reveal answers its waits as not revealed.
    mainWindow closed = mainWindowCreate(0, 300, 320, 240, green);
    registerMain(closed);
    check(reveal(closed.window, &error) && error == NULL, "the reveal of a window that will close starts");
    revealWait ended = {.window = closed.window};
    sp_window_after_reveal(closed.window, answered, &ended);
    gtk_widget_destroy(GTK_WIDGET(closed.window));
    check(ended.answered && !ended.revealed, "the destroy of a window that waits for its reveal answers its wait as not revealed");

    // A main web view that is destroyed while the reveal of its window waits for its load: GObject removes the handlers of the
    // web view at its dispose, so the reveal disconnects none of them later. The support makes a GLib critical message fatal.
    mainWindow orphaned = mainWindowCreate(0, 0, 320, 240, green);
    registerMain(orphaned);
    check(reveal(orphaned.window, &error) && error == NULL, "the reveal of a window whose main web view will be destroyed starts");
    revealWait orphanedWait = {.window = orphaned.window};
    sp_window_after_reveal(orphaned.window, answered, &orphanedWait);
    gtk_widget_destroy(GTK_WIDGET(orphaned.webview));
    check(!orphanedWait.answered, "the destroy of the main web view leaves the reveal of its window pending");
    gtk_widget_destroy(GTK_WIDGET(orphaned.window));
    check(orphanedWait.answered && !orphanedWait.revealed,
          "the destroy of a window whose main web view was destroyed answers its wait as not revealed");

    // A main web view that is destroyed while the reveal of its mapped window waits for its paint.
    mainWindow unpaintedMain = mainWindowCreate(400, 300, 320, 240, green);
    registerMain(unpaintedMain);
    main_sp_window_show((uintptr_t)unpaintedMain.window);
    eventWait("the window of the destroyed main web view is mapped", mapped, unpaintedMain.window);
    mainWindowWaitLoaded(unpaintedMain);
    check(reveal(unpaintedMain.window, &error) && error == NULL, "the reveal of a mapped window whose main web view will go starts");
    revealWait paintWait = {.window = unpaintedMain.window};
    sp_window_after_reveal(unpaintedMain.window, answered, &paintWait);
    gtk_widget_destroy(GTK_WIDGET(unpaintedMain.webview));
    gtk_widget_destroy(GTK_WIDGET(unpaintedMain.window));
    check(paintWait.answered && !paintWait.revealed,
          "the destroy of a window whose main web view went during the paint wait answers its wait as not revealed");

    mainWindowEnd();
    return failures ? 1 : 0;
}
