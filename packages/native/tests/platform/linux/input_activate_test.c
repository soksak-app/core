// The activation of a window makes it the virtual key window of an application that the X server does not focus, and answers
// after its web views heard the active state, so the page is focused when the answer comes (docs/spec/exposure.md#methods).
#include "host_api_input.h"
#include "input_virtual.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

static int answers;
static int lastResult = -1;
static uintptr_t lastHandle;
static void activated(uintptr_t context, int result, char *frontmost) {
    (void)frontmost;
    lastHandle = context;
    lastResult = result;
    answers++;
    eventWake();
}
static bool answered(void *count) { return answers >= *(int *)count; }

static int activate(inputPage *page, uintptr_t handle) {
    int expected = answers + 1;
    activateWindowAt((uintptr_t)page->window, 50, 30, handle);
    eventWait("the answer of the activation", answered, &expected);
    return lastResult;
}

// The current time of the X server, which the PropertyNotify event of a property change on a window of client carries.
static Time serverTime(Display *client) {
    Window window = XCreateSimpleWindow(client, DefaultRootWindow(client), 0, 0, 1, 1, 0, 0, 0);
    XSelectInput(client, window, PropertyChangeMask);
    Atom property = XInternAtom(client, "SOKSAK_SERVER_TIME", False);
    XChangeProperty(client, window, property, XA_STRING, 8, PropModeReplace, (const unsigned char *)"", 0);
    XEvent event;
    XWindowEvent(client, window, PropertyChangeMask, &event);
    XDestroyWindow(client, window);
    return event.xproperty.time;
}

// Whether the X server focuses the window, which GTK reports as the active state of a window that is not the virtual key window.
static bool reallyActive(void *window) { return gtk_window_is_active(window) && sp_input_virtual_real_active(); }

int main(int argc, char **argv) {
    inputPageStart(&argc, &argv);
    inputCallbacksInstall(NULL, activated, NULL);
    inputPage *first = inputPageOpen(0, 0);
    inputPage *second = inputPageOpen(420, 0);
    char *before = inputPageEvaluate(first, "return document.hasFocus()");
    check(strcmp(before, "false") == 0 && !gtk_window_is_active(first->window),
          "a window that the X server does not focus is not active before the activation", before);
    g_free(before);

    check(activate(first, 11) == SP_ACTIVATE_DONE && lastHandle == 11, "the activation of a window answers done with its handle",
          NULL);
    char *focused = inputPageEvaluate(first, "return document.hasFocus()");
    check(strcmp(focused, "true") == 0, "the page of the window is focused when the activation answers", focused);
    g_free(focused);
    check(gtk_window_is_active(first->window) && sp_input_virtual_is(first->window) && !sp_input_virtual_real_active(),
          "the window is the virtual key window of an application that is not really active", NULL);
    const char *focus = inputPageWait(first, "focus", 1);
    check(inputRecordHas(focus, "\"trusted\":true"), "the page hears a trusted focus", focus);

    check(activate(second, 12) == SP_ACTIVATE_DONE, "the activation of a second window answers done", NULL);
    const char *blur = inputPageWait(first, "blur", 1);
    check(inputRecordHas(blur, "\"focused\":false") && !gtk_window_is_active(first->window) && sp_input_virtual_is(second->window),
          "the virtual key window moves to the second window, and the first page hears the blur", blur);

    sp_input_virtual_end("the check ends the virtual key window");
    inputPageWait(second, "blur", 1);
    check(!gtk_window_is_active(second->window) && !sp_input_virtual_any(), "the end of the virtual key window makes no window active",
          NULL);
    const char *reason = sp_input_virtual_end_reason();
    check(reason && strcmp(reason, "the check ends the virtual key window") == 0, "the end keeps the reason of its ender", reason);

    // Another client focuses the first window with the X server time of its request, so the last focus change of the X server is
    // later than every earlier request. The activation of the second window asks the X server for the focus, and the X server
    // ignores a request whose time is earlier than its last focus change.
    Display *client = XOpenDisplay(NULL);
    if (!client) {
        fprintf(stderr, "FAIL: the other client opens no connection to the X server\n");
        return 1;
    }
    Window firstWindow = gdk_x11_window_get_xid(gtk_widget_get_window(GTK_WIDGET(first->window)));
    XSetInputFocus(client, firstWindow, RevertToNone, serverTime(client));
    XSync(client, False);
    eventWait("the first window is active by the focus of the other client", reallyActive, first->window);
    check(activate(second, 14) == SP_ACTIVATE_DONE && gtk_window_is_active(second->window) && sp_input_virtual_real_active() &&
              !sp_input_virtual_any(),
          "the activation of a window after a later focus change of another client moves the focus of the X server", NULL);
    Window focusedWindow = None;
    int revert = 0;
    XGetInputFocus(client, &focusedWindow, &revert);
    check(focusedWindow == gdk_x11_window_get_xid(gtk_widget_get_window(GTK_WIDGET(second->window))),
          "the X server focuses the activated window", NULL);
    XCloseDisplay(client);

    gtk_widget_hide(GTK_WIDGET(second->window));
    check(activate(second, 13) == SP_ACTIVATE_NOT_KEY, "a window that is not shown is refused", NULL);

    inputPageClose(second);
    inputPageClose(first);
    mainWindowEnd();
    return failures ? 1 : 0;
}
