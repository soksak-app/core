// A recording of a window on Linux writes a frame of each still that the plan requests, stills.jsonl and display-link.json in the
// format of the recording contract (docs/spec/diagnostics.md), and a frame holds the pixels of the window also while another window
// covers it (docs/spec/hosts.md#linux-state).
#define _GNU_SOURCE
#include "capture.h"
#include "event_ring.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <cairo.h>
#include <gdk/gdkx.h>
#include <glib/gstdio.h>
#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <lz4.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <zlib.h>

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "(no detail)");
    if (!passed) failures++;
}

// The drawing of the recorded window: green with a blue rectangle, in colours that cairo writes exactly.
static void drawPattern(cairo_t *cr) {
    cairo_set_source_rgb(cr, 0, 1, 0);
    cairo_paint(cr);
    cairo_set_source_rgb(cr, 0, 0, 1);
    cairo_rectangle(cr, 40, 30, 90, 60);
    cairo_fill(cr);
}
static gboolean drawPatternArea(GtkWidget *area, cairo_t *cr, gpointer unused) {
    (void)area, (void)unused;
    drawPattern(cr);
    return TRUE;
}
static gboolean drawCover(GtkWidget *area, cairo_t *cr, gpointer unused) {
    (void)area, (void)unused;
    cairo_set_source_rgb(cr, 1, 0, 0);
    cairo_paint(cr);
    return TRUE;
}

static GtkWindow *drawnWindow(int x, int y, int width, int height, GCallback draw) {
    GtkWindow *window = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_move(window, x, y);
    gtk_window_set_default_size(window, width, height);
    GtkWidget *area = gtk_drawing_area_new();
    g_signal_connect(area, "draw", draw, NULL);
    gtk_container_add(GTK_CONTAINER(window), area);
    gtk_widget_show_all(GTK_WIDGET(window));
    return window;
}

static long numberOf(GtkWindow *window) { return (long)GDK_WINDOW_XID(gtk_widget_get_window(GTK_WIDGET(window))); }

// The pixel of the X window of window at (x, y) as 0xRRGGBB, after the X server processed every drawing request of GDK.
static bool windowShowsPattern(void *context) {
    GtkWindow *window = context;
    gdk_display_sync(gdk_display_get_default());
    return mainWindowPixel(window, 45, 35) == 0x0000ff && mainWindowPixel(window, 5, 5) == 0x00ff00;
}

// The capture calls wait for steps on the main thread, so each runs on a thread of its own while the main thread runs the default
// main context.
typedef enum { CALL_OPEN, CALL_START, CALL_STOP, CALL_STILL } callKind;
typedef struct {
    callKind kind;
    long number;
    bool display;
    const char *directory;
    const char *path;
    double gap;
    double seconds;
    int frames;
    double after;
    uint64_t token;
    bool ok;
    int count;
    char *error;
    bool done;
} captureCall;
static gpointer runCall(gpointer data) {
    captureCall *call = data;
    if (call->kind == CALL_OPEN) call->ok = sp_capture_open(call->number, call->display, &call->error);
    if (call->kind == CALL_START)
        call->ok = sp_capture_start(call->directory, call->gap, call->seconds, call->frames, call->token, &call->error);
    if (call->kind == CALL_STILL) call->ok = sp_capture_still(call->number, call->path, call->token, &call->error);
    if (call->kind == CALL_STOP) {
        call->count = sp_capture_stop(call->after, call->token);
        call->error = strdup(sp_capture_error());
    }
    __atomic_store_n(&call->done, true, __ATOMIC_SEQ_CST);
    eventWake();
    return NULL;
}
static bool callDone(void *data) { return __atomic_load_n(&((captureCall *)data)->done, __ATOMIC_SEQ_CST); }
static void callAndWait(captureCall *call, const char *what) {
    GThread *thread = g_thread_new("capture call", runCall, call);
    eventWait(what, callDone, call);
    g_thread_join(thread);
}
static captureCall openWindow(long number, bool display) {
    captureCall call = { .kind = CALL_OPEN, .number = number, .display = display };
    callAndWait(&call, "the open of a recording");
    return call;
}
static captureCall startRecording(const char *directory, double gap, double seconds, int frames, uint64_t token) {
    captureCall call = { .kind = CALL_START, .directory = directory, .gap = gap, .seconds = seconds, .frames = frames,
        .token = token };
    callAndWait(&call, "the start of a recording");
    return call;
}
static captureCall stopRecording(double after, uint64_t token) {
    captureCall call = { .kind = CALL_STOP, .after = after, .token = token };
    callAndWait(&call, "the stop of a recording");
    return call;
}

