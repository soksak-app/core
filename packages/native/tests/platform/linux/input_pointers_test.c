// Each named pointer holds one open press of each button, and the state that a window and a page keep once is held by one pointer
// at a time; the close of a window ends its presses, and the press of a person ends every open synthetic gesture
// (docs/spec/exposure.md#named-pointers). XTEST stands for the person here: it makes the press in the X server that a person's
// mouse makes, and the library itself uses no XTEST. A press while a person holds a button in the really active application, and a
// key or a step of a composition into a window that another window of that application keeps from activation, are refused.
#include "host_api_input.h"
#include "host_api_webview.h"
#include "input_inject.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include "webview_input.h"
#include <X11/extensions/XTest.h>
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
static char lastPointer[64];
static char lastReason[512];
static unsigned long long lastMask;
static void delivered(uintptr_t context, int result, sp_input_held *held, uintptr_t view) {
    (void)context;
    (void)view;
    lastResult = result;
    lastMask = held ? held->mask : 0;
    snprintf(lastPointer, sizeof lastPointer, "%s", held && held->pointer ? held->pointer : "");
    snprintf(lastReason, sizeof lastReason, "%s", held && held->reason ? held->reason : "");
    answers++;
    eventWake();
}
static bool answered(void *count) { return answers >= *(int *)count; }

static int inject(inputPage *page, const char *pointer, double x, double y, int phase, int button) {
    int expected = answers + 1;
    injectPointer((uintptr_t)page->window, strdup(pointer), x, y, phase, button, 0, 0, 1, 3);
    eventWait("the answer of the input", answered, &expected);
    return lastResult;
}

static bool pressEnded(void *name) { return sp_input_pointer_buttons(name) == 0; }
static bool windowActive(void *window) { return gtk_window_is_active(window); }

