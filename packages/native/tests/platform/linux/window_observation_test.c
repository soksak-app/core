// The observations of a window: the first responder at each focus change of GTK, no sheet, the cursor that WebKitGTK sets while
// the window is the virtual key window, the occlusion at each change of the stacking of the X server and the scale factor at each
// change of the scale of the window (docs/spec/hosts.md#linux-state). The changes and the release of an occlusion observation run on
// the worker, which the check installs as a function that records whether a task runs in it.
#include "host_api_window.h"
#include "host_callbacks.h"
#include "input_inject.h"
#include "input_virtual.h"
#include "main_thread_linux.h"
#include "window_facts.h"
#include "window_observation_linux.h"
#include "support/event_wait.h"
#include "support/gpui_window.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include "support/records.h"

#include <X11/Xlib.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <xcb/xcb.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// The changes of each context, and the focus widget of the window of the responder case when its change came.
static int responderChanges[64];
static int cursorChanges[64];
static int sheetChanges[64];
static GtkWindow *responderWindow;
static GtkWidget *focusAtChange;

static void responderChanged(uintptr_t context) {
    responderChanges[context]++;
    focusAtChange = gtk_window_get_focus(responderWindow);
    eventWake();
}
static void cursorChanged(uintptr_t context) {
    cursorChanges[context]++;
    eventWake();
}
static void sheetChanged(uintptr_t context) {
    sheetChanges[context]++;
    eventWake();
}

static bool countIs(void *context) { return *(int *)context > 0; }

typedef struct {
    int *count;
    int expected;
} countWait;
static bool countReached(void *context) {
    countWait *wait = context;
    return *wait->count >= wait->expected;
}

static bool widgetMapped(void *context) { return gtk_widget_get_mapped(context); }

// A client of the X server in another process: on `m` it maps a window of 300 × 200 at (0, 0) and on `u` it unmaps it, and it
// answers each command once the X server processed it; it ends when the check closes its end of the pipe.
static void otherClient(int commands, int answers) {
    xcb_connection_t *connection = xcb_connect(NULL, NULL);
    if (xcb_connection_has_error(connection)) _exit(2);
    xcb_screen_t *screen = xcb_setup_roots_iterator(xcb_get_setup(connection)).data;
    xcb_window_t window = xcb_generate_id(connection);
    uint32_t values[] = {screen->white_pixel, 1};
    xcb_create_window(connection, XCB_COPY_FROM_PARENT, window, screen->root, 0, 0, 300, 200, 0, XCB_WINDOW_CLASS_INPUT_OUTPUT,
        screen->root_visual, XCB_CW_BACK_PIXEL | XCB_CW_OVERRIDE_REDIRECT, values);
    char command;
    while (read(commands, &command, 1) == 1) {
        if (command == 'm') xcb_map_window(connection, window);
        else xcb_unmap_window(connection, window);
        free(xcb_get_input_focus_reply(connection, xcb_get_input_focus(connection), NULL));
        if (write(answers, "a", 1) != 1) _exit(2);
    }
    xcb_disconnect(connection);
    _exit(0);
}

// Sends command to the other client and reads its answer; a failure ends the check with what the client did not do.
static void otherCommand(GSubprocess *other, char command, const char *failure) {
    GError *error = NULL;
    char answer;
    gsize answered = 0;
    if (!g_output_stream_write_all(g_subprocess_get_stdin_pipe(other), &command, 1, NULL, NULL, &error) ||
        !g_input_stream_read_all(g_subprocess_get_stdout_pipe(other), &answer, 1, &answered, NULL, &error) || answered != 1) {
        fprintf(stderr, "FAIL: the client of the other process %s: %s\n", failure, error ? error->message : "the pipe ended");
        exit(1);
    }
}

// The installed worker runs each task on the calling thread and records that a task of the worker runs.
static bool inWorkerTask;
static void worker(sp_main_thread_task task, void *context) {
    inWorkerTask = true;
    task(context);
    inWorkerTask = false;
}
static void mainThread(sp_main_thread_task task, void *context) { task(context); }

