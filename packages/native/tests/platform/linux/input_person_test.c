// The diagnostic action of a person on Linux (docs/spec/endpoint.md#diagnostic-builds, docs/spec/hosts.md#linux-state): a press, a
// move and a scroll go through the event function of GDK to the widget at the point, as the events that GDK reads from the X
// server, without a move of the pointer of the X server; they end an open synthetic gesture as an action of a person does
// (docs/spec/exposure.md#named-pointers), and a press reaches only the key window. The check calls the host API.
#include "host_api_input.h"
#include "host_api_input_person.h"
#include "host_api_webview.h"
#include "input_inject.h"
#include "input_virtual.h"
#include "support/event_wait.h"
#include "support/input_page.h"
#include "support/main_window.h"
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
static char lastReason[512];
static void delivered(uintptr_t context, int result, sp_input_held *held, uintptr_t view) {
    (void)context;
    (void)view;
    lastResult = result;
    snprintf(lastReason, sizeof lastReason, "%s", held && held->reason ? held->reason : "");
    answers++;
    eventWake();
}
static bool answered(void *count) { return answers >= *(int *)count; }

static int inject(inputPage *page, double x, double y, int phase) {
    int expected = answers + 1;
    injectPointer((uintptr_t)page->window, strdup("main"), x, y, phase, 0, 0, 0, 1, 3);
    eventWait("the answer of the input", answered, &expected);
    return lastResult;
}

// The message of the action, or NULL after its dispatch; the caller frees it with free.
static char *person(GtkWindow *window, const char *action, double x, double y) {
    char *error = NULL;
    bool done = main_sp_input_person((uintptr_t)window, action, x, y, &error);
    if (done != (error == NULL)) {
        fprintf(stderr, "FAIL: the result and the error of the action %s agree\n", action);
        exit(1);
    }
    return error;
}

// The scroll events that the web view received outside the delivery of the input of a pointer.
static bool scrolledPerson;
static double scrolledX, scrolledY, scrolledDown;
static gboolean scrolled(GtkWidget *view, GdkEventScroll *event, gpointer data) {
    (void)view;
    (void)data;
    if (sp_input_virtual_delivering() || event->direction != GDK_SCROLL_SMOOTH) return FALSE;
    scrolledPerson = true;
    scrolledX = event->x;
    scrolledY = event->y;
    scrolledDown = event->delta_y;
    return FALSE;
}

static void pointerAt(int *x, int *y) {
    GdkSeat *seat = gdk_display_get_default_seat(gdk_display_get_default());
    gdk_device_get_position(gdk_seat_get_pointer(seat), NULL, x, y);
}

int main(int argc, char **argv) {
    inputPageStart(&argc, &argv);
    inputCallbacksInstall(delivered, NULL, NULL);
    inputPage *page = inputPageOpen(0, 0);
    char *failure = nativeWindowSetMainWebview((uintptr_t)page->window);
    check(failure == NULL, "the main web view of the window is set", failure);
    free(failure);
    check(sp_input_virtual_enter(page->window), "the window becomes the virtual key window", NULL);
    int pointerX, pointerY;
    pointerAt(&pointerX, &pointerY);

    char *error = person(page->window, "press", 50, 30);
    check(error == NULL, "a press of the virtual key window is dispatched", error);
    free(error);
    const char *down = inputPageWait(page, "pointerdown", 1);
    const char *up = inputPageWait(page, "pointerup", 1);
    check(inputRecordHas(down, "\"trusted\":true") && inputRecordHas(down, "\"x\":50") && inputRecordHas(down, "\"y\":30")
              && inputRecordHas(up, "\"x\":50") && inputRecordHas(up, "\"y\":30"),
          "the page hears the press and the release of the person at the point", down);

    int moves = inputPageCount(page, "pointermove");
    error = person(page->window, "move", 60, 40);
    check(error == NULL, "a move is dispatched", error);
    free(error);
    const char *moved = inputPageWait(page, "pointermove", moves + 1);
    check(inputRecordHas(moved, "\"x\":60") && inputRecordHas(moved, "\"y\":40"), "the page hears the move at the point", moved);

    // The action is not the input of a pointer, so it ends the open gesture of the pointer main as an action of a person does.
    check(inject(page, 50, 30, 1) == SP_INPUT_DELIVERED && sp_input_pointer_buttons("main") == 1,
          "a press of the pointer main opens its gesture", lastReason);
    error = person(page->window, "move", 70, 70);
    check(error == NULL && sp_input_pointer_buttons("main") == 0, "the move of the person ends the open gesture", error);
    free(error);
    check(inject(page, 50, 30, 3) == SP_INPUT_INTERRUPTED && strstr(lastReason, "move of a person"),
          "the next release of the pointer answers the interruption", lastReason);

    // The web view is the widget at the point that receives the scroll; whether its page then dispatches a wheel event belongs
    // to WebKit and to the checks of the injected scroll (input_inject_test.c).
    gulong scrolls = g_signal_connect(page->view, "scroll-event", G_CALLBACK(scrolled), NULL);
    error = person(page->window, "scroll", 100, 100);
    check(error == NULL, "a scroll is dispatched", error);
    free(error);
    g_signal_handler_disconnect(page->view, scrolls);
    check(scrolledPerson && scrolledX == 100 && scrolledY == 100 && scrolledDown > 0,
          "the web view at the point receives a smooth scroll down that is not the input of a pointer", NULL);

    int afterX, afterY;
    pointerAt(&afterX, &afterY);
    check(afterX == pointerX && afterY == pointerY, "the pointer of the X server stays where it was", NULL);
    check(sp_input_virtual_is(page->window) && !sp_input_virtual_real_active(), "the application stays inactive", NULL);

    inputPage *other = inputPageOpen(420, 0);
    int presses = inputPageCount(other, "pointerdown");
    error = person(other->window, "press", 50, 30);
    check(error && strcmp(error, "a press of a person reaches only the key window") == 0
              && inputPageCount(other, "pointerdown") == presses,
          "a press of a window that is not the key window is refused", error);
    free(error);
    error = person(other->window, "move", 80, 50);
    check(error == NULL, "a move of a window that is not the key window is dispatched", error);
    free(error);
    error = person(page->window, "drag", 50, 30);
    check(error && strcmp(error, "action must be press, move or scroll") == 0, "another action is refused", error);
    free(error);
    error = person(NULL, "move", 50, 30);
    check(error && strcmp(error, "no window or not the main thread") == 0, "no window is refused", error);
    free(error);
    gtk_widget_hide(GTK_WIDGET(other->window));
    error = person(other->window, "move", 50, 30);
    check(error && strcmp(error, "the window is not shown") == 0, "a window that is not shown is refused", error);
    free(error);

    inputPageClose(other);
    inputPageClose(page);
    mainWindowEnd();
    return failures ? 1 : 0;
}