static captureCall takeStill(long number, const char *path, uint64_t token) {
    captureCall call = { .kind = CALL_STILL, .number = number, .path = path, .token = token };
    callAndWait(&call, "a still");
    return call;
}

static void checkStartFails(const char *directory, double gap, double seconds, int frames, const char *expected, const char *name) {
    captureCall call = startRecording(directory, gap, seconds, frames, 1);
    check(!call.ok && call.error != NULL && strcmp(call.error, expected) == 0, name, call.error);
    free(call.error);
}

static JsonArray *readRows(const char *directory, char **failure) {
    char *path = g_build_filename(directory, "stills.jsonl", NULL);
    char *text = NULL;
    GError *error = NULL;
    JsonArray *rows = NULL;
    if (!g_file_get_contents(path, &text, NULL, &error)) {
        *failure = g_strdup(error->message);
        g_error_free(error);
    } else {
        rows = json_array_new();
        char **lines = g_strsplit(text, "\n", -1);
        for (char **line = lines; *line != NULL && rows != NULL; line++) {
            if ((*line)[0] == 0) continue;
            JsonNode *node = json_from_string(*line, &error);
            if (node == NULL) {
                *failure = g_strdup_printf("a row is not JSON: %s", error->message);
                g_error_free(error);
                json_array_unref(rows);
                rows = NULL;
            } else {
                json_array_add_element(rows, node);
            }
        }
        g_strfreev(lines);
    }
    g_free(text);
    g_free(path);
    return rows;
}

static uint64_t decimal(JsonObject *row, const char *name) {
    const char *text = json_object_get_null_member(row, name) ? NULL : json_object_get_string_member(row, name);
    return text != NULL ? g_ascii_strtoull(text, NULL, 10) : 0;
}

// Checks the frame file of still index of directory: its header, the marker, the count and the checksum, and pixels that equal
// the drawing of the pattern at width x height.
static void checkFrame(const char *directory, int index, int width, int height, double requested, double completed) {
    char *name = g_strdup_printf("frame-%04d.bgra", index);
    char *path = g_build_filename(directory, name, NULL);
    char *bytes = NULL;
    gsize length = 0;
    GError *error = NULL;
    char *detail = NULL;
    bool passed = false;
    if (!g_file_get_contents(path, &bytes, &length, &error)) {
        detail = g_strdup(error->message);
        g_error_free(error);
    } else if (length < 88) {
        detail = g_strdup_printf("the frame has %zu bytes", (size_t)length);
    } else {
        uint32_t head[3], count = 0, checksum = 0;
        double info[8];
        memcpy(head, bytes, sizeof head);
        memcpy(info, bytes + 12, sizeof info);
        memcpy(&count, bytes + 80, 4);
        memcpy(&checksum, bytes + 84, 4);
        size_t pixels = (size_t)head[2] * head[1];
        uint8_t *restored = malloc(pixels);
        int read = restored != NULL && length == 88 + count ? LZ4_decompress_safe(bytes + 88, (char *)restored, (int)count, (int)pixels) : -1;
        cairo_surface_t *expected = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, width, height);
        cairo_t *cr = cairo_create(expected);
        drawPattern(cr);
        cairo_destroy(cr);
        cairo_surface_flush(expected);
        long differ = 0;
        for (int y = 0; read == (int)pixels && y < height; y++) {
            const uint8_t *row = cairo_image_surface_get_data(expected) + y * cairo_image_surface_get_stride(expected);
            differ += memcmp(restored + (size_t)y * head[2], row, (size_t)width * 4) != 0;
        }
        bool header = head[0] == (uint32_t)width && head[1] == (uint32_t)height && head[2] == (uint32_t)width * 4 && info[0] == 0
            && info[1] == 0 && info[2] == width && info[3] == height && info[4] == 1 && info[5] == 1;
        bool times = info[6] == requested && info[7] == completed;
        passed = memcmp(bytes + 76, "LZ4S", 4) == 0 && header && times && read == (int)pixels
            && (uint32_t)crc32(0, restored, (uInt)pixels) == checksum && differ == 0;
        detail = g_strdup_printf("size %ux%u stride %u content %g,%g %gx%g scales %g %g times %f %f (rows %f %f) restored %d of %zu "
            "bytes, %ld rows differ", head[0], head[1], head[2], info[0], info[1], info[2], info[3], info[4], info[5], info[6],
            info[7], requested, completed, read, pixels, differ);
        cairo_surface_destroy(expected);
        free(restored);
    }
    char *what = g_strdup_printf("frame %d holds the header and the pixels of the covered window", index);
    check(passed, what, detail);
    g_free(what);
    g_free(detail);
    g_free(bytes);
    g_free(path);
    g_free(name);
}