// The changes and the releases of the occlusion observations of the check, and the calls that ran outside a task of the worker.
typedef struct {
    int changes;
    bool onScreen;
    int releases;
    int outsideWorker;
} occlusionRecord;

static void occlusionChanged(void *context, bool onScreen) {
    occlusionRecord *record = context;
    record->changes++;
    record->onScreen = onScreen;
    if (!inWorkerTask) record->outsideWorker++;
    eventWake();
}
static void occlusionReleased(void *context) {
    occlusionRecord *record = context;
    record->releases++;
    if (!inWorkerTask) record->outsideWorker++;
    eventWake();
}

typedef struct {
    occlusionRecord *record;
    int changes;
} changeWait;
static bool changed(void *context) {
    changeWait *wait = context;
    return wait->record->changes >= wait->changes;
}

static void responderCases(void) {
    GtkWindow *window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    responderWindow = window;
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    GtkWidget *first = gtk_entry_new();
    GtkWidget *second = gtk_entry_new();
    gtk_box_pack_start(GTK_BOX(box), first, FALSE, FALSE, 0);
    gtk_box_pack_start(GTK_BOX(box), second, FALSE, FALSE, 0);
    gtk_container_add(GTK_CONTAINER(window), box);
    gtk_window_move(window, 600, 0);
    gtk_widget_show_all(GTK_WIDGET(window));

    void *observation = nativeWindowObserveResponder((uintptr_t)window, 1);
    check(observation != NULL, "the first responder of a window is observed", NULL);
    gtk_window_set_focus(window, second);
    eventWait("the change of the first responder", countIs, &responderChanges[1]);
    check(responderChanges[1] == 1 && focusAtChange == second,
        "a focus change of GTK calls the change once, after GTK set the new focus widget", NULL);

    void *later = nativeWindowObserveResponder((uintptr_t)window, 2);
    gtk_window_set_focus(window, first);
    eventWait("the change of the later responder observation", countIs, &responderChanges[2]);
    check(responderChanges[1] == 1 && responderChanges[2] == 1, "a later observation of the window ends the earlier one", NULL);
    main_sp_window_end_responder_observation(observation);
    main_sp_window_end_responder_observation(later);
    gtk_window_set_focus(window, second);
    check(responderChanges[2] == 1, "an ended observation calls no change", NULL);

    void *closing = nativeWindowObserveResponder((uintptr_t)window, 3);
    gtk_widget_destroy(GTK_WIDGET(window));
    check(responderChanges[3] == 1 && focusAtChange == NULL,
        "the destruction of the window unsets its focus widget, which is the last change of the observation", NULL);
    main_sp_window_end_responder_observation(closing);
    check(responderChanges[3] == 1, "the end of an observation of a destroyed window touches no window", NULL);
    check(nativeWindowObserveResponder(0, 4) == NULL, "no window is refused", NULL);
}

static void sheetCases(void) {
    GtkWindow *window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_move(window, 600, 300);
    gtk_window_set_default_size(window, 200, 100);
    gtk_widget_show_all(GTK_WIDGET(window));
    void *observation = nativeWindowObserveSheet((uintptr_t)window, 5);
    check(observation != NULL, "the sheets of a window are observed", NULL);
    GtkWidget *dialog = gtk_message_dialog_new(window, GTK_DIALOG_MODAL, GTK_MESSAGE_INFO, GTK_BUTTONS_OK, "dialog");
    gtk_widget_show(dialog);
    eventWait("the map of the dialog", widgetMapped, dialog);
    gtk_widget_destroy(dialog);
    check(sheetChanges[5] == 0, "a dialog of GTK is a window of its own and begins no sheet", NULL);
    gtk_widget_destroy(GTK_WIDGET(window));
    main_sp_window_end_sheet_observation(observation);
    check(nativeWindowObserveSheet(0, 6) == NULL, "no window is refused", NULL);
}

