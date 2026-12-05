// The layout transaction of a window and its presentation waits through the host API (host_api_layout.h,
// packages/native/src/platform/linux/surface_layout_linux.h): preparations start, extend, wait and commit by window; a joined
// view defers the commit until it presents or its join is abandoned; a load that commits a new document during a presentation
// update ends it by the presentation of that document; cancels refuse waiting preparations; the drawing notice of
// the main page ends the drawing presentation; the settled wait waits for the end of the transaction of its window; the refresh
// wait follows the frame clock of the window; a press or a key down of a person or of an injection ends the open transactions;
// the settled wait waits for the modal web views and the reveal of its window, and for no document region, and the settle state
// names its stage; the layout
// trace records the stages of each transaction; and the destroy of a window ends what it held.
//
// The main page of the checked window moves a box in every animation frame, so a rendering update is in flight when a DOM change
// starts, the state in which the after-paint after a script reply does not show the change
// (frame_clock_presentation_test). The pixel checks record that the presentation waits ended after the window showed the change
// in that state; WebKitGTK states no end of the presentation of a rendering update, so the waits rest on the animation frames of
// the page (surface_layout_linux.h).
#include "document_view.h"
#include "host_api_capture.h"
#include "host_api_document.h"
#include "host_api_layout.h"
#include "host_api_webview.h"
#include "host_api_window.h"
#include "input_inject.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "observe.h"
#include "surface_layout_linux.h"
#include "webview_geometry.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "window_facts_linux.h"

#include <X11/extensions/Xrandr.h>
#include <gdk/gdkx.h>
#include <glib/gstdio.h>
#include <json-glib/json-glib.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The answers of the host callbacks by context: a context is the index of an answer, which counts its calls and keeps the last
// value.
enum { ANSWERS = 128 };
typedef struct {
    int calls;
    bool allowed;
    char *text;
    double time;
    void *pointer;
    // The modal presentations and the reveals that the settled waits of the process had waited for at a settled answer.
    unsigned long long modals, reveals;
} hostAnswer;
static hostAnswer answers[ANSWERS];

static void layoutReady(uintptr_t context, bool allowed) {
    answers[context].calls++;
    answers[context].allowed = allowed;
}
static void joinEnded(uintptr_t context, char *reason) {
    answers[context].calls++;
    free(answers[context].text);
    answers[context].text = reason ? strdup(reason) : NULL;
}
static void presentationDone(uintptr_t context) { answers[context].calls++; }
static void drawnDone(uintptr_t context, char *failure) {
    answers[context].calls++;
    free(answers[context].text);
    answers[context].text = failure ? strdup(failure) : NULL;
}
static void settledDone(uintptr_t context, double time, char *message) {
    answers[context].calls++;
    answers[context].modals = sp_observe_count("surface_layout.settled_modal");
    answers[context].reveals = sp_observe_count("surface_layout.settled_reveal");
    answers[context].time = time;
    free(answers[context].text);
    // The message passes to the host, which frees it.
    answers[context].text = message;
}
static void settledPresent(uintptr_t context, void *completion) {
    answers[context].calls++;
    answers[context].pointer = completion;
}
static void settledPresentEnded(uintptr_t context) { answers[context].calls++; }

static GtkWindow *startedWindow, *endedWindow;
static int startedCount, endedCount;
static void layoutStarted(uintptr_t window) {
    startedWindow = (GtkWindow *)window;
    startedCount++;
}
static void layoutEnded(uintptr_t window) {
    endedWindow = (GtkWindow *)window;
    endedCount++;
}

// The answer of a refresh wait: its time and failure, and the frame time of the frame clock of the window when it answered (ms,
// CLOCK_MONOTONIC).
typedef struct {
    bool answered;
    double time, frameTime;
    char *failure;
    GtkWindow *window;
} refreshAnswer;
static void refreshDone(double time, const char *failure, void *context) {
    refreshAnswer *answer = context;
    answer->answered = true;
    answer->time = time;
    answer->failure = failure ? strdup(failure) : NULL;
    GdkFrameClock *clock = sp_widget_frame_clock(GTK_WIDGET(answer->window));
    answer->frameTime = clock ? (double)gdk_frame_clock_get_frame_time(clock) / 1000.0 : NAN;
}
static bool refreshAnswered(void *context) { return ((refreshAnswer *)context)->answered; }

// Starts a refresh wait of window through the library and waits for its answer.
static refreshAnswer refreshOnce(GtkWindow *window, const char *what) {
    refreshAnswer answer = {.window = window};
    sp_surface_layout_after_refresh(window, refreshDone, &answer);
    eventWait(what, refreshAnswered, &answer);
    return answer;
}

// Gives the first CRTC of the X server through display a mode of width × height whose dot clock makes hertz frames per second,
// and returns the mode.
static RRMode setRate(Display *display, RROutput output, RRCrtc crtc, int width, int height, const char *name,
    unsigned long hertz) {
    enum { H_TOTAL = 1440, V_TOTAL = 823 };
    Window root = DefaultRootWindow(display);
    XRRModeInfo info = {.width = width, .height = height, .dotClock = (unsigned long)H_TOTAL * V_TOTAL * hertz,
        .hTotal = H_TOTAL, .vTotal = V_TOTAL, .name = (char *)name, .nameLength = strlen(name)};
    RRMode mode = XRRCreateMode(display, root, &info);
    XRRAddOutputMode(display, output, mode);
    XRRScreenResources *resources = XRRGetScreenResources(display, root);
    Status status = XRRSetCrtcConfig(display, resources, crtc, CurrentTime, 0, 0, mode, RR_Rotate_0, &output, 1);
    XRRFreeScreenResources(resources);
    XSync(display, False);
    if (status != RRSetConfigSuccess) {
        fprintf(stderr, "FAIL: the X server sets no mode of %lu Hz: status %d\n", hertz, status);
        exit(1);
    }
    return mode;
}

