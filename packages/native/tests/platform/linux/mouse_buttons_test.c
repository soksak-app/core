// The watch of the mouse buttons reports the mask of the X server at each press and release of a person, and input that the
// library makes in the process changes no reported mask. XTEST stands for the person: it makes the press in the X server that a
// person's mouse makes, and the library itself uses no XTEST.
#include "host_api_input.h"
#include "host_api_mouse_buttons.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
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

static int reports;
static unsigned long long lastMask = 99;
static void changed(uintptr_t context, unsigned long long mask) {
    (void)context;
    lastMask = mask;
    reports++;
    eventWake();
}
static bool reported(void *count) { return reports >= *(int *)count; }

static int answers;
static void delivered(uintptr_t context, int result, sp_input_held *held, uintptr_t view) {
    (void)context;
    (void)result;
    (void)held;
    (void)view;
    answers++;
    eventWake();
}
static bool answered(void *count) { return answers >= *(int *)count; }

// Presses or releases a button of X as a person does and waits for the report.
static void person(Display *display, unsigned button, bool down) {
    int expected = reports + 1;
    XTestFakeButtonEvent(display, button, down, CurrentTime);
    XFlush(display);
    eventWait("the report of the button of the person", reported, &expected);
}

int main(int argc, char **argv) {
    inputPageStart(&argc, &argv);
    inputCallbacksInstall(delivered, NULL, changed);
    Display *display = gdk_x11_display_get_xdisplay(gdk_display_get_default());
    // The pointer of the person stays outside every window of the check.
    XTestFakeMotionEvent(display, -1, 1000, 700, CurrentTime);
    XFlush(display);

    check(watchButtons() && reports == 1 && lastMask == 0, "the watch reports the mask once when it starts", NULL);
    check(!watchButtons(), "a second watch is refused", NULL);
    person(display, 1, true);
    check(lastMask == 1, "a press of the left button of a person reports bit 0", NULL);
    person(display, 3, true);
    check(lastMask == 3, "a press of the right button reports bit 1 beside bit 0", NULL);
    person(display, 1, false);
    check(lastMask == 2, "the release of the left button clears bit 0", NULL);
    person(display, 3, false);
    check(lastMask == 0, "the release of the right button reports no button", NULL);
    person(display, 2, true);
    check(lastMask == 4, "a press of the middle button reports bit 2", NULL);
    person(display, 2, false);

    inputPage *page = inputPageOpen(0, 0);
    int before = reports;
    int expected = answers + 2;
    injectPointer((uintptr_t)page->window, strdup("main"), 50, 30, 1, 0, 0, 0, 1, 1);
    injectPointer((uintptr_t)page->window, strdup("main"), 50, 30, 3, 0, 0, 0, 1, 1);
    eventWait("the answers of the press and the release", answered, &expected);
    inputPageWait(page, "pointerup", 1);
    // A press of the person after the synthetic gesture orders the reports: a report of the synthetic input would come before it.
    person(display, 1, true);
    check(reports == before + 1 && lastMask == 1, "a press and a release that the library makes in the process report nothing",
          NULL);
    person(display, 1, false);
    inputPageClose(page);
    mainWindowEnd();
    return failures ? 1 : 0;
}