static void cursorCases(void) {
    inputPage *page = inputPageOpen(0, 400);
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(page->view));
    void *observation = nativeWindowObserveCursor((uintptr_t)page->window, 7);
    check(observation != NULL, "the cursor of a window is observed", NULL);
    GdkCursor *crosshair = gdk_cursor_new_from_name(gdk_window_get_display(surface), "crosshair");
    gdk_window_set_cursor(surface, crosshair);
    check(cursorChanges[7] == 0, "a cursor of a window that is not the virtual key window calls no change", NULL);
    check(sp_input_virtual_enter(page->window), "the window becomes the virtual key window", NULL);
    gdk_window_set_cursor(surface, NULL);
    check(cursorChanges[7] == 1, "a cursor that the application sets for the virtual key window calls the change", NULL);
    // WebKitGTK sets the text cursor of the field on the GdkWindow of the web view when the pointer moves over the field.
    int before = cursorChanges[7];
    check(sp_input_pointer(page->window, 50, 215, 0, 0, 0, 0) == SP_INPUT_DELIVERED, "the pointer moves over the text field", NULL);
    countWait wait = {&cursorChanges[7], before + 1};
    eventWait("the change of the cursor of the page", countReached, &wait);
    GdkCursor *set = gdk_window_get_cursor(surface);
    GdkCursor *text = gdk_cursor_new_from_name(gdk_window_get_display(surface), "text");
    check(set != NULL && set == text, "the cursor of the page under the pointer is the cursor that the change reports", NULL);
    main_sp_input_virtual_end_cursor_observation(observation);
    int ended = cursorChanges[7];
    gdk_window_set_cursor(surface, crosshair);
    check(cursorChanges[7] == ended, "an ended observation calls no change", NULL);
    sp_input_virtual_end("the check ends the virtual key window");
    g_object_unref(text);
    g_object_unref(crosshair);
    inputPageClose(page);
    check(nativeWindowObserveCursor(0, 8) == NULL, "no window is refused", NULL);
}

// The gpuikit host holds its web views in the composition window of a GPUI window (support/gpui_window.h). The GdkWindow of the
// composition window is a top-level GdkWindow of GDK in the X window of GPUI, so the top-level GdkWindow of a web view in it is the
// GdkWindow of the composition window.
static void compositionCursorCases(void) {
    // Without a window manager the input focus PointerRoot gives the GPUI window under the pointer the focus, which makes the
    // composition window active; the focus None leaves it to the virtual key window that the case makes.
    Display *xdisplay = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    XSetInputFocus(xdisplay, None, RevertToNone, CurrentTime);
    XSync(xdisplay, False);
    gpuiWindow gpui = gpuiWindowOpen(10, 20, 640, 480);
    inputPage *page = inputPageCreate(0, 0);
    gpuiWindowTakeView(&gpui, page->window, page->view, 40, 30, 400, 300);
    page->window = gpui.window;
    inputPageWaitLoaded(page);
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(page->view));
    check(gdk_window_get_toplevel(surface) == gtk_widget_get_window(GTK_WIDGET(page->window)),
        "the top-level GdkWindow of a web view of a composition window is the GdkWindow of the composition window", NULL);
    void *observation = nativeWindowObserveCursor((uintptr_t)page->window, 9);
    check(observation != NULL, "the cursor of a composition window is observed", NULL);
    if (!sp_input_virtual_enter(page->window) || !sp_input_virtual_is(page->window)) {
        fprintf(stderr, "FAIL: the composition window does not become the virtual key window\n");
        exit(1);
    }
    GdkCursor *crosshair = gdk_cursor_new_from_name(gdk_window_get_display(surface), "crosshair");
    gdk_window_set_cursor(surface, crosshair);
    check(cursorChanges[9] == 1, "a cursor of a web view of a composition window calls the change of its window", NULL);
    // The text field of the page lies at (50, 215) of the page, which lies at (40, 30) of the GPUI window.
    int before = cursorChanges[9];
    check(sp_input_pointer(page->window, 90, 245, 0, 0, 0, 0) == SP_INPUT_DELIVERED,
        "the pointer moves over the text field of the page of a composition window", NULL);
    if (cursorChanges[9] > 0) {
        countWait wait = {&cursorChanges[9], before + 1};
        eventWait("the change of the cursor of the page of a composition window", countReached, &wait);
        GdkCursor *text = gdk_cursor_new_from_name(gdk_window_get_display(surface), "text");
        check(gdk_window_get_cursor(surface) == text,
            "the cursor of the page of a composition window under the pointer is the cursor that the change reports", NULL);
        g_object_unref(text);
    }
    main_sp_input_virtual_end_cursor_observation(observation);
    sp_input_virtual_end("the check ends the virtual key window");
    g_object_unref(crosshair);
    gpuiWindowClose(&gpui);
    inputPageForget(page);
}

