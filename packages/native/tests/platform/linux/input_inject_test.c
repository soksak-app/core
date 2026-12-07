// Pointer input that the library makes in the process reaches the page of a WebKitGTK web view as trusted events at the named
// points, without the X server: a move, a press and a release, a drag, a double click and a scroll
// (docs/spec/hosts.md#x11-display). A press or a release whose document does not receive it, and a scroll whose web view ends
// during its wait or whose window is not shown, answer SP_INPUT_UNRECEIVED and write the reason to the application log. In a
// composition window of a GPUI window, which holds the web views of the gpuikit host, the points are window coordinates of the
// GPUI window (docs/spec/hosts.md#linux-state). Each key that the library injects writes its key record
// to the application log when it is sent or refused (docs/spec/diagnostics.md).
#include "host_api_input.h"
#include "host_api_webview.h"
#include "input_inject_linux.h"
#include "support/event_wait.h"
#include "support/gpui_window.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include "support/records.h"
#include "webview_input.h"
#include "window_keyboard.h"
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
static uintptr_t lastView;
static void delivered(uintptr_t context, int result, sp_input_held *held, uintptr_t view) {
    (void)context;
    (void)held;
    lastResult = result;
    lastView = view;
    answers++;
    eventWake();
}
static bool answered(void *count) { return answers >= *(int *)count; }

