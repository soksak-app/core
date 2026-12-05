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
#include "surface_layout_linux.h"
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

// WebKitGTK gives a wheel event that its page did not handle to gtk_main_do_event again, and the web view lets it pass to the
// window; a wheel event that the page handled stops at the web view.
static int unhandledScrolls;
static gboolean windowScrolled(GtkWidget *window, GdkEventScroll *event, gpointer data) {
    (void)window;
    (void)event;
    (void)data;
    unhandledScrolls++;
    eventWake();
    return FALSE;
}

typedef struct {
    inputPage *page;
    int wheels;
} wheelWait;

static bool wheelOrUnhandled(void *context) {
    wheelWait *wait = context;
    return inputPageCount(wait->page, "wheel") >= wait->wheels || unhandledScrolls > 0;
}

static void pagePresented(const char *failure, void *context) {
    if (failure) {
        fprintf(stderr, "FAIL: the page presents: %s\n", failure);
        exit(1);
    }
    *(bool *)context = true;
    eventWake();
}
static bool isTrue(void *flag) { return *(bool *)flag; }
static bool isPositive(void *count) { return *(int *)count > 0; }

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

    // The first action of the person on the page that just loaded is a scroll, which reaches the page as a wheel event at the
    // point. A person scrolls a page that the window shows: WebKit has the scroll tree of a document after its first rendering
    // update and gives a wheel event that it receives before then neither to the document nor to the page, for a person as for
    // the action, so the person acts after the presentation update of the page.
    bool presented = false;
    sp_surface_layout_after_view_presentation(page->view, pagePresented, &presented);
    eventWait("the presentation update of the page", isTrue, &presented);
    g_signal_connect(page->window, "scroll-event", G_CALLBACK(windowScrolled), NULL);
    char *error = person(page->window, "scroll", 100, 100);
    check(error == NULL, "a scroll is dispatched", error);
    free(error);
    wheelWait wheels = {page, 1};
    eventWait("the wheel event of the page or the return of the unhandled scroll", wheelOrUnhandled, &wheels);
    const char *wheel = inputPageWait(page, "wheel", 0);
    check(inputPageCount(page, "wheel") == 1 && unhandledScrolls == 0 && inputRecordHas(wheel, "\"trusted\":true")
              && inputRecordHas(wheel, "\"x\":100") && inputRecordHas(wheel, "\"y\":100"),
          "the page that just loaded hears the first scroll of the person at the point",
          unhandledScrolls ? "WebKitGTK gave the scroll back unhandled" : wheel);

    error = person(page->window, "press", 50, 30);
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

    // WebKitGTK gives a wheel event that its page did not handle, such as a scroll of a document that fits its window, to
    // gtk_main_do_event again after the answer of the web process. That event is a copy of the scroll of the person and no new
    // action, so it ends no gesture that a pointer opened after the scroll.
    char *fits = inputPageEvaluate(page, "document.body.style.height = '100px';"
        " return document.documentElement.scrollHeight <= innerHeight");
    check(strcmp(fits, "true") == 0, "the document of the page fits its window", fits);
    g_free(fits);
    presented = false;
    sp_surface_layout_after_view_presentation(page->view, pagePresented, &presented);
    eventWait("the presentation update of the page", isTrue, &presented);
    unhandledScrolls = 0;
    int wheelsBefore = inputPageCount(page, "wheel");
    error = person(page->window, "scroll", 100, 100);
    check(error == NULL, "a scroll of the document that fits its window is dispatched", error);
    free(error);
    // The scroll of the person is freed after its dispatch, and the copy that WebKitGTK gives again may take its address. The
    // check holds an event of the same size until the copy came, so the copy has another address, as it has whenever the process
    // allocated between the two.
    GdkEvent *held = gdk_event_new(GDK_SCROLL);
    // The press opens its gesture in this turn, before the answer of the web process to the scroll arrives.
    check(sp_input_pointer(page->window, 50, 30, 1, 0, 0, 0) == SP_INPUT_DELIVERED && sp_input_pointer_buttons("main") == 1,
          "a press of the pointer main after the scroll opens its gesture", NULL);
    wheels = (wheelWait){page, wheelsBefore + 1};
    eventWait("the wheel event of the page", wheelOrUnhandled, &wheels);
    eventWait("the return of the unhandled scroll", isPositive, &unhandledScrolls);
    gdk_event_free(held);
    check(inputPageCount(page, "wheel") == wheelsBefore + 1, "the page hears the scroll of the document that fits its window",
          NULL);
    check(sp_input_pointer_buttons("main") == 1, "the returned scroll leaves the gesture open", NULL);
    check(inject(page, 50, 30, 3) == SP_INPUT_DELIVERED, "the release of the gesture is delivered", lastReason);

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