typedef struct {
    GtkWindow *window;
    int millihertz;
} monitorRateWait;
static bool monitorRateIs(void *context) {
    monitorRateWait *wait = context;
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(wait->window));
    return gdk_monitor_get_refresh_rate(gdk_display_get_monitor_at_window(gdk_window_get_display(surface), surface)) ==
        wait->millihertz;
}

static bool answered(void *context) { return answers[(uintptr_t)context].calls > 0; }
static void waitAnswer(uintptr_t context, const char *what) { eventWait(what, answered, (void *)context); }

typedef struct {
    const char *source;
    unsigned long long count;
} countWait;
static bool counted(void *context) {
    countWait *wait = context;
    return sp_observe_count(wait->source) >= wait->count;
}

// Puts an event of a person into the event queue of GDK, from which the event function of the library takes it, as it takes an
// event that GDK reads from the X server: a key event of the left Shift key or a press or release of the first button at the
// point 10, 10 of the content of window.
static void putPersonEvent(GtkWindow *window, GdkEventType type) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    GdkDisplay *display = gdk_window_get_display(surface);
    GdkSeat *seat = gdk_display_get_default_seat(display);
    GdkEvent *event = gdk_event_new(type);
    if (type == GDK_KEY_PRESS || type == GDK_KEY_RELEASE) {
        GdkKeymapKey *keys = NULL;
        gint count = 0;
        if (!gdk_keymap_get_entries_for_keyval(gdk_keymap_get_for_display(display), GDK_KEY_Shift_L, &keys, &count) ||
            count == 0) {
            fprintf(stderr, "FAIL: the keymap of the display has no left Shift key\n");
            exit(1);
        }
        event->key.window = g_object_ref(surface);
        event->key.time = GDK_CURRENT_TIME;
        event->key.keyval = GDK_KEY_Shift_L;
        event->key.hardware_keycode = (guint16)keys[0].keycode;
        event->key.is_modifier = 1;
        g_free(keys);
        gdk_event_set_device(event, gdk_seat_get_keyboard(seat));
    } else {
        event->button.window = g_object_ref(surface);
        event->button.time = GDK_CURRENT_TIME;
        event->button.button = 1;
        event->button.x = 10;
        event->button.y = 10;
        gdk_event_set_device(event, gdk_seat_get_pointer(seat));
    }
    gdk_display_put_event(display, event);
    gdk_event_free(event);
}

static bool queueDispatched(void *context) {
    (void)context;
    return !gdk_events_pending();
}

static double nowMs(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return now.tv_sec * 1000.0 + now.tv_nsec / 1e6;
}

// The busy page: one color fills the page, and a box in the top 20 pixels moves in every animation frame. The sampled pixel is
// below the box.
static const char *BUSY_PAGE =
    "<!doctype html><html><body style='margin:0;background:rgb(255,0,0)'>"
    "<div id=box style='position:absolute;left:0;top:0;width:20px;height:20px;background:rgb(0,255,0)'></div>"
    "<script>let x=0;function step(){x=(x+1)%200;box.style.left=x+'px';requestAnimationFrame(step)}"
    "requestAnimationFrame(step)</script></body></html>";
static const char *IDLE_PAGE = "<!doctype html><html><body style='margin:0;background:rgb(255,255,255)'></body></html>";
enum { SAMPLE_X = 120, SAMPLE_Y = 100 };

static void runScript(WebKitWebView *view, const char *script) {
    webkit_web_view_evaluate_javascript(view, script, -1, NULL, NULL, NULL, NULL, NULL);
}

static void modalLoadChanged(WebKitWebView *view, WebKitLoadEvent event, gpointer loaded) {
    (void)view;
    if (event == WEBKIT_LOAD_FINISHED) *(bool *)loaded = true;
}
static bool isTrue(void *flag) { return *(bool *)flag; }

// The answer of a presentation update of the library (sp_surface_layout_after_view_presentation): whether it came and its
// failure.
typedef struct {
    bool answered;
    char *failure;
} presentationAnswer;
static void presentationAnswered(const char *failure, void *context) {
    presentationAnswer *answer = context;
    answer->answered = true;
    answer->failure = failure ? strdup(failure) : NULL;
}
static bool presentationAnswerCame(void *context) { return ((presentationAnswer *)context)->answered; }

// Reads the settle state of the library (main_surfaceLayoutSettleState) as a JSON object, which the caller releases.
static JsonObject *settleState(void) {
    char *text = main_surfaceLayoutSettleState();
    GError *error = NULL;
    JsonNode *root = json_from_string(text, &error);
    if (!root || !JSON_NODE_HOLDS_OBJECT(root)) {
        fprintf(stderr, "FAIL: the settle state is no JSON object: %s: %s\n", text, error ? error->message : "not an object");
        exit(1);
    }
    free(text);
    JsonObject *state = json_object_ref(json_node_get_object(root));
    json_node_unref(root);
    return state;
}

// Removes the folder of the check and everything in it.
static void removeTree(const char *path) {
    if (g_file_test(path, G_FILE_TEST_IS_DIR) && !g_file_test(path, G_FILE_TEST_IS_SYMLINK)) {
        GDir *dir = g_dir_open(path, 0, NULL);
        for (const char *name; dir && (name = g_dir_read_name(dir));) {
            char *child = g_build_filename(path, name, NULL);
            removeTree(child);
            g_free(child);
        }
        if (dir) g_dir_close(dir);
    }
    if (g_remove(path) != 0) fprintf(stderr, "FAIL: %s is not removed\n", path);
}