// Gives one input of the pointer main through the host binding and waits for its answer.
static int inject(inputPage *page, double x, double y, int phase, int button, double deltaY, int clicks) {
    int expected = answers + 1;
    injectPointer((uintptr_t)page->window, strdup("main"), x, y, phase, button, 0, deltaY, clicks, 7);
    eventWait("the answer of the input", answered, &expected);
    return lastResult;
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

// Whether the application log holds a record of the level ("info" or "error") of the injected input whose JSON text holds what
// and then why, as the native library of macOS writes it (docs/spec/diagnostics.md).
static bool injectLogged(const char *level, const char *what, const char *why) {
    testRecordsDrain();
    char *name = g_strdup_printf("native.record.%s", level);
    bool found = false;
    for (guint index = 0; index < testRecords->len && !found; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        const char *where = testRecordString(record, "where");
        const char *text = testRecordString(record, "text");
        const char *at = text ? strstr(text, what) : NULL;
        found = strcmp(record->name, name) == 0 && where && strcmp(where, "input inject") == 0 && text[0] == '{' && at
            && strstr(at, why);
    }
    g_free(name);
    return found;
}

// Whether the application log holds the error record of the web view input whose text is text.
static bool webviewInputLogged(const char *text) {
    testRecordsDrain();
    for (guint index = 0; index < testRecords->len; index++) {
        const test_record *record = g_ptr_array_index(testRecords, index);
        const char *where = testRecordString(record, "where");
        const char *recorded = testRecordString(record, "text");
        if (strcmp(record->name, "native.record.error") == 0 && where && strcmp(where, "webview input") == 0 && recorded
            && strcmp(recorded, text) == 0) {
            return true;
        }
    }
    return false;
}

// Whether the application log holds the info record of an unreceived press (phase 1) or release (phase 3) of the pointer main at
// (50, 30) with the end of its wait, and the error record of the views of the press or the release.
static bool unreceivedLogged(int phase, const char *end) {
    char *what = g_strdup_printf("{\"kind\":\"pointer\",\"pointer\":\"main\",\"x\":50,\"y\":30,\"phase\":%d,", phase);
    char *why = g_strdup_printf("\"result\":\"unreceived\",\"reason\":\"the document did not receive the press or release: %s\"",
        end);
    bool found = injectLogged("info", what, why)
        && injectLogged("error", "{\"firstResponder\":",
            phase == 3 ? "\"type\":\"pointerup\",\"virtual\":" : "\"type\":\"pointerdown\",\"virtual\":")
        && injectLogged("error", "\"kind\":\"unreceived\"", "\"x\":50,\"y\":30}");
    g_free(what);
    g_free(why);
    return found;
}

// A press and a release that the grab of another widget of the window group takes, as an open menu takes them, reach no document
// of the web view and answer SP_INPUT_UNRECEIVED with a record of the reason. what names the web view in the names of the checks.
static void checkGrabbed(inputPage *page, const char *what) {
    GtkWidget *menu = gtk_window_new(GTK_WINDOW_TOPLEVEL);
    GtkWidget *item = gtk_button_new_with_label("item");
    gtk_container_add(GTK_CONTAINER(menu), item);
    gtk_window_move(GTK_WINDOW(menu), 500, 400);
    gtk_widget_show_all(menu);
    gtk_grab_add(item);
    char *name = g_strdup_printf("a press that the grab of a menu takes in %s answers that its document did not receive it", what);
    check(inject(page, 50, 30, 1, 0, 0, 1) == SP_INPUT_UNRECEIVED, name, NULL);
    g_free(name);
    name = g_strdup_printf("the press that the grab of a menu takes in %s writes its reason to the application log", what);
    check(unreceivedLogged(1, "the event reached another widget than the web view"),
          name, NULL);
    g_free(name);
    name = g_strdup_printf("a release that the grab of a menu takes in %s answers that its document did not receive it", what);
    check(inject(page, 50, 30, 3, 0, 0, 1) == SP_INPUT_UNRECEIVED, name, NULL);
    g_free(name);
    name = g_strdup_printf("the release that the grab of a menu takes in %s writes its reason to the application log", what);
    check(unreceivedLogged(3, "the event reached another widget than the web view"),
          name, NULL);
    g_free(name);
    gtk_grab_remove(item);
    gtk_widget_destroy(menu);
    testRecordsClear();
}

// A send of webviewInputSendThen that counts its calls and answers that the event reached the web view.
static int sends;
static sp_input_send countedSend(void *context) {
    (void)context;
    sends++;
    return SP_INPUT_SEND_DELIVERED;
}

static int receipts;
static bool lastReceived;
static char *lastEnd;
static void receiptAnswered(void *context, bool received, const char *end) {
    (void)context;
    receipts++;
    lastReceived = received;
    g_free(lastEnd);
    lastEnd = g_strdup(end);
}

// The accelerator of the window of the key checks, which counts its activations.
static int accelerations;
static gboolean accelerated(GtkAccelGroup *group, GObject *target, guint keyval, GdkModifierType modifiers) {
    (void)group;
    (void)target;
    (void)keyval;
    (void)modifiers;
    accelerations++;
    return TRUE;
}

// The warnings and the critical messages of GDK, which the check counts and writes as GLib writes them.
static int gdkWarnings;
static GLogWriterOutput gdkWarned(GLogLevelFlags level, const GLogField *fields, gsize count, gpointer data) {
    for (gsize index = 0; index < count; index++) {
        if (strcmp(fields[index].key, "GLIB_DOMAIN") == 0 && fields[index].length < 0 && strcmp(fields[index].value, "Gdk") == 0
            && (level & (G_LOG_LEVEL_WARNING | G_LOG_LEVEL_CRITICAL))) {
            gdkWarnings++;
        }
    }
    return g_log_writer_default(level, fields, count, data);
}

int main(int argc, char **argv) {
    // The writer takes every message of the process, so it is set before the first one.
    g_log_set_writer_func(gdkWarned, NULL, NULL);
    inputPageStart(&argc, &argv);
    inputCallbacksInstall(delivered, NULL, NULL);
    if (!sp_event_set_boot("inject-test")) {
        fprintf(stderr, "FAIL: the boot identifier is refused\n");
        return 1;
    }
    // The application log stores the info records, such as the record of each pointer input, as a diagnostic build does.
    const int8_t levels[SP_CLASS_COUNT] = {SP_EVENT_INFO, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR, SP_EVENT_ERROR};
    if (!sp_event_set_policy(levels)) {
        fprintf(stderr, "FAIL: the policy of the info records is refused\n");
        return 1;
    }
    inputPage *page = inputPageOpen(0, 0);
    char *failure = nativeWindowSetMainWebview((uintptr_t)page->window);
    check(failure == NULL && webviewInputRegistered(page->view), "the main web view takes the input registration when it is set",
          failure);
    free(failure);

    check(inject(page, 60, 35, 0, 0, 0, 1) == SP_INPUT_DELIVERED, "a move is delivered", NULL);
    check(injectLogged("info", "{\"kind\":\"pointer\",\"pointer\":\"main\",\"x\":60,\"y\":35,\"phase\":0,\"button\":0,\"deltaX\":0,"
          "\"deltaY\":0,\"clicks\":1,", "\"result\":\"delivered\",\"reason\":\"\",\"holder\":null}"),
          "a delivered move writes its pointer record to the application log", NULL);
    const char *move = inputPageWait(page, "pointermove", 1);
    check(inputRecordHas(move, "\"trusted\":true") && inputRecordHas(move, "\"x\":60") && inputRecordHas(move, "\"y\":35")
          && inputRecordHas(move, "\"buttons\":0"), "the page receives a trusted pointermove at the point without a button", move);

    int press = inject(page, 50, 30, 1, 0, 0, 1);
    check(press == SP_INPUT_DELIVERED && lastView == (uintptr_t)page->view,
          "a press answers after the document received it and names its web view", NULL);
    const char *down = inputPageWait(page, "pointerdown", 1);
    check(inputRecordHas(down, "\"trusted\":true") && inputRecordHas(down, "\"x\":50") && inputRecordHas(down, "\"y\":30")
          && inputRecordHas(down, "\"button\":0") && inputRecordHas(down, "\"buttons\":1"),
          "the page receives a trusted pointerdown of the left button at the point", down);
    // The press moves the pointer to its point first, as a person moves before a press.
    int moves = inputPageCount(page, "pointermove");
    check(inject(page, 80, 40, 2, 0, 0, 1) == SP_INPUT_DELIVERED, "a drag is delivered", NULL);
    const char *drag = inputPageWait(page, "pointermove", moves + 1);
    check(inputRecordHas(drag, "\"trusted\":true") && inputRecordHas(drag, "\"x\":80") && inputRecordHas(drag, "\"buttons\":1"),
          "the page receives the drag as a trusted pointermove with the left button", drag);
    check(inject(page, 80, 40, 3, 0, 0, 1) == SP_INPUT_DELIVERED && lastView == (uintptr_t)page->view,
          "a release answers after the document received it", NULL);
    const char *up = inputPageWait(page, "pointerup", 1);
    check(inputRecordHas(up, "\"trusted\":true") && inputRecordHas(up, "\"buttons\":0"),
          "the page receives a trusted pointerup without a button", up);
    const char *click = inputPageWait(page, "click", 1);
    check(inputRecordHas(click, "\"trusted\":true") && inputRecordHas(click, "\"detail\":1"),
          "the press and the release make a trusted click", click);

    inject(page, 50, 30, 1, 0, 0, 1);
    inject(page, 50, 30, 3, 0, 0, 1);
    check(inject(page, 50, 30, 1, 0, 0, 2) == SP_INPUT_DELIVERED, "the second press of a double click is delivered", NULL);
    check(inject(page, 50, 30, 3, 0, 0, 2) == SP_INPUT_DELIVERED, "the second release of a double click is delivered", NULL);
    const char *twice = inputPageWait(page, "dblclick", 1);
    check(inputRecordHas(twice, "\"trusted\":true") && inputRecordHas(twice, "\"detail\":2"),
          "a press and a release with the click count 2 make a trusted dblclick", twice);
    check(inputPageCount(page, "pointerdown") == 3, "a press of a double click makes one pointerdown", NULL);

    check(inject(page, 100, 100, 1, 1, 0, 1) == SP_INPUT_DELIVERED, "a press of the right button is delivered", NULL);
    const char *right = inputPageWait(page, "pointerdown", 4);
    check(inputRecordHas(right, "\"button\":2") && inputRecordHas(right, "\"buttons\":2"),
          "the page receives the right button as button 2", right);
    inject(page, 100, 100, 3, 1, 0, 1);

    check(inject(page, 100, 100, 4, 0, 120, 1) == SP_INPUT_DELIVERED, "a scroll is delivered", NULL);
    const char *wheel = inputPageWait(page, "wheel", 1);
    check(inputRecordHas(wheel, "\"trusted\":true"), "the page receives a trusted wheel event", wheel);
    // A scroll may move the page over several frames, and the page hears scrollend when the move ended.
    inputPageWait(page, "scrollend", 1);
    char *scrolled = inputPageEvaluate(page, "return window.scrollY");
    check(strcmp(scrolled, "120") == 0, "a scroll of 120 pixels down moves the page by 120 pixels", scrolled);
    g_free(scrolled);
    // The scroll step of an area grows with its size, so a taller web view takes a delta of fewer steps for the same pixels.
    gtk_window_resize(page->window, 400, 700);
    char *height = inputPageEvaluate(page, "return new Promise((done) => { const end = () => innerHeight === 700 ? done(innerHeight)"
        " : addEventListener('resize', end, {once: true}); end(); })");
    check(strcmp(height, "700") == 0, "the web view grows to 700 pixels", height);
    g_free(height);
    int scrolls = inputPageCount(page, "scrollend");
    check(inject(page, 100, 100, 4, 0, -100, 1) == SP_INPUT_DELIVERED, "a scroll up is delivered", NULL);
    inputPageWait(page, "scrollend", scrolls + 1);
    scrolled = inputPageEvaluate(page, "return window.scrollY");
    check(strcmp(scrolled, "20") == 0, "a scroll of 100 pixels up in a web view 700 pixels high moves the page by 100 pixels", scrolled);
    g_free(scrolled);

    checkGrabbed(page, "a registered web view");
    // A press whose web process ends before its document received it answers with the end.
    int expected = answers + 1;
    injectPointer((uintptr_t)page->window, strdup("main"), 50, 30, 1, 0, 0, 0, 1, 7);
    webkit_web_view_terminate_web_process(page->view);
    eventWait("the answer of the press whose web process ended", answered, &expected);
    check(lastResult == SP_INPUT_UNRECEIVED, "a press whose web process ends before the receipt answers that its document did not "
          "receive it", NULL);
    check(unreceivedLogged(1, "the web process of the web view was terminated by the API"),
          "the press whose web process ended writes the end to the application log", NULL);
    check(webviewInputLogged("wait for pointerdown ended: the web process of the web view was terminated by the API"),
          "the wait of the press whose web process ended writes its end as an error of the web view input", NULL);
    // A web view that its window closed before the send has no document to receive the event: the send is not called, and the
    // wait answers with the end of the web view.
    WebKitWebView *ended = g_object_ref(page->view);
    inputPageClose(page);
    webviewInputSendThen(ended, "pointerdown", countedSend, receiptAnswered, NULL);
    check(sends == 0, "a web view that ended before the send is not sent the press", NULL);
    check(receipts == 1 && !lastReceived && lastEnd && strcmp(lastEnd, "the web view was destroyed") == 0,
          "a web view that ended before the send answers the wait with its end", lastEnd);
    g_object_unref(ended);
    g_free(lastEnd);

    // An injected event carries the time of the X server, which GTK compares with the times of the events of the X server, as for
    // a double click: its time lies between two reads of the server time around its making. On an X server whose clock is not the
    // monotonic clock of the process, a time of that clock lies outside them.
    inputPage *timed = inputPageOpen(0, 0);
    GdkWindow *target = gtk_widget_get_window(GTK_WIDGET(timed->view));
    guint32 before = gdk_x11_get_server_time(gdk_window_get_toplevel(target));
    GdkEvent *made[] = {
        sp_input_button_event(GDK_BUTTON_PRESS, target, 10, 10, 0, 0),
        sp_input_motion_event(target, 12, 12, 1),
        sp_input_scroll_event(target, 12, 12, 0, 40),
    };
    guint32 after = gdk_x11_get_server_time(gdk_window_get_toplevel(target));
    const char *madeNames[] = {"button", "motion", "scroll"};
    for (size_t index = 0; index < G_N_ELEMENTS(made); index++) {
        guint32 time = gdk_event_get_time(made[index]);
        char detail[160];
        snprintf(detail, sizeof detail, "the %s event has the time %u, the server times are %u and %u", madeNames[index], time,
            before, after);
        check(before <= time && time <= after, "an injected event carries the time of the X server", detail);
        gdk_event_free(made[index]);
    }
    inputPageClose(timed);

    // A web view without the input registration has no receipt, and a press that another widget takes does not reach it.
    inputPage *unregistered = inputPageOpen(0, 0);
    checkGrabbed(unregistered, "a web view without the input registration");
    inputPageClose(unregistered);

    // The composition window lies at the top left of the window of GPUI, which a client of its own creates, and holds the web view
    // as a native web view at (40, 54), so each point of the page lies at that place in the GPUI window.
    gpuiWindow gpui = gpuiWindowOpen(10, 20, 640, 480);
    inputPage *contained = inputPageCreate(0, 0);
    gpuiWindowTakeView(&gpui, contained->window, contained->view, 40, 54, 400, 276);
    contained->window = gpui.window;
    inputPageWaitLoaded(contained);
    failure = main_webviewInputRegister(contained->view);
    check(failure == NULL, "the web view of a composition window takes the input registration", failure);
    free(failure);

    // A press answers after its document received it, so the check waits for the records of the page only after a press that the
    // page received, and a press that reaches no page fails without a wait.
    press = inject(contained, 90, 84, 1, 0, 0, 1);
    bool received = press == SP_INPUT_DELIVERED && lastView == (uintptr_t)contained->view;
    check(received, "a press at a point of the GPUI window answers after the document in the composition window received it",
          press == SP_INPUT_DELIVERED ? "another view received it" : "the press is not delivered");
    if (received) {
        down = inputPageWait(contained, "pointerdown", 1);
        check(inputRecordHas(down, "\"trusted\":true") && inputRecordHas(down, "\"x\":50") && inputRecordHas(down, "\"y\":30"),
              "the page in a composition window receives the press at the point of the GPUI window minus the place of the page",
              down);
        check(inject(contained, 120, 94, 3, 0, 0, 1) == SP_INPUT_DELIVERED && lastView == (uintptr_t)contained->view,
              "a release at a point of the GPUI window is delivered to the press in the composition window", NULL);
        up = inputPageWait(contained, "pointerup", 1);
        check(inputRecordHas(up, "\"x\":80") && inputRecordHas(up, "\"y\":40"),
              "the page in a composition window receives the release at the point of the GPUI window minus the place of the page",
              up);
        moves = inputPageCount(contained, "pointermove");
        check(inject(contained, 100, 89, 0, 0, 0, 1) == SP_INPUT_DELIVERED,
              "a move at a point of the GPUI window is delivered to a composition window", NULL);
        move = inputPageWait(contained, "pointermove", moves + 1);
        check(inputRecordHas(move, "\"x\":60") && inputRecordHas(move, "\"y\":35"),
              "the page in a composition window receives the move at the point of the GPUI window minus the place of the page",
              move);
    }
    check(inject(contained, 700, 10, 1, 0, 0, 1) == SP_INPUT_REJECTED,
          "a press outside the GPUI window reaches no widget of its composition window", NULL);
    check(injectLogged("error", "{\"kind\":\"pointer\",\"pointer\":\"main\",\"x\":700,\"y\":10,\"phase\":1,",
          "\"result\":\"rejected\",\"reason\":\""), "a rejected press writes its pointer record as an error", NULL);
    check(inputPageCount(contained, "pointerdown") == 1, "the page in a composition window receives no press outside it", NULL);

    gpuiWindowClose(&gpui);
    inputPageForget(contained);

    // The first input of a page that just loaded is a scroll. WebKit has the scroll tree of a document after its first rendering
    // update, and a wheel event that it receives before then neither moves the document nor reaches the page.
    inputPage *fresh = inputPageOpen(0, 0);
    failure = nativeWindowSetMainWebview((uintptr_t)fresh->window);
    check(failure == NULL, "the main web view of a page that just loaded is set", failure);
    free(failure);
    g_signal_connect(fresh->window, "scroll-event", G_CALLBACK(windowScrolled), NULL);
    check(inject(fresh, 100, 100, 4, 0, 120, 1) == SP_INPUT_DELIVERED, "the first scroll of a page that just loaded is delivered",
          NULL);
    wheelWait wheels = {fresh, 1};
    eventWait("the wheel event of the page or the return of the unhandled scroll", wheelOrUnhandled, &wheels);
    bool wheeled = inputPageCount(fresh, "wheel") == 1 && unhandledScrolls == 0;
    check(wheeled, "the page that just loaded receives its first scroll as a wheel event",
          unhandledScrolls ? "WebKitGTK gave the scroll back unhandled" : NULL);
    if (wheeled) {
        inputPageWait(fresh, "scrollend", 1);
        scrolled = inputPageEvaluate(fresh, "return window.scrollY");
        check(strcmp(scrolled, "120") == 0, "the first scroll of 120 pixels down moves the page that just loaded by 120 pixels",
              scrolled);
        g_free(scrolled);
    }
    // A scroll waits for the presentation update of its web view, and an end of the web view during the wait answers that the
    // document did not receive it, with a record of the end.
    int expectedScroll = answers + 1;
    injectPointer((uintptr_t)fresh->window, strdup("main"), 100, 100, 4, 0, 0, 120, 1, 7);
    webkit_web_view_terminate_web_process(fresh->view);
    eventWait("the answer of the scroll whose web process ended", answered, &expectedScroll);
    check(lastResult == SP_INPUT_UNRECEIVED, "a scroll whose web process ends during its wait answers that its document did not "
          "receive it", NULL);
    check(injectLogged("info", "\"phase\":4,", "\"result\":\"unreceived\",\"reason\":\"the scroll target did not present before "
          "the web process of the web view was terminated by the API\""),
          "the scroll whose web process ended during its wait writes the end to the application log", NULL);
    // A window that is not shown presents nothing until it shows, so its scroll is not received in its turn.
    gtk_widget_hide(GTK_WIDGET(fresh->window));
    check(inject(fresh, 100, 100, 4, 0, 120, 1) == SP_INPUT_UNRECEIVED,
          "a scroll into a window that is not shown answers that its document did not receive it", NULL);
    check(injectLogged("info", "\"phase\":4,", "\"result\":\"unreceived\",\"reason\":\"the window is not shown, so the scroll "
          "target presents nothing until it shows\""),
          "the scroll into a window that is not shown writes its reason to the application log", NULL);
    inputPageClose(fresh);

    // Each key writes its key record (docs/spec/diagnostics.md) when it is sent or refused, with the widget that holds the keyboard
    // when it is sent and whether the window is active. The first key of a window that is not active waits until the pages of the
    // window heard the active state, so its record states that it waited; a key of the active window goes at once.
    inputPage *typed = inputPageOpen(0, 0);
    failure = nativeWindowSetMainWebview((uintptr_t)typed->window);
    check(failure == NULL, "the main web view of the key checks is set", failure);
    free(failure);
    const char *reason = NULL;
    check(main_sp_input_key((uintptr_t)typed->window, "a", "a", 0, true, &reason) == SP_INPUT_DELIVERED,
          "a key down into a window that is not active is delivered", reason);
    inputPageWait(typed, "keydown", 1);
    check(injectLogged("info", "{\"kind\":\"key\",\"key\":\"a\",\"text\":\"a\",\"modifiers\":0,\"down\":true,"
          "\"result\":\"delivered\",\"reason\":\"\",\"responder\":\"WebKitWebView\",\"keyWindow\":true,", "\"equivalent\":false,"
          "\"virtualKeyText\":false,\"inputContextAbsent\":false,\"held\":true}"),
          "a key down that waited for the activation of its window writes its key record when it is sent", NULL);
    check(main_sp_input_key((uintptr_t)typed->window, "a", "a", 0, false, &reason) == SP_INPUT_DELIVERED,
          "a key up into the active window is delivered", reason);
    check(injectLogged("info", "{\"kind\":\"key\",\"key\":\"a\",\"text\":\"a\",\"modifiers\":0,\"down\":false,"
          "\"result\":\"delivered\",\"reason\":\"\",\"responder\":\"WebKitWebView\",\"keyWindow\":true,", "\"held\":false}"),
          "a key up of the active window writes its key record in its call", NULL);
    // A key down that an accelerator of the window takes is a key equivalent.
    GtkAccelGroup *accelerators = gtk_accel_group_new();
    gtk_accel_group_connect(accelerators, GDK_KEY_q, GDK_CONTROL_MASK, 0, g_cclosure_new(G_CALLBACK(accelerated), NULL, NULL));
    gtk_window_add_accel_group(typed->window, accelerators);
    // GtkWindow builds its table of keys again in an idle source after a change of its accelerators, so the sources that are
    // ready run before the key.
    while (g_main_context_iteration(NULL, FALSE)) continue;
    check(main_sp_input_key((uintptr_t)typed->window, "q", NULL, 2, true, &reason) == SP_INPUT_DELIVERED && accelerations == 1,
          "the accelerator of the window takes a key down of Control+Q", reason);
    check(injectLogged("info", "{\"kind\":\"key\",\"key\":\"q\",\"text\":null,\"modifiers\":2,\"down\":true,"
          "\"result\":\"delivered\",", "\"equivalent\":true,"),
          "a key down that an accelerator of the window takes writes that it was a key equivalent", NULL);
    main_sp_input_key((uintptr_t)typed->window, "q", NULL, 2, false, &reason);
    gtk_window_remove_accel_group(typed->window, accelerators);
    g_object_unref(accelerators);
    // A refused key writes its record with the reason that its call answers.
    check(main_sp_input_key((uintptr_t)typed->window, "nokey", NULL, 0, true, &reason) == SP_INPUT_REJECTED,
          "a key of an unknown name is refused", reason);
    check(injectLogged("info", "{\"kind\":\"key\",\"key\":\"nokey\",\"text\":null,\"modifiers\":0,\"down\":true,"
          "\"result\":\"rejected\",\"reason\":\"unknown key name\",", "\"held\":false}"),
          "a refused key writes its record with its reason", NULL);
    // A key that waits for the keyboard of its window writes its record in its turn, and a key that the close of its window drops
    // writes it as rejected.
    sp_window_keys_wait_for_decision(typed->window);
    check(main_sp_input_key((uintptr_t)typed->window, "b", "b", 0, true, &reason) == SP_INPUT_DELIVERED,
          "a key down that waits for the keyboard of its window is delivered", reason);
    check(!injectLogged("info", "{\"kind\":\"key\",\"key\":\"b\",", "\"held\":"),
          "a key that waits for the keyboard of its window writes no key record before its turn", NULL);
    sp_window_keys_decided(typed->window);
    check(injectLogged("info", "{\"kind\":\"key\",\"key\":\"b\",\"text\":\"b\",\"modifiers\":0,\"down\":true,"
          "\"result\":\"delivered\",\"reason\":\"\",", "\"held\":true}"),
          "a key that waited for the keyboard of its window writes its key record in its turn", NULL);
    main_sp_input_key((uintptr_t)typed->window, "b", "b", 0, false, &reason);
    sp_window_keys_wait_for_decision(typed->window);
    main_sp_input_key((uintptr_t)typed->window, "c", "c", 0, true, &reason);
    inputPageClose(typed);
    check(injectLogged("info", "{\"kind\":\"key\",\"key\":\"c\",\"text\":\"c\",\"modifiers\":0,\"down\":true,"
          "\"result\":\"rejected\",\"reason\":\"the window closed while the key waited\",", "\"held\":true}"),
          "a key that the close of its window drops writes its key record as rejected", NULL);
    mainWindowEnd();
    // GDK writes a warning of the end of a composition window at the event that the end sends, which arrives in a later turn.
    check(gdkWarnings == 0, "the check writes no warning of GDK", NULL);
    return failures ? 1 : 0;
}