static void removeFolder(const char *folder) {
    GDir *dir = g_dir_open(folder, 0, NULL);
    if (dir == NULL) return;
    for (const char *name = g_dir_read_name(dir); name != NULL; name = g_dir_read_name(dir)) {
        char *path = g_build_filename(folder, name, NULL);
        g_unlink(path);
        g_free(path);
    }
    g_dir_close(dir);
    g_rmdir(folder);
}

static char *newFolder(const char *root, const char *name) {
    char *folder = g_build_filename(root, name, NULL);
    g_mkdir(folder, 0700);
    return folder;
}

typedef struct {
    uint64_t token;
    double at;
} endAt;
static gpointer endLater(gpointer data) {
    endAt *end = data;
    // The stop waits for a still at a time that the plan reaches only seconds later, so the end comes while it waits.
    while (sp_capture_clock() < end->at) g_usleep(1000);
    sp_capture_end_wait(end->token, "the test ended it");
    return NULL;
}

// The times (CLOCK_MONOTONIC ns) of the after-paint emissions of a frame clock, read before the handler of the recording runs.
static void notePaint(GdkFrameClock *clock, gpointer data) {
    (void)clock;
    struct timespec at;
    clock_gettime(CLOCK_MONOTONIC, &at);
    uint64_t time = (uint64_t)at.tv_sec * 1000000000u + (uint64_t)at.tv_nsec;
    g_array_append_val((GArray *)data, time);
}

// An after-paint handler that stops the emission, so a handler connected later, such as the one of a still, never sees the frame.
static void hidePaint(GdkFrameClock *clock, gpointer unused) {
    (void)unused;
    g_signal_stop_emission_by_name(clock, "after-paint");
}