static void occlusionCases(void) {
    mainWindow shown = mainWindowCreate(0, 0, 200, 150, "<body style=\"margin:0;background:rgb(20,120,200)\"></body>");
    gtk_widget_show(GTK_WIDGET(shown.window));
    mainWindowWaitLoaded(shown);
    occlusionRecord record = {0};
    check(main_sp_window_observe_occlusion((uintptr_t)shown.window, occlusionChanged, occlusionReleased, &record),
        "the occlusion of a window is observed", NULL);
    check(record.changes == 0, "the start of the observation calls no change", NULL);

    // GSubprocess opens the ends of the pipes of the check close-on-exec, so a WebKit process that starts while the client runs
    // holds no end of the command pipe, and the client reads the end of its commands when the check closes its end.
    GError *spawnError = NULL;
    GSubprocess *other = g_subprocess_new(G_SUBPROCESS_FLAGS_STDIN_PIPE | G_SUBPROCESS_FLAGS_STDOUT_PIPE, &spawnError,
        "/proc/self/exe", "--other-client", NULL);
    if (other == NULL) {
        fprintf(stderr, "FAIL: the client of the other process does not start: %s\n", spawnError->message);
        exit(1);
    }
    otherCommand(other, 'm', "maps no window");
    changeWait covered = {&record, 1};
    eventWait("the change of a window that another process covers", changed, &covered);
    check(record.changes == 1 && !record.onScreen, "a window of another process that covers the window calls the change off screen",
        NULL);
    otherCommand(other, 'u', "unmaps no window");
    changeWait uncovered = {&record, 2};
    eventWait("the change of a window that no window covers again", changed, &uncovered);
    check(record.changes == 2 && record.onScreen, "the unmap of the cover calls the change on screen", NULL);
    const test_record *event = testRecordFind("native.window.occlusion", NULL, NULL);
    check(event && json_object_has_member(event->object, "visible") && json_object_has_member(event->object, "window"),
        "a change stores native.window.occlusion with the window and whether it is visible", event ? event->fields : NULL);

    gtk_widget_hide(GTK_WIDGET(shown.window));
    changeWait hidden = {&record, 3};
    eventWait("the change of a hidden window", changed, &hidden);
    check(record.changes == 3 && !record.onScreen, "the hide of the window calls the change off screen", NULL);

    occlusionRecord replaced = {0};
    check(main_sp_window_observe_occlusion((uintptr_t)shown.window, occlusionChanged, occlusionReleased, &replaced) &&
              record.releases == 1,
        "a later observation of the window replaces the earlier one and releases its context", NULL);
    gtk_widget_destroy(GTK_WIDGET(shown.window));
    check(replaced.releases == 1 && record.releases == 1, "the destruction of the window ends the observation and releases its context",
        NULL);
    char outside[96];
    snprintf(outside, sizeof outside, "%d of %d calls outside a task of the worker", record.outsideWorker + replaced.outsideWorker,
        record.changes + record.releases + replaced.changes + replaced.releases);
    check(record.outsideWorker == 0 && replaced.outsideWorker == 0,
        "each change and each release of the occlusion runs in a task of the worker", outside);
    occlusionRecord refused = {0};
    check(!main_sp_window_observe_occlusion(0, occlusionChanged, occlusionReleased, &refused) && refused.releases == 0,
        "no window is refused, and the context stays with the caller", NULL);

    GError *endError = NULL;
    check(g_output_stream_close(g_subprocess_get_stdin_pipe(other), NULL, &endError) &&
              g_subprocess_wait_check(other, NULL, &endError),
        "the client of the other process ends at the end of its commands", endError ? endError->message : NULL);
    g_clear_error(&endError);
    g_object_unref(other);
}