int main(int argc, char **argv) {
    inputPageStart(&argc, &argv);
    inputCallbacksInstall(delivered, NULL, NULL);
    inputPage *page = inputPageOpen(0, 0);
    char *failure = nativeWindowSetMainWebview((uintptr_t)page->window);
    check(failure == NULL && webviewInputRegistered(page->view), "the main web view takes the input registration when it is set",
          failure);
    free(failure);

    check(inject(page, "a", 50, 30, 1, 0) == SP_INPUT_DELIVERED && sp_input_pointer_buttons("a") == 1,
          "a press of the pointer a opens its left button", NULL);
    check(inject(page, "a", 50, 30, 1, 0) == SP_INPUT_PRESS_OPEN, "a second press of the open button is refused", lastReason);
    check(inject(page, "b", 60, 30, 3, 0) == SP_INPUT_REJECTED && strstr(lastReason, "no open press"),
          "a release of a pointer without a press is refused", lastReason);
    check(inject(page, "b", 200, 100, 1, 0) == SP_INPUT_POINTER_HELD && strcmp(lastPointer, "a") == 0,
          "a press on a page that another pointer holds pressed is refused and names that pointer", lastReason);
    check(inject(page, "b", 200, 100, 0, 0) == SP_INPUT_POINTER_HELD && strcmp(lastPointer, "a") == 0,
          "a move in a window in which another pointer holds a press is refused", lastReason);
    check(inject(page, "A!", 200, 100, 0, 0) == SP_INPUT_REJECTED && strstr(lastReason, "pointer name"),
          "a pointer name that is not of a-z, 0-9 and - is refused", lastReason);
    check(inject(page, "a", 50, 30, 3, 0) == SP_INPUT_DELIVERED && sp_input_pointer_buttons("a") == 0,
          "the release of the pointer a ends its press", NULL);
    check(inject(page, "b", 200, 100, 1, 0) == SP_INPUT_DELIVERED, "a press of the pointer b is delivered once a released", NULL);
    check(inject(page, "b", 200, 100, 3, 0) == SP_INPUT_DELIVERED, "the release of the pointer b is delivered", NULL);

    // The close of a window ends the open presses in it.
    inputPage *other = inputPageOpen(420, 0);
    int expected = answers + 1;
    injectPointer((uintptr_t)other->window, strdup("c"), 50, 30, 1, 0, 0, 0, 1, 3);
    eventWait("the answer of the press", answered, &expected);
    check(lastResult == SP_INPUT_DELIVERED && sp_input_pointer_buttons("c") == 1, "a press of the pointer c opens in a second window",
          NULL);
    inputPageClose(other);
    check(sp_input_pointer_buttons("c") == 0, "the close of the window ends the press of the pointer c", NULL);
    check(inject(page, "c", 50, 30, 3, 0) == SP_INPUT_REJECTED, "a later release of the pointer c finds no press", lastReason);

    // A press of a person ends the open gesture of the pointer main: the page hears the release, and the next release of the
    // pointer answers the interruption once.
    check(inject(page, "main", 50, 30, 1, 0) == SP_INPUT_DELIVERED, "a press of the pointer main is delivered", NULL);
    int releases = inputPageCount(page, "pointerup");
    Display *display = gdk_x11_display_get_xdisplay(gdk_display_get_default());
    XTestFakeMotionEvent(display, -1, 300, 250, CurrentTime);
    XTestFakeButtonEvent(display, 1, True, CurrentTime);
    XFlush(display);
    eventWait("the press of the person to end the gesture", pressEnded, "main");
    const char *released = inputPageWait(page, "pointerup", releases + 1);
    check(inputRecordHas(released, "\"x\":50") && inputRecordHas(released, "\"y\":30"),
          "the page hears the release of the gesture at the point of its press", released);
    XTestFakeButtonEvent(display, 1, False, CurrentTime);
    XTestFakeMotionEvent(display, -1, 1000, 700, CurrentTime);
    XFlush(display);
    check(inject(page, "main", 50, 30, 3, 0) == SP_INPUT_INTERRUPTED && strstr(lastReason, "of a person"),
          "the next release of the pointer answers the interruption", lastReason);
    check(inject(page, "main", 50, 30, 3, 0) == SP_INPUT_REJECTED, "the interruption answers once", lastReason);

    // A button that a person holds while the application is really active belongs to this application, so a press of a pointer is
    // refused with the buttons of the person, and a move is not. A release needs an open press, which the press of the person ends.
    Window own = gdk_x11_window_get_xid(gtk_widget_get_window(GTK_WIDGET(page->window)));
    XSetInputFocus(display, own, RevertToParent, CurrentTime);
    XSync(display, False);
    eventWait("the window of the page is really active", windowActive, page->window);
    XTestFakeMotionEvent(display, -1, 1000, 700, CurrentTime);
    XTestFakeButtonEvent(display, 1, True, CurrentTime);
    XSync(display, False);
    check(inject(page, "main", 50, 30, 1, 0) == SP_INPUT_BUTTON_HELD && lastMask == 1,
          "a press while a person holds the left button in the really active application is refused with the held buttons",
          lastReason);
    check(inject(page, "main", 60, 40, 0, 0) == SP_INPUT_DELIVERED, "a move while a person holds a button is delivered", lastReason);
    XTestFakeButtonEvent(display, 1, False, CurrentTime);
    XSync(display, False);
    check(inject(page, "main", 50, 30, 1, 0) == SP_INPUT_DELIVERED, "a press after the person released the button is delivered",
          lastReason);
    check(inject(page, "main", 50, 30, 3, 0) == SP_INPUT_DELIVERED, "the release of that press is delivered", lastReason);

    // A window of an application that is really active through another of its windows cannot become the virtual key window, so
    // a key and a step of a composition into it answer that the window is inactive.
    inputPage *inactive = inputPageOpen(420, 0);
    check(gtk_window_is_active(page->window) && !gtk_window_is_active(inactive->window),
          "the application is really active through the window of the first page", NULL);
    const char *reason = NULL;
    check(main_sp_input_key((uintptr_t)inactive->window, "a", "a", 0, true, &reason) == SP_INPUT_INACTIVE && reason
          && strcmp(reason, "another window of the application is active") == 0,
          "a key into another window of the really active application answers that the window is inactive", reason);
    check(main_sp_input_text((uintptr_t)inactive->window, SP_INPUT_TEXT_INSERT, "a", -1, 0, -1, 0) == SP_INPUT_INACTIVE,
          "a step of a composition into another window of the really active application answers that the window is inactive",
          NULL);
    check(inputPageCount(inactive, "keydown") == 0, "the inactive window receives no key", NULL);
    inputPageClose(inactive);

    inputPageClose(page);
    mainWindowEnd();
    return failures ? 1 : 0;
}