static bool hasPrefix(const char *text, const char *prefix) { return text != NULL && strncmp(text, prefix, strlen(prefix)) == 0; }

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    double before = now.tv_sec * 1e3 + now.tv_nsec / 1e6;
    double clock = sp_capture_clock();
    clock_gettime(CLOCK_MONOTONIC, &now);
    double after = now.tv_sec * 1e3 + now.tv_nsec / 1e6;
    check(clock >= before && clock <= after, "the clock of the recording is CLOCK_MONOTONIC in ms", NULL);

    char *root = g_dir_make_tmp("capture-recording-test-XXXXXX", NULL);
    if (root == NULL) {
        fprintf(stderr, "FAIL: no temporary folder for the recordings\n");
        return 1;
    }
    char *folder = newFolder(root, "first");

    checkStartFails(folder, 10, 0, 5, "capture has no prepared window", "a start without an open fails");
    checkStartFails(folder, -1, 0, 5, "gap must be a number of milliseconds from 1 to 1000", "a gap below 1 is refused");
    checkStartFails(folder, 0, 1, 0, "a recording without a gap takes frames, not seconds",
        "a recording without a gap refuses seconds");
    checkStartFails(folder, 10, 1, 5, "give seconds or frames, not both", "seconds and frames are refused together");
    checkStartFails(folder, 10, 0, 0, "a recording needs seconds or frames", "a start without a length is refused");
    checkStartFails(folder, 10, 601, 0, "seconds must be above 0 and at most 600", "more than 600 seconds are refused");
    checkStartFails(folder, 10, 0, 4097, "frames must be an integer from 1 to 4096", "more than 4096 frames are refused");
    checkStartFails(folder, 1, 600, 0, "the recording plans 600000 stills, more than 4096", "a plan of more than 4096 stills is refused");
    captureCall opened = openWindow(1, false);
    check(!opened.ok && opened.error != NULL && strcmp(opened.error, "window 1 is not on screen") == 0,
        "the open of a number that names no window of the application fails", opened.error);
    free(opened.error);

    // The recorded window, which a window of its own covers on the screen.
    GtkWindow *drawn = drawnWindow(400, 0, 200, 150, G_CALLBACK(drawPatternArea));
    eventWait("the window shows its drawing", windowShowsPattern, drawn);
    drawnWindow(380, 0, 260, 200, G_CALLBACK(drawCover));
    long number = numberOf(drawn);

    opened = openWindow(number, false);
    check(opened.ok && opened.error == NULL, "the open of a shown window succeeds", opened.error);
    captureCall started = startRecording(folder, 20, 0, 40, 2);
    check(started.ok && started.error == NULL, "a start writes still 0 and returns", started.error);
    char *first = g_build_filename(folder, "frame-0000.bgra", NULL);
    check(g_file_test(first, G_FILE_TEST_EXISTS), "the start returns once frame 0 is written", first);
    g_free(first);
    captureCall again = startRecording(folder, 20, 0, 4, 3);
    check(!again.ok && again.error != NULL && strcmp(again.error, "capture is already running") == 0,
        "a start during a recording fails", again.error);
    free(again.error);
    captureCall reopened = openWindow(number, false);
    check(!reopened.ok && reopened.error != NULL && strcmp(reopened.error, "capture is already running") == 0,
        "an open during a recording fails", reopened.error);
    free(reopened.error);
    double asked = sp_capture_clock() + 200;
    captureCall stopped = stopRecording(asked, 4);
    check(stopped.count >= 2 && stopped.error != NULL && stopped.error[0] == 0, "a stop after a time returns the written frames",
        stopped.error);
    free(stopped.error);

    char *failure = NULL;
    JsonArray *rows = readRows(folder, &failure);
    check(rows != NULL && json_array_get_length(rows) == 40, "stills.jsonl has one row per planned still", failure);
    int written = 0, late = 0, notRequested = 0;
    bool ordered = true, reached = false;
    double longest = 0;
    uint64_t previous = 0, start = 0;
    for (guint index = 0; rows != NULL && index < json_array_get_length(rows); index++) {
        JsonObject *row = json_array_get_object_element(rows, index);
        const char *outcome = json_object_get_string_member(row, "outcome");
        uint64_t planned = decimal(row, "planned"), requested = decimal(row, "requested");
        if (index == 0) start = planned;
        ordered = ordered && json_object_get_int_member(row, "index") == index && json_object_get_int_member(row, "machTimebaseNumerator") == 1
            && json_object_get_int_member(row, "machTimebaseDenominator") == 1 && json_object_get_double_member(row, "requestedGap") == 20
            && planned == start + (uint64_t)index * 20000000u;
        if (strcmp(outcome, "not-requested") == 0) {
            notRequested++;
            ordered = ordered && json_object_get_null_member(row, "requested") && json_object_get_null_member(row, "windows");
            continue;
        }
        ordered = ordered && requested >= planned;
        if (requested - planned > 20000000u) late++;
        if (strcmp(outcome, "written") != 0) {
            fprintf(stderr, "still %u %s: %s\n", index, outcome, json_object_get_string_member(row, "error"));
            ordered = false;
            continue;
        }
        JsonArray *windows = json_object_get_array_member(row, "windows");
        ordered = ordered && json_array_get_length(windows) == 1 && json_array_get_int_element(windows, 0) == number
            && json_object_get_null_member(row, "colorSpace") && !json_object_get_null_member(row, "colorProfile");
        for (const char *const *stage = (const char *const[]){ "writeStartTime", "writeCompleteTime", "writerEnqueuedTime",
                 "writerStartTime", "writerCompleteTime", NULL }; *stage != NULL; stage++)
            ordered = ordered && !json_object_get_null_member(row, *stage);
        if ((double)requested / 1e6 >= asked && !json_object_get_null_member(row, "completed")) reached = true;
        if (written > 0) longest = MAX(longest, (double)(requested - previous) / 1e6);
        previous = requested;
        written++;
        if (index == 0) {
            checkFrame(folder, 0, 200, 150, (double)requested / 1e6, (double)decimal(row, "completed") / 1e6);
            char *profile = g_build_filename(folder, json_object_get_string_member(row, "colorProfile"), NULL);
            check(g_file_test(profile, G_FILE_TEST_EXISTS), "the colour profile of a written still is in the folder", profile);
            g_free(profile);
        }
    }
    check(ordered, "each requested still is written, and each row has its index, plan, request, windows, colour and stage times", NULL);
    check(reached, "the stop returned after a still requested at or after its time completed", NULL);
    check(notRequested > 0, "the stills planned after the stop are not requested", NULL);
    char *counts = g_strdup_printf("written %d/%d, missed %d/%d, late %d/%d, longest gap %f/%f", written, stopped.count,
        sp_capture_missed(), 40 - written, late, sp_capture_late(), longest, sp_capture_longest_gap());
    check(written == stopped.count && sp_capture_missed() == 40 - written && sp_capture_late() == late
        && sp_capture_longest_gap() == longest, "the counts of the stop follow the rows", counts);
    g_free(counts);
    if (rows != NULL) json_array_unref(rows);
    g_free(failure);

    char *linkPath = g_build_filename(folder, "display-link.json", NULL);
    JsonParser *parser = json_parser_new();
    bool parsed = json_parser_load_from_file(parser, linkPath, NULL);
    JsonObject *link = parsed ? json_node_get_object(json_parser_get_root(parser)) : NULL;
    check(link != NULL && strcmp(json_object_get_string_member(link, "state"), "unavailable") == 0
        && strlen(json_object_get_string_member(link, "reason")) > 0
        && json_array_get_length(json_object_get_array_member(link, "observations")) == 0
        && json_object_get_int_member(link, "omittedObservations") == 0,
        "display-link.json states that the X server reports no refresh of the display", linkPath);
    g_object_unref(parser);
    g_free(linkPath);

    // A recording without a gap takes one still at each frame of the window: still 0 at the start, and each later still at an
    // after-paint of the frame clock that paints the window, which plans it, with no two stills at the same after-paint. The
    // handler of the check runs before the handler of the recording, which connects later.
    char *pacedFolder = newFolder(root, "paced");
    GdkFrameClock *drawnClock = gdk_window_get_frame_clock(gtk_widget_get_window(GTK_WIDGET(drawn)));
    GArray *paints = g_array_new(FALSE, FALSE, sizeof(uint64_t));
    gulong paintHandler = g_signal_connect(drawnClock, "after-paint", G_CALLBACK(notePaint), paints);
    opened = openWindow(number, false);
    started = startRecording(pacedFolder, 0, 0, 40, 15);
    check(opened.ok && started.ok, "a recording without a gap starts", started.error);
    free(started.error);
    stopped = stopRecording(sp_capture_clock() + 200, 16);
    g_signal_handler_disconnect(drawnClock, paintHandler);
    check(stopped.count >= 3 && stopped.error != NULL && stopped.error[0] == 0, "a recording without a gap writes the stills of its frames",
        stopped.error);
    free(stopped.error);
    rows = readRows(pacedFolder, &failure);
    bool framed = rows != NULL && json_array_get_length(rows) == 40, unplanned = true;
    int pacedWritten = 0;
    guint taken = 0;
    for (guint index = 0; framed && index < json_array_get_length(rows); index++) {
        JsonObject *row = json_array_get_object_element(rows, index);
        const char *outcome = json_object_get_string_member(row, "outcome");
        framed = framed && json_object_get_null_member(row, "requestedGap");
        if (strcmp(outcome, "not-requested") == 0) {
            unplanned = unplanned && json_object_get_null_member(row, "planned");
            continue;
        }
        uint64_t planned = decimal(row, "planned"), requested = decimal(row, "requested");
        framed = framed && strcmp(outcome, "written") == 0 && planned != 0 && requested >= planned;
        if (strcmp(outcome, "written") == 0) pacedWritten++;
        // The after-paints at or before the plan of the still: a still after still 0 follows an after-paint that no still before
        // it followed.
        guint before = 0;
        while (before < paints->len && g_array_index(paints, uint64_t, before) <= planned) before++;
        if (index > 0) framed = framed && before > taken;
        taken = before;
    }
    char *pacedCounts = g_strdup_printf("%u after-paints, written %d of %d, late %d", paints->len, pacedWritten, stopped.count,
        sp_capture_late());
    check(framed && pacedWritten == stopped.count && sp_capture_late() == 0,
        "each still of a recording without a gap is planned at its own after-paint of the window and none is late", pacedCounts);
    check(unplanned, "a still of a recording without a gap that was not requested has no planned time", NULL);
    g_free(pacedCounts);
    g_array_unref(paints);
    if (rows != NULL) json_array_unref(rows);

    // A transient window that GTK shows during a recording is in the stills after it was shown, in front of the window.
    char *joinedFolder = newFolder(root, "joined");
    opened = openWindow(number, false);
    started = startRecording(joinedFolder, 20, 10, 0, 13);
    check(opened.ok && started.ok, "a recording of the window before its transient window starts", started.error);
    GtkWindow *transient = drawnWindow(420, 20, 60, 40, G_CALLBACK(drawPatternArea));
    gtk_window_set_transient_for(transient, drawn);
    eventWait("the transient window shows its drawing", windowShowsPattern, transient);
    stopped = stopRecording(sp_capture_clock() + 100, 14);
    free(stopped.error);
    rows = readRows(joinedFolder, &failure);
    long transientNumber = numberOf(transient);
    bool alone = false, joined = false;
    for (guint index = 0; rows != NULL && index < json_array_get_length(rows); index++) {
        JsonObject *row = json_array_get_object_element(rows, index);
        if (strcmp(json_object_get_string_member(row, "outcome"), "written") != 0) continue;
        JsonArray *windows = json_object_get_array_member(row, "windows");
        if (index == 0) alone = json_array_get_length(windows) == 1 && json_array_get_int_element(windows, 0) == number;
        joined = json_array_get_length(windows) == 2 && json_array_get_int_element(windows, 0) == transientNumber
            && json_array_get_int_element(windows, 1) == number;
    }
    check(alone && joined, "the stills after the show of a transient window take it in front of the window", failure);
    if (rows != NULL) json_array_unref(rows);
    gtk_widget_destroy(GTK_WIDGET(transient));

    // A stop that waits for a time after the plan ends with the end of the plan as its error.
    char *shortFolder = newFolder(root, "short");
    opened = openWindow(number, false);
    started = startRecording(shortFolder, 10, 0, 3, 5);
    check(opened.ok && started.ok, "a second recording of the window starts", started.error);
    stopped = stopRecording(sp_capture_clock() + 60000, 6);
    check(hasPrefix(stopped.error, "the recording ended at ") && strstr(stopped.error, " ms, before the requested time ") != NULL,
        "a stop after the end of the plan fails with the end of the plan", stopped.error);
    free(stopped.error);

    // The end of the wait of a stop ends it with its reason.
    char *endedFolder = newFolder(root, "ended");
    opened = openWindow(number, false);
    started = startRecording(endedFolder, 50, 10, 0, 7);
    check(opened.ok && started.ok, "a third recording of the window starts", started.error);
    endAt end = { 8, sp_capture_clock() + 300 };
    GThread *ender = g_thread_new("capture end", endLater, &end);
    stopped = stopRecording(sp_capture_clock() + 8000, 8);
    g_thread_join(ender);
    check(stopped.error != NULL && strstr(stopped.error, "no still was requested at the requested time before the test ended it") != NULL,
        "the end of the wait of a stop fails the stop with its reason", stopped.error);
    free(stopped.error);

    // The end of the token of the start ends its wait for the frame that draws a window that it redirects for the first time, also
    // an end that came after the wait of the token began and before the start waited: the start fails with that end and leaves no
    // recording.
    GtkWindow *unpainted = drawnWindow(0, 300, 120, 90, G_CALLBACK(drawPatternArea));
    eventWait("the unpainted window shows its drawing", windowShowsPattern, unpainted);
    GdkFrameClock *unpaintedClock = gdk_window_get_frame_clock(gtk_widget_get_window(GTK_WIDGET(unpainted)));
    gulong hidden = g_signal_connect(unpaintedClock, "after-paint", G_CALLBACK(hidePaint), NULL);
    char *unpaintedFolder = newFolder(root, "unpainted");
    opened = openWindow(numberOf(unpainted), false);
    sp_capture_begin_wait(17);
    sp_capture_end_wait(17, "the end of the check");
    started = startRecording(unpaintedFolder, 20, 0, 3, 17);
    check(opened.ok && !started.ok && started.error != NULL
            && strcmp(started.error, "the first still was not written before the end of the check") == 0,
        "the end of its token ends the wait of a start for the frame of a window that it redirected", started.error);
    free(started.error);
    g_signal_handler_disconnect(unpaintedClock, hidden);
    captureCall afterEnded = openWindow(number, false);
    check(afterEnded.ok, "an open after the ended start succeeds", afterEnded.error);
    free(afterEnded.error);
    gtk_widget_destroy(GTK_WIDGET(unpainted));

    // The end of the token of a start that came after its wait began and before the start waited stays until the start reads it: a
    // still of a larger token that returns in between keeps it, and the start fails with that end.
    GtkWindow *later = drawnWindow(0, 300, 120, 90, G_CALLBACK(drawPatternArea));
    eventWait("the window of the later still shows its drawing", windowShowsPattern, later);
    GdkFrameClock *laterClock = gdk_window_get_frame_clock(gtk_widget_get_window(GTK_WIDGET(later)));
    hidden = g_signal_connect(laterClock, "after-paint", G_CALLBACK(hidePaint), NULL);
    char *laterFolder = newFolder(root, "later");
    char *laterStill = g_build_filename(root, "later.png", NULL);
    opened = openWindow(numberOf(later), false);
    sp_capture_begin_wait(18);
    sp_capture_end_wait(18, "the end of the check");
    captureCall stillOfLater = takeStill(1, laterStill, 19);
    check(!stillOfLater.ok && stillOfLater.error != NULL && strcmp(stillOfLater.error, "window 1 is not on screen") == 0,
        "a still of a larger token returns before the start", stillOfLater.error);
    free(stillOfLater.error);
    started = startRecording(laterFolder, 20, 0, 3, 18);
    check(opened.ok && !started.ok && started.error != NULL
            && strcmp(started.error, "the first still was not written before the end of the check") == 0,
        "the end of the token of a start outlasts a still of a larger token that returned before the start", started.error);
    free(started.error);
    g_signal_handler_disconnect(laterClock, hidden);
    gtk_widget_destroy(GTK_WIDGET(later));

    // The close of the recorded window ends the recording.
    char *closedFolder = newFolder(root, "closed");
    opened = openWindow(number, false);
    started = startRecording(closedFolder, 20, 10, 0, 9);
    check(opened.ok && started.ok, "a fourth recording of the window starts", started.error);
    gtk_widget_destroy(GTK_WIDGET(drawn));
    char *closed = g_strdup_printf("the recorded window %ld closed", number);
    stopped = stopRecording(0, 10);
    check(stopped.error != NULL && strstr(stopped.error, closed) != NULL, "the close of the recorded window ends the recording",
        stopped.error);
    rows = readRows(closedFolder, &failure);
    JsonObject *lastRow = rows != NULL ? json_array_get_object_element(rows, json_array_get_length(rows) - 1) : NULL;
    check(lastRow != NULL && strcmp(json_object_get_string_member(lastRow, "outcome"), "failed") == 0
        && strcmp(json_object_get_string_member(lastRow, "error"), closed) == 0,
        "the stills after the close fail with the close", failure);
    if (rows != NULL) json_array_unref(rows);
    free(stopped.error);
    g_free(closed);

    // A recording of the display takes the windows of the application on the monitor that holds the window, at the size of the
    // monitor.
    GtkWindow *shown = drawnWindow(0, 0, 200, 150, G_CALLBACK(drawPatternArea));
    eventWait("the second window shows its drawing", windowShowsPattern, shown);
    char *displayFolder = newFolder(root, "display");
    opened = openWindow(numberOf(shown), true);
    started = startRecording(displayFolder, 20, 0, 2, 11);
    stopped = stopRecording(0, 12);
    check(opened.ok && started.ok && stopped.count >= 1, "a recording of the display writes its first frame", started.error);
    char *framePath = g_build_filename(displayFolder, "frame-0000.bgra", NULL);
    char *frame = NULL;
    gsize frameLength = 0;
    uint32_t size[2] = { 0, 0 };
    if (g_file_get_contents(framePath, &frame, &frameLength, NULL) && frameLength >= 8) memcpy(size, frame, sizeof size);
    GdkRectangle monitor;
    gdk_monitor_get_geometry(gdk_display_get_monitor_at_window(gdk_display_get_default(), gtk_widget_get_window(GTK_WIDGET(shown))),
        &monitor);
    char *sizes = g_strdup_printf("frame %ux%u, monitor %dx%d", size[0], size[1], monitor.width, monitor.height);
    check(size[0] == (uint32_t)monitor.width && size[1] == (uint32_t)monitor.height, "a frame of the display has the size of the monitor",
        sizes);
    free(stopped.error);
    g_free(sizes);
    g_free(frame);
    g_free(framePath);

    // An end that comes after its still or its stop returned finds no live token and is dropped, so the library keeps no token of a
    // call that returned however many such ends come.
    for (uint64_t token = 100; token < 140; token += 2) {
        captureCall lateStill = takeStill(1, laterStill, token);
        check(!lateStill.ok, "a still of a window that is not on screen returns", lateStill.error);
        free(lateStill.error);
        sp_capture_end_wait(token, "the end of the check");
        captureCall lateStop = stopRecording(0, token + 1);
        free(lateStop.error);
        sp_capture_end_wait(token + 1, "the end of the check");
    }
    char *liveTokens = g_strdup_printf("%zu live tokens", sp_capture_test_live_tokens());
    check(sp_capture_test_live_tokens() == 0, "the library keeps no token of a returned call after its late end", liveTokens);
    g_free(liveTokens);
    g_free(laterStill);

    removeFolder(folder);
    removeFolder(pacedFolder);
    removeFolder(joinedFolder);
    removeFolder(shortFolder);
    removeFolder(endedFolder);
    removeFolder(unpaintedFolder);
    removeFolder(laterFolder);
    removeFolder(closedFolder);
    removeFolder(displayFolder);
    g_rmdir(root);
    g_free(folder);
    g_free(pacedFolder);
    g_free(joinedFolder);
    g_free(shortFolder);
    g_free(endedFolder);
    g_free(unpaintedFolder);
    g_free(laterFolder);
    g_free(closedFolder);
    g_free(displayFolder);
    g_free(root);
    g_free(failure);
    mainWindowEnd();
    return failures ? 1 : 0;
}