// The changes and the release of a scale observation of the check.
typedef struct {
    int changes;
    int scale;
    int releases;
} scaleRecord;

static void scaleChanged(void *context, int scale) {
    scaleRecord *record = context;
    record->changes++;
    record->scale = scale;
    eventWake();
}
static void scaleReleased(void *context) {
    ((scaleRecord *)context)->releases++;
    eventWake();
}
static bool scaleChangeCame(void *context) { return ((scaleRecord *)context)->changes > 0; }

// GDK of X11 takes the scale of its windows from GDK_SCALE or the XSETTINGS of the display, and gdk_x11_display_set_window_scale
// sets it for the display at most once, so the case changes the scale of every window of the check and runs last.
static void scaleCases(void) {
    mainWindow shown = mainWindowCreate(0, 0, 200, 150, "<body></body>");
    gtk_widget_show(GTK_WIDGET(shown.window));
    mainWindowWaitLoaded(shown);
    int before = gtk_widget_get_scale_factor(GTK_WIDGET(shown.window));
    scaleRecord record = {0};
    check(main_sp_window_observe_scale((uintptr_t)shown.window, scaleChanged, scaleReleased, &record),
        "the scale factor of a window is observed", NULL);
    check(record.changes == 0, "the start of the observation calls no change", NULL);
    gdk_x11_display_set_window_scale(gtk_widget_get_display(GTK_WIDGET(shown.window)), before + 1);
    eventWait("the change of the scale factor of the window", scaleChangeCame, &record);
    char detail[96];
    snprintf(detail, sizeof detail, "%d change(s) to %d, from %d", record.changes, record.scale, before);
    check(record.changes == 1 && record.scale == before + 1 &&
              record.scale == gtk_widget_get_scale_factor(GTK_WIDGET(shown.window)),
        "a change of the scale of the window calls the change once with the new scale factor", detail);
    check(record.releases == 0, "the observation keeps its context while the window lives", NULL);
    gtk_widget_destroy(GTK_WIDGET(shown.window));
    check(record.releases == 1, "the destruction of the window ends the observation and releases its context once", NULL);
    scaleRecord refused = {0};
    check(!main_sp_window_observe_scale(0, scaleChanged, scaleReleased, &refused) && refused.releases == 0,
        "no window is refused, and the context stays with the caller", NULL);
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "--other-client") == 0) otherClient(STDIN_FILENO, STDOUT_FILENO);
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted", NULL);
    inputPageStart(&argc, &argv);
    hostInstallMainThread(worker, mainThread);
#define FIELD(mode, result, name, parameters, arguments) .name = unused_##name,
    sp_host_callbacks table = {SP_HOST_CALLBACKS(FIELD)};
#undef FIELD
    table.native_responder_changed = responderChanged;
    table.native_cursor_changed = cursorChanged;
    table.native_sheet_changed = sheetChanged;
    const char *failure = sp_host_callbacks_install(&table);
    if (failure) {
        fprintf(stderr, "FAIL: the callback table does not install: %s\n", failure);
        return 1;
    }
    responderCases();
    sheetCases();
    cursorCases();
    compositionCursorCases();
    occlusionCases();
    scaleCases();
    mainWindowEnd();
    return failures ? 1 : 0;
}