static bool stored(void *data) { return ((const char *)data)[0] != '\0'; }
static char storeEnd[256];
static void storeClosed(void *context, const char *error) {
    (void)context;
    g_strlcpy(storeEnd, error ? error : "closed", sizeof storeEnd);
}

static void setColor(WebKitWebView *view, unsigned long rgb) {
    char script[96];
    snprintf(script, sizeof script, "document.body.style.background='#%06lx'", rgb);
    runScript(view, script);
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    sp_host_callbacks callbacks = {0};
#define INITIALIZE(mode, result, name, parameters, arguments) callbacks.name = unused_##name;
    SP_HOST_CALLBACKS(INITIALIZE)
    callbacks.native_layout_ready = layoutReady;
    callbacks.native_join_ended = joinEnded;
    callbacks.native_presentation_done = presentationDone;
    callbacks.native_drawn_done = drawnDone;
    callbacks.native_settled_done = settledDone;
    callbacks.native_settled_present = settledPresent;
    callbacks.native_settled_present_ended = settledPresentEnded;
    callbacks.native_layout_started = layoutStarted;
    callbacks.native_layout_ended = layoutEnded;
    const char *installed = sp_host_callbacks_install(&callbacks);
    if (installed) {
        fprintf(stderr, "FAIL: the callback table is not installed: %s\n", installed);
        return 1;
    }
    nativeLayoutObserve();

    mainWindow main = mainWindowCreate(0, 0, 240, 160, BUSY_PAGE);
    mainWindow other = mainWindowCreate(300, 0, 240, 160, IDLE_PAGE);
    gtk_widget_show(GTK_WIDGET(main.window));
    gtk_widget_show(GTK_WIDGET(other.window));
    mainWindowWaitLoaded(main);
    mainWindowWaitLoaded(other);
    mainWindowWaitPixel(main.window, SAMPLE_X, SAMPLE_Y, 0xff0000, "the main page shows its color");
    mainWindowWaitPixel(other.window, SAMPLE_X, SAMPLE_Y, 0xffffff, "the other page shows its color");
    char *registered = nativeWindowSetMainWebview((uintptr_t)main.window);
    check(registered == NULL, "the main web view of the checked window is registered");
    free(registered);
    uintptr_t window = (uintptr_t)main.window, otherWindow = (uintptr_t)other.window;
    WebKitWebView *view = other.webview;

    // A preparation opens the transaction of its window, and a later one extends it; only the newest commits.
    nativeWindowLayoutBegin(window, 101, 1);
    check(answers[1].calls == 1 && answers[1].allowed && startedWindow == main.window && startedCount == 1,
          "a preparation starts in the turn of its request and the observer learns of the start");
    nativeWindowLayoutBegin(window, 102, 2);
    check(answers[2].calls == 1 && answers[2].allowed, "a later preparation extends the open transaction");
    check(!main_surfaceLayoutCommit(window, 101), "an earlier preparation does not commit an extended transaction");
    check(main_surfaceLayoutCommit(window, 102) && endedCount == 1 && endedWindow == main.window,
          "the newest preparation commits the transaction and the observer learns of the end");
    check(!main_surfaceLayoutCommit(window, 102), "a committed transaction does not commit again");

    // A joined view defers the commit until it presents; a preparation of the window waits for that end, and the transaction of
    // another window does not.
    nativeWindowLayoutBegin(window, 301, 3);
    check(!nativeWindowJoinView(window, 300, view, 4), "a view joins no transaction of another ticket");
    check(nativeWindowJoinView(window, 301, view, 5) && surfaceLayoutViewJoinCount(main.window) == 1,
          "a view joins the open transaction");
    check(main_surfaceLayoutCommit(window, 301) && surfaceLayoutIsPreparing(main.window) && endedCount == 1,
          "the commit of a transaction with a joined view waits for the view");
    check(!nativeWindowJoinView(window, 301, view, 6), "a view joins no transaction whose commit has begun");
    nativeWindowLayoutBegin(window, 302, 7);
    check(answers[7].calls == 0, "a preparation waits while the commit of its window waits for a joined view");
    nativeWindowLayoutBegin(otherWindow, 401, 8);
    check(answers[8].calls == 1 && answers[8].allowed, "the transaction of another window starts at once");
    waitAnswer(5, "the joined view presents");
    check(answers[5].calls == 1 && answers[5].text == NULL, "the join ends once by the presentation of the view");
    check(!surfaceLayoutIsPreparing(main.window) && endedCount == 2, "the presentation of the last joined view commits");
    check(answers[7].calls == 0, "the waiting preparation starts in a later turn than the end of the transaction");
    waitAnswer(7, "the waiting preparation starts");
    check(answers[7].allowed && main_surfaceLayoutCommit(window, 302), "the waiting preparation starts and commits");
    check(main_surfaceLayoutCommit(otherWindow, 401), "the transaction of the other window commits");

    // An abandon ends the join without a presentation, and the later presentation of the view calls nothing.
    nativeWindowLayoutBegin(window, 303, 9);
    unsigned long long paints = sp_observe_count("surface_layout.presentation_paint");
    check(nativeWindowJoinView(window, 303, view, 10) && main_surfaceLayoutCommit(window, 303),
          "the abandon fixture defers its commit");
    check(main_surfaceLayoutAbandonView(window, view) && !surfaceLayoutIsPreparing(main.window),
          "the abandon of the last joined view commits the transaction");
    check(!main_surfaceLayoutAbandonView(window, view), "a second abandon finds no join");
    countWait paint = {"surface_layout.presentation_paint", paints + 1};
    eventWait("the presentation of the abandoned view", counted, &paint);
    check(answers[10].calls == 0, "the presentation of an abandoned join calls nothing");

    // The destroy of a joined view ends its join with the reason closed in the turn of the destroy, and the deferred commit ends.
    mainWindow closing = mainWindowCreate(0, 200, 120, 80, IDLE_PAGE);
    gtk_widget_show(GTK_WIDGET(closing.window));
    mainWindowWaitLoaded(closing);
    nativeWindowLayoutBegin(window, 304, 70);
    check(nativeWindowJoinView(window, 304, closing.webview, 71) && main_surfaceLayoutCommit(window, 304),
          "the close fixture defers its commit");
    int ended = endedCount;
    gtk_widget_destroy(GTK_WIDGET(closing.webview));
    check(answers[71].calls == 1 && answers[71].text && strcmp(answers[71].text, "closed") == 0,
          "the destroy of a joined view ends its join with the reason closed");
    check(!surfaceLayoutIsPreparing(main.window) && endedCount == ended + 1,
          "the destroy of the last joined view commits the transaction");
    gtk_widget_destroy(GTK_WIDGET(closing.window));

    // A load that commits a new document while the presentation update of its web view waits, as the first load of a new view
    // does when the view joins its transaction, ends the wait by the presentation of the new document. The script of the wait
    // ran in the document that the load replaced, whose animation frames never run, so its promise is collected unanswered; the
    // collection request makes that collection happen before the wait is judged.
    unsigned long long documents = sp_observe_count("surface_layout.presentation_document");
    bool replaced = false;
    g_signal_connect(view, "load-changed", G_CALLBACK(modalLoadChanged), &replaced);
    webkit_web_view_load_html(view, IDLE_PAGE, NULL);
    presentationAnswer replacedPresentation = {0};
    sp_surface_layout_after_view_presentation(view, presentationAnswered, &replacedPresentation);
    eventWait("the load that replaces the document finishes", isTrue, &replaced);
    g_signal_handlers_disconnect_by_func(view, modalLoadChanged, &replaced);
    check(main_sp_webview_collect_garbage(view), "the collection request of the replaced document is sent");
    eventWait("the presentation update across the new document answers", presentationAnswerCame, &replacedPresentation);
    printf("presentation across a new document: %s\n", replacedPresentation.failure ? replacedPresentation.failure : "presented");
    check(replacedPresentation.failure == NULL, "a load that commits a new document during the wait ends it by its presentation");
    check(sp_observe_count("surface_layout.presentation_document") > documents,
          "the counter records the document that the load committed during the wait");
    free(replacedPresentation.failure);

    // The cancel of a ticket refuses that waiting preparation; the cancel of the open ticket ends its joins without a call.
    nativeWindowLayoutBegin(window, 305, 11);
    check(nativeWindowJoinView(window, 305, view, 12) && main_surfaceLayoutCommit(window, 305),
          "the ticket cancel fixture defers its commit");
    nativeWindowLayoutBegin(window, 306, 13);
    nativeWindowLayoutBegin(window, 307, 14);
    main_surfaceLayoutCancelTicket(window, 306);
    check(answers[13].calls == 1 && !answers[13].allowed && answers[14].calls == 0,
          "the cancel of a waiting ticket refuses only that preparation");
    ended = endedCount;
    main_surfaceLayoutCancelTicket(window, 305);
    check(!surfaceLayoutIsPreparing(main.window) && endedCount == ended + 1 && answers[12].calls == 0,
          "the cancel of the open ticket ends the transaction and its joins without a call");
    waitAnswer(14, "the preparation after the cancelled ticket starts");
    check(answers[14].allowed && main_surfaceLayoutCommit(window, 307), "the preparation after the cancelled ticket commits");

    // The cancel of the window refuses every waiting preparation and ends the transaction.
    nativeWindowLayoutBegin(window, 310, 15);
    check(nativeWindowJoinView(window, 310, view, 16) && main_surfaceLayoutCommit(window, 310),
          "the window cancel fixture defers its commit");
    nativeWindowLayoutBegin(window, 311, 17);
    main_surfaceLayoutCancel(window);
    check(answers[17].calls == 1 && !answers[17].allowed && !surfaceLayoutIsPreparing(main.window) && answers[16].calls == 0,
          "the cancel of the window refuses its waiting preparation and ends its transaction");
    main_surfaceLayoutCancel(window);
    check(!surfaceLayoutIsPreparing(main.window), "the cancel of a window without a transaction changes nothing");

    // A press or a key down ends every open transaction at once: a join that has not presented ends with the reason input, a
    // preparation whose commit had not begun commits once afterward, and a key release ends nothing.
    nativeWindowLayoutBegin(window, 320, 60);
    check(nativeWindowJoinView(window, 320, view, 61), "the input fixture joins a view before its commit");
    nativeWindowLayoutBegin(otherWindow, 420, 62);
    check(answers[60].allowed && answers[62].allowed, "the input fixture opens a transaction in each window");
    putPersonEvent(main.window, GDK_KEY_RELEASE);
    eventWait("the key release of a person is dispatched", queueDispatched, NULL);
    check(surfaceLayoutIsPreparing(main.window) && surfaceLayoutIsPreparing(other.window), "a key release ends no transaction");
    unsigned long long inputEnds = sp_observe_count("surface_layout.input_end");
    ended = endedCount;
    putPersonEvent(main.window, GDK_KEY_PRESS);
    countWait keyEnd = {"surface_layout.input_end", inputEnds + 2};
    eventWait("the key down of a person ends the transactions", counted, &keyEnd);
    check(!surfaceLayoutIsPreparing(main.window) && !surfaceLayoutIsPreparing(other.window) && endedCount == ended + 2,
          "the key down of a person ends the transaction of every window");
    check(answers[61].calls == 1 && answers[61].text && strcmp(answers[61].text, "input") == 0,
          "the join that had not presented ends with the reason input");
    nativeWindowLayoutBegin(window, 321, 63);
    check(answers[63].allowed && main_surfaceLayoutCommit(window, 320) && !main_surfaceLayoutCommit(window, 320),
          "the commit of a preparation that input ended succeeds once after a newer preparation started");
    check(main_surfaceLayoutCommit(window, 321) && main_surfaceLayoutCommit(otherWindow, 420),
          "the newer preparation and the preparation of the other window commit");
    putPersonEvent(main.window, GDK_KEY_RELEASE);
    eventWait("the key release of the fixture is dispatched", queueDispatched, NULL);

    nativeWindowLayoutBegin(window, 322, 64);
    check(nativeWindowJoinView(window, 322, view, 65) && main_surfaceLayoutCommit(window, 322),
          "the press fixture defers its commit");
    inputEnds = sp_observe_count("surface_layout.input_end");
    putPersonEvent(main.window, GDK_BUTTON_PRESS);
    putPersonEvent(main.window, GDK_BUTTON_RELEASE);
    countWait pressEnd = {"surface_layout.input_end", inputEnds + 1};
    eventWait("the press of a person ends the transaction", counted, &pressEnd);
    check(!surfaceLayoutIsPreparing(main.window) && answers[65].calls == 1 && answers[65].text &&
              strcmp(answers[65].text, "input") == 0,
          "the press of a person ends a deferred commit and its join with the reason input");
    check(!main_surfaceLayoutCommit(window, 322), "a commit that had begun before the press does not commit again");
    eventWait("the press of the fixture is dispatched", queueDispatched, NULL);

    nativeWindowLayoutBegin(window, 323, 66);
    check(sp_input_key(main.window, "ArrowLeft", NULL, 0, false, NULL) == SP_INPUT_DELIVERED && surfaceLayoutIsPreparing(main.window),
          "an injected key release ends no transaction");
    check(sp_input_key(main.window, "ArrowLeft", NULL, 0, true, NULL) == SP_INPUT_DELIVERED && !surfaceLayoutIsPreparing(main.window),
          "an injected key down ends the transaction in its call");
    check(sp_input_key(main.window, "ArrowLeft", NULL, 0, false, NULL) == SP_INPUT_DELIVERED, "the injected key rises");
    check(main_surfaceLayoutCommit(window, 323), "the commit of the preparation that the injected key ended succeeds");

    // The drawing presentation of a preparation waits for the drawing notice of the page and ends at the paint after the next
    // animation frame; a notice of the open preparation makes a later preparation wait for its commit.
    check(!nativeWindowAfterDrawn(otherWindow, 7, 18), "a window without a registered main page has no drawing wait");
    nativeWindowLayoutBegin(window, 7, 19);
    check(nativeWindowAfterDrawn(window, 7, 20), "the drawing wait of the open preparation starts");
    check(answers[20].calls == 0, "the drawing wait waits for the drawing notice");
    runScript(main.webview, "document.body.style.background='#0000ff';"
                            "requestAnimationFrame(() => webkit.messageHandlers.surfaceDrawn.postMessage(7))");
    waitAnswer(20, "the drawing of the preparation presents");
    check(answers[20].text == NULL, "the drawing presentation ends without a failure");
    check(mainWindowPixel(main.window, SAMPLE_X, SAMPLE_Y) == 0x0000ff,
          "the window shows the drawing when the drawing presentation ends");
    check(nativeWindowAfterDrawn(window, 7, 21) && answers[21].calls == 1 && answers[21].text == NULL,
          "a drawing wait after the presentation ends at once");
    nativeWindowLayoutBegin(window, 8, 22);
    check(answers[22].calls == 0, "a preparation waits for the commit of a preparation whose drawing is in the document");
    check(main_surfaceLayoutCommit(window, 7), "the presented preparation commits");
    waitAnswer(22, "the preparation after the presented one starts");
    check(answers[22].allowed && main_surfaceLayoutCommit(window, 8), "the preparation after the presented one commits");

    // The presentation wait of the main page ends after the window shows a DOM change made while an update is in flight.
    int shown = 0;
    for (int change = 0; change < 6; change++) {
        unsigned long rgb = change % 2 ? 0x0000ff : 0x00ffff;
        uintptr_t context = 23 + change;
        setColor(main.webview, rgb);
        check(nativeWindowAfterPresentation(window, context), "the presentation wait of the main page starts");
        waitAnswer(context, "the main page presents");
        if (mainWindowPixel(main.window, SAMPLE_X, SAMPLE_Y) == rgb) shown++;
    }
    check(shown == 6, "the window shows each DOM change when the presentation wait of the main page ends");
    check(!nativeWindowAfterPresentation(otherWindow, 30), "a window without a registered main page has no presentation wait");
    setColor(other.webview, 0x00ff00);
    check(nativeWebviewAfterPresentation(other.webview, 31), "the presentation wait of a web view starts");
    waitAnswer(31, "the web view presents");
    check(mainWindowPixel(other.window, SAMPLE_X, SAMPLE_Y) == 0x00ff00,
          "the window of a web view shows its DOM change when the presentation wait of the web view ends");

    // The settled wait waits for the end of the transaction of its window.
    nativeWindowLayoutBegin(window, 40, 32);
    void *present = nativeWindowMainPresentation(window);
    check(present != NULL && nativeWindowMainPresentation(otherWindow) == NULL,
          "a window with a registered main page has a main presentation, and another window none");
    nativeWindowAfterSettled(window, present, 33);
    check(nativeWindowAfterPresentation(window, 34), "a presentation wait runs while the settled wait waits");
    waitAnswer(34, "the main page presents while the transaction is open");
    check(answers[33].calls == 0, "the settled wait does not end while the transaction of its window is open");
    double committed = nowMs();
    check(main_surfaceLayoutCommit(window, 40), "the transaction of the settled wait commits");
    waitAnswer(33, "the settled wait ends");
    check(answers[33].text == NULL && answers[33].time >= committed,
          "the settled wait ends after the commit with the time of a later paint of the window");
    main_surfaceLayoutInjectSettledFailure();
    nativeWindowAfterSettled(window, nativeWindowMainPresentation(window), 35);
    check(answers[35].calls == 1 && answers[35].text && strcmp(answers[35].text, "injected native presentation failure") == 0,
          "an injected failure fails the next settled wait once");
    nativeWindowAfterSettled(window, NULL, 36);
    check(answers[36].calls == 1 && answers[36].text && strstr(answers[36].text, "no presentation"),
          "a settled wait without a presentation fails");

    // A settled wait with a presentation of the host asks the host and releases the presentation after its answer.
    void *function = nativeFunctionPresentation(37);
    nativeWindowAfterSettled(window, function, 38);
    check(answers[37].calls == 1 && answers[37].pointer != NULL, "the settled wait asks the presentation of the host");
    main_sp_host_presentation_complete(answers[37].pointer, NULL);
    waitAnswer(38, "the settled wait with a presentation of the host ends");
    check(answers[38].text == NULL && answers[37].calls == 2,
          "the settled wait ends after the presentation of the host and releases it once");

    // The settled wait waits for each shown modal web view of its window after the main page, then for the reveal of the window,
    // and the settle state names the open transaction of the window and the stage of the wait. A modal web view is a native web
    // view of the window composition, as nativeWebviewCreate places it.
    GtkWidget *modal = webkit_web_view_new_with_related_view(main.webview);
    const char *added = NULL;
    check(sp_composition_add_view(sp_window_composition(main.window), WEBKIT_WEB_VIEW(modal), &added),
          "the modal web view stands in the window composition");
    sp_composition_view_frame(modal, 0, 0, 40, 20);
    gtk_widget_show(modal);
    bool modalLoaded = false;
    g_signal_connect(modal, "load-changed", G_CALLBACK(modalLoadChanged), &modalLoaded);
    webkit_web_view_load_html(WEBKIT_WEB_VIEW(modal), IDLE_PAGE, NULL);
    eventWait("the load of the modal web view finishes", isTrue, &modalLoaded);
    // A document region is a web view in the native plane of a surface host and no modal web view, so the settled wait waits for
    // no presentation of it.
    char *root = g_dir_make_tmp("surface-layout-XXXXXX", NULL);
    char *store = g_build_filename(root, "document-data", NULL);
    char *folder = g_build_filename(root, "plugin", NULL);
    char *index = g_build_filename(folder, "index.html", NULL);
    GError *written = NULL;
    check(g_mkdir(folder, 0700) == 0 && g_file_set_contents(index, IDLE_PAGE, -1, &written), "the page of the document region is written");
    if (written) g_error_free(written);
    void *surface = main_sp_surface_create(window);
    main_webviewSetFrame(surface, 0, 0, 240, 160);
    main_webviewSetSurfaceHidden(surface, false);
    WebKitWebView *region = documentCreate(surface, store, folder, "demo", "label", NULL, false, 0);
    check(region != NULL && gtk_widget_get_parent(GTK_WIDGET(region)) == sp_surface_native_plane(surface),
          "the document region is a web view in the native plane of its surface");
    bool regionLoaded = false;
    g_signal_connect(region, "load-changed", G_CALLBACK(modalLoadChanged), &regionLoaded);
    main_sp_document_place(region, 0, 0, 200, 130, true);
    check(main_sp_document_load(region, "soksak://demo/index.html"), "the document region loads its page");
    eventWait("the load of the document region finishes", isTrue, &regionLoaded);
    check(gtk_widget_get_mapped(GTK_WIDGET(region)), "the document region is shown");
    gint64 number = (gint64)gdk_x11_window_get_xid(gtk_widget_get_window(GTK_WIDGET(main.window)));
    unsigned long long modals = sp_observe_count("surface_layout.settled_modal");
    unsigned long long reveals = sp_observe_count("surface_layout.settled_reveal");
    nativeWindowLayoutBegin(window, 46, 46);
    nativeWindowAfterSettled(window, nativeWindowMainPresentation(window), 47);
    JsonObject *state = settleState();
    JsonArray *layouts = json_object_get_array_member(state, "layouts"), *waits = json_object_get_array_member(state, "waits");
    JsonObject *layout = json_array_get_length(layouts) == 1 ? json_array_get_object_element(layouts, 0) : NULL;
    JsonObject *settling = json_array_get_length(waits) == 1 ? json_array_get_object_element(waits, 0) : NULL;
    check(!json_object_get_boolean_member(state, "holdOpen") && layout && json_object_get_int_member(layout, "window") == number &&
              json_object_get_int_member(layout, "ticket") == 46 && !json_object_get_boolean_member(layout, "committing") &&
              json_object_get_int_member(layout, "joins") == 0 && json_object_get_int_member(layout, "unresolved") == 0 &&
              json_object_get_int_member(layout, "waiting") == 0,
          "the settle state names the open transaction of the window by its X window number");
    check(settling && json_object_get_int_member(settling, "window") == number &&
              strcmp(json_object_get_string_member(settling, "stage"), "transaction") == 0 &&
              json_object_get_double_member(settling, "ms") >= 0,
          "the settle state names the settled wait at the stage transaction while the transaction of its window is open");
    json_object_unref(state);
    check(main_surfaceLayoutCommit(window, 46), "the transaction of the settled wait with a modal commits");
    waitAnswer(47, "the settled wait with a modal web view ends");
    check(answers[47].text == NULL && answers[47].modals == modals + 1,
          "the settled wait ends after the presentation of the shown modal web view of its window and of no document region");
    check(answers[47].reveals == reveals + 1, "the settled wait ends after the reveal of its window");
    state = settleState();
    check(json_array_get_length(json_object_get_array_member(state, "layouts")) == 0 &&
              json_array_get_length(json_object_get_array_member(state, "waits")) == 0,
          "the settle state holds no transaction and no wait after the settled wait ended");
    json_object_unref(state);
    gtk_widget_hide(modal);
    nativeWindowAfterSettled(window, nativeWindowMainPresentation(window), 48);
    waitAnswer(48, "the settled wait with a hidden modal web view ends");
    check(answers[48].text == NULL && answers[48].modals == modals + 1,
          "the settled wait waits for no modal web view that is hidden");
    gtk_widget_destroy(modal);
    main_sp_document_close(region);
    main_sp_surface_close(surface);
    sp_document_store_close(store, storeClosed, NULL);
    eventWait("the store of the document region ends", stored, storeEnd);
    check(strcmp(storeEnd, "closed") == 0, "the store of the document region ends");
    g_free(index);
    g_free(folder);
    g_free(store);

    // The layout trace records the stages of each transaction by its ticket: the begin, the presentation request and its
    // confirmation, the commit with its path, and the paint of the window after the commit as displayed and refreshed. A
    // transaction that a later preparation extended commits with it.
    main_surfaceLayoutTraceStart();
    double begun = nowMs();
    nativeWindowLayoutBegin(window, 60, 49);
    check(main_surfaceLayoutTraceRequested() == 60, "the presentation request of the trace names the preparation that started last");
    main_surfaceLayoutTracePresented(60);
    nativeWindowLayoutBegin(window, 61, 50);
    unsigned long long tracePaints = sp_observe_count("surface_layout.trace_paint");
    check(main_surfaceLayoutCommit(window, 61), "the traced transaction commits");
    countWait painted = {"surface_layout.trace_paint", tracePaints + 1};
    eventWait("the paint that shows the traced commit", counted, &painted);
    nativeWindowLayoutBegin(window, 62, 51);
    main_surfaceLayoutCancelTicket(window, 62);
    double records[SURFACE_LAYOUT_TRACE_STAGES * 2];
    size_t traced = main_surfaceLayoutTraceStop(records, 2);
    check(traced == 3, "the trace records each transaction of the window");
    const double *first = records, *second = records + SURFACE_LAYOUT_TRACE_STAGES;
    check(first[0] == 60 && first[1] >= begun && first[4] >= first[1] && first[2] >= first[4] && first[3] >= first[2],
          "the record of a transaction holds its begin, its presentation request, its confirmation and its commit in order");
    check(first[5] == SURFACE_LAYOUT_COMMIT_PRESENT && second[5] == SURFACE_LAYOUT_COMMIT_PRESENT && second[0] == 61 &&
              second[3] == first[3],
          "the preparation that a later one extended commits with it through the path of that commit");
    check(first[6] == 0 && isnan(first[7]), "Linux opens no pair at a commit and observes no flush");
    // The frame clock of GTK smooths the frame time onto the cadence of its earlier frames, so the frame time of a paint can lie after
    // the end of that paint, and refreshed has no order against displayed.
    check(first[8] >= first[3] && second[8] == first[8] && !isnan(first[9]),
          "the record holds the end of the paint after the commit and the frame time of that paint");
    check(main_surfaceLayoutTraceStop(records, 2) == 0, "a stopped trace records nothing");
    main_surfaceLayoutTraceStart();
    nativeWindowLayoutBegin(window, 63, 52);
    main_surfaceLayoutCancelTicket(window, 63);
    check(main_surfaceLayoutTraceStop(records, 2) == 1 && records[0] == 63 && records[5] == SURFACE_LAYOUT_COMMIT_CANCEL &&
              isnan(records[2]),
          "a cancelled transaction records the cancel path and no presentation");

    // The refresh wait answers at the next frame of the window with the frame time plus the period of the monitor that holds the
    // window, which it reads at that frame. Xvfb gives its own mode no dot clock, so the X server reports no rate of its monitor
    // and the wait fails with the name of the monitor. The check then gives the CRTC modes of 75 Hz and 120 Hz through RandR, and
    // restores the mode of Xvfb at the end. A window that is not mapped has no frame.
    refreshAnswer unknown = refreshOnce(main.window, "the refresh wait on a monitor without a rate");
    check(unknown.failure != NULL && strstr(unknown.failure, "no refresh rate of monitor 0") != NULL,
          "the refresh wait on a monitor whose rate the X server does not report fails with the name of the monitor");
    printf("refresh wait without a rate: %s\n", unknown.failure ? unknown.failure : "(no failure)");
    free(unknown.failure);
    Display *randr = XOpenDisplay(NULL);
    XRRScreenResources *resources = randr ? XRRGetScreenResources(randr, DefaultRootWindow(randr)) : NULL;
    if (resources == NULL || resources->ncrtc < 1 || resources->noutput < 1) {
        fprintf(stderr, "FAIL: the X server lists no CRTC and no output\n");
        return 1;
    }
    RRCrtc crtc = resources->crtcs[0];
    RROutput output = resources->outputs[0];
    XRRCrtcInfo *crtcInfo = XRRGetCrtcInfo(randr, resources, crtc);
    RRMode original = crtcInfo->mode;
    int screenWidth = (int)crtcInfo->width, screenHeight = (int)crtcInfo->height;
    XRRFreeCrtcInfo(crtcInfo);
    XRRFreeScreenResources(resources);
    RRMode fast = setRate(randr, output, crtc, screenWidth, screenHeight, "soksak-refresh-75hz", 75);
    monitorRateWait rate = {main.window, 75000};
    eventWait("GDK reads the mode of 75 Hz", monitorRateIs, &rate);
    refreshAnswer at75 = refreshOnce(main.window, "the refresh wait at 75 Hz");
    check(at75.failure == NULL && fabs(at75.time - at75.frameTime - 1000.0 / 75.0) < 0.002,
          "the refresh wait answers the frame time plus the period of the monitor of 75 Hz");
    RRMode faster = setRate(randr, output, crtc, screenWidth, screenHeight, "soksak-refresh-120hz", 120);
    rate.millihertz = 120000;
    eventWait("GDK reads the mode of 120 Hz", monitorRateIs, &rate);
    refreshAnswer at120 = refreshOnce(main.window, "the refresh wait at 120 Hz");
    check(at120.failure == NULL && fabs(at120.time - at120.frameTime - 1000.0 / 120.0) < 0.002,
          "the refresh wait follows a change of the rate of the monitor");
    double requested = nowMs();
    nativeWindowAfterRefresh(window, 39);
    waitAnswer(39, "the next frame of the window");
    check(answers[39].text == NULL && answers[39].time > requested - 1000 && answers[39].time < nowMs() + 1000,
          "the refresh wait of the host API answers on the monotonic clock at the next frame of the window");
    resources = XRRGetScreenResources(randr, DefaultRootWindow(randr));
    Status restored = XRRSetCrtcConfig(randr, resources, crtc, CurrentTime, 0, 0, original, RR_Rotate_0, &output, 1);
    XRRFreeScreenResources(resources);
    check(restored == RRSetConfigSuccess, "the check restores the mode of Xvfb");
    XRRDeleteOutputMode(randr, output, fast);
    XRRDestroyMode(randr, fast);
    XRRDeleteOutputMode(randr, output, faster);
    XRRDestroyMode(randr, faster);
    XCloseDisplay(randr);
    gtk_widget_hide(GTK_WIDGET(other.window));
    nativeWindowAfterRefresh(otherWindow, 40);
    check(answers[40].calls == 1 && answers[40].text && strstr(answers[40].text, "on no screen"),
          "the refresh wait of a window that is not mapped fails at once");

    // A traced commit of a window that is not mapped is shown by no paint: the trace states the commit, and the record keeps no
    // displayed and no refreshed time.
    main_surfaceLayoutTraceStart();
    nativeWindowLayoutBegin(otherWindow, 430, 54);
    unsigned long long unmapped = sp_observe_count("surface_layout.trace_unmapped");
    size_t paintsBefore = sp_surface_layout_trace_paints();
    check(answers[54].calls == 1 && answers[54].allowed && main_surfaceLayoutCommit(otherWindow, 430),
          "the traced transaction of a window that is not mapped commits");
    check(sp_surface_layout_trace_paints() == paintsBefore, "the traced commit of a window that is not mapped waits for no paint");
    check(sp_observe_count("surface_layout.trace_unmapped") == unmapped + 1,
          "the trace states the traced commit of a window that is not mapped");
    check(main_surfaceLayoutTraceStop(records, 2) == 1 && records[0] == 430 && records[5] == SURFACE_LAYOUT_COMMIT_PRESENT &&
              isnan(records[8]) && isnan(records[9]),
          "a traced commit of a window that is not mapped keeps no displayed and no refreshed time");

    // A traced commit waits for the paint that shows it, and the destroy of its window ends the frame clock first: the trace
    // releases what it held for that paint and states the end, and the record keeps no displayed and no refreshed time.
    main_surfaceLayoutTraceStart();
    nativeWindowLayoutBegin(window, 53, 45);
    check(answers[45].calls == 1 && answers[45].allowed && main_surfaceLayoutCommit(window, 53),
          "the traced transaction before the destroy commits");

    // The destroy of a window cancels its transaction and its waiting preparations and fails its drawing waits.
    nativeWindowLayoutBegin(window, 50, 41);
    check(nativeWindowAfterDrawn(window, 50, 42), "the destroy fixture waits for a drawing");
    check(nativeWindowJoinView(window, 50, view, 43) && main_surfaceLayoutCommit(window, 50),
          "the destroy fixture defers its commit");
    nativeWindowLayoutBegin(window, 51, 44);
    ended = endedCount;
    size_t waitingPaints = sp_surface_layout_trace_paints();
    unsigned long long clockEnds = sp_observe_count("surface_layout.trace_clock_end");
    check(waitingPaints == 1, "the traced commit waits for the paint of its window");
    gtk_widget_destroy(GTK_WIDGET(main.window));
    check(endedCount == ended + 1 && endedWindow == main.window, "the destroy of a window ends its transaction");
    check(answers[44].calls == 1 && !answers[44].allowed, "the destroy of a window refuses its waiting preparation");
    check(answers[42].calls == 1 && answers[42].text && strcmp(answers[42].text, "the window closed before the drawing presented") == 0,
          "the destroy of a window fails its drawing wait");
    check(answers[43].calls == 0, "the destroy of a window ends its joins without a call");
    check(sp_surface_layout_trace_paints() == 0, "the destroy of a window releases each trace paint that waited for its frame clock");
    check(sp_observe_count("surface_layout.trace_clock_end") >= clockEnds + waitingPaints,
          "the trace states each traced commit whose frame clock ended before its paint");
    traced = main_surfaceLayoutTraceStop(records, 2);
    check(traced >= 1 && records[0] == 53 && records[5] == SURFACE_LAYOUT_COMMIT_PRESENT && isnan(records[8]) && isnan(records[9]),
          "a traced commit whose frame clock ended before its paint keeps no displayed and no refreshed time");

    mainWindowEnd();
    // The folder of the document region is removed after the web and network processes of the check have exited, which write in
    // its store until they end.
    removeTree(root);
    g_free(root);
    for (int at = 0; at < ANSWERS; at++) free(answers[at].text);
    return failures ? 1 : 0;
}
