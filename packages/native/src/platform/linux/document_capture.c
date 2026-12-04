// The capture of a document region on Linux (docs/spec/native-surfaces.md#region-capture): PNG images of the web view of the region,
// taken with webkit_web_view_get_snapshot. A still takes the visible part of the web view. A scroll takes the viewport at each
// step of the document from its top to its bottom, stitches the steps into one image of the whole document with the width of the
// region and restores the scroll position. A sequence takes stills paced by the frame clock of the window. A region runs one
// capture at a time: a capture that starts while another one runs waits for it.
#include "document_region_linux.h"

#include <cairo.h>
#include <glib/gstdio.h>
#include <math.h>
#include <string.h>

// The fixed script of a scroll capture. It moves the document to targetY when targetY is not negative and returns the scroll position
// and the scroll height of the document. The script waits for no animation frame, and the snapshot that follows the script paints
// the viewport at the position that the script set.
static const char scrollScript[] =
    "if (targetY >= 0) { window.scrollTo(0, targetY); }"
    "return { x: window.scrollX, y: window.scrollY, height: document.documentElement.scrollHeight };";

typedef struct capture capture;

// What a step of a capture continues with: the image of a snapshot, or NULL with the error text.
typedef void (*snapshotTaken)(capture *run, cairo_surface_t *image, const char *error);
// What a step of a scroll continues with: the scroll position and the scroll height that the script reports, or the error text.
typedef void (*scrolled)(capture *run, double y, double height, const char *error);

// One capture of a region. It holds a reference of the web view, so the record of the region lives until the capture ends.
struct capture {
    sp_document_region *region;
    WebKitWebView *view;
    char *mode, *path;
    sp_document_capture_reply reply;
    void *context;
    // A scroll: the step offsets in CSS pixels, the image of each step and the offset that its scroll position reached, the scroll
    // position that the capture started from and the zoom of the page.
    GArray *offsets;
    GPtrArray *frames;
    GArray *frameOffsets;
    double originalY, zoom;
    guint step;
    // A sequence: the bounds (every and duration in milliseconds, count frames; a bound of zero is not set), the frame paths in
    // capture order, the tick callback of the frame clock, the frame time of the start in microseconds, and whether a still is in
    // flight.
    double every, duration;
    guint count;
    GPtrArray *framePaths;
    guint tick;
    gint64 start;
    bool taking;
    snapshotTaken taken;
    scrolled moved;
};

static void runCapture(capture *run);

static void captureFree(capture *run) {
    g_object_unref(run->view);
    g_free(run->mode);
    g_free(run->path);
    if (run->offsets) g_array_unref(run->offsets);
    if (run->frames) g_ptr_array_unref(run->frames);
    if (run->frameOffsets) g_array_unref(run->frameOffsets);
    if (run->framePaths) g_ptr_array_unref(run->framePaths);
    g_free(run);
}

// The JSON text of the reply {name: text}, which the caller releases with g_free.
static char *replyText(const char *name, const char *text) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, name);
    json_builder_add_string_value(builder, text);
    json_builder_end_object(builder);
    char *json = sp_document_json_text(builder);
    g_object_unref(builder);
    return json;
}

// Replies once with json, then starts the next capture of the region that waits for this one. The reply is the last use of run.
static void deliver(capture *run, const char *json) {
    sp_document_region *region = run->region;
    run->reply(run->context, json);
    g_queue_pop_head(region->captures);
    captureFree(run);
    capture *next = g_queue_peek_head(region->captures);
    if (next) runCapture(next);
}

// Replies with the error message, or with the closed region when the region closed meanwhile.
static void fail(capture *run, const char *message) {
    char *json = replyText("error", run->region->closed ? "the document region is closed" : message);
    deliver(run, json);
    g_free(json);
}

// Writes image as a PNG file at path, through a file beside it that replaces path when it is whole, and returns NULL or the error
// text of the write, which the caller releases with g_free.
static char *writePng(cairo_surface_t *image, const char *path) {
    char *partial = g_strconcat(path, ".partial", NULL);
    cairo_status_t status = cairo_surface_write_to_png(image, partial);
    char *error = NULL;
    if (status != CAIRO_STATUS_SUCCESS) {
        error = g_strdup_printf("the PNG of %s is not written: %s", path, cairo_status_to_string(status));
        g_remove(partial);
    } else if (g_rename(partial, path) != 0) {
        error = g_strdup_printf("the PNG of %s is not written: %s", path, g_strerror(errno));
        g_remove(partial);
    }
    g_free(partial);
    return error;
}

// Writes image at the path of the capture and replies with the path, or with the error of the write.
static void writeImage(capture *run, cairo_surface_t *image) {
    char *error = writePng(image, run->path);
    char *json = error ? replyText("error", error) : replyText("path", run->path);
    deliver(run, json);
    g_free(json);
    g_free(error);
}

static void snapshotFinished(GObject *source, GAsyncResult *result, gpointer data) {
    capture *run = data;
    GError *error = NULL;
    cairo_surface_t *image = webkit_web_view_get_snapshot_finish(WEBKIT_WEB_VIEW(source), result, &error);
    if (run->region->closed) {
        if (image) cairo_surface_destroy(image);
        g_clear_error(&error);
        run->taken(run, NULL, "the document region is closed");
        return;
    }
    if (!image) {
        run->taken(run, NULL, error ? error->message : "the web view yields no image");
        g_clear_error(&error);
        return;
    }
    if (cairo_surface_get_type(image) != CAIRO_SURFACE_TYPE_IMAGE || cairo_surface_status(image) != CAIRO_STATUS_SUCCESS) {
        cairo_surface_destroy(image);
        run->taken(run, NULL, "the snapshot of the web view is not an image");
        return;
    }
    run->taken(run, image, NULL);
    cairo_surface_destroy(image);
}

// Takes the image of the viewport of the region, with the region rectangle at device pixels, and continues with taken.
static void takeViewport(capture *run, snapshotTaken taken) {
    run->taken = taken;
    webkit_web_view_get_snapshot(run->view, WEBKIT_SNAPSHOT_REGION_VISIBLE, WEBKIT_SNAPSHOT_OPTIONS_NONE, NULL, snapshotFinished, run);
}

// The number member name of the object value, or NAN when it has none.
static double numberMember(JSCValue *value, const char *name) {
    if (!jsc_value_object_has_property(value, name)) return NAN;
    JSCValue *member = jsc_value_object_get_property(value, name);
    double number = jsc_value_is_number(member) ? jsc_value_to_double(member) : NAN;
    g_object_unref(member);
    return number;
}

static void scrollFinished(GObject *source, GAsyncResult *result, gpointer data) {
    capture *run = data;
    GError *error = NULL;
    JSCValue *value = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(source), result, &error);
    if (error) {
        run->moved(run, 0, 0, error->message);
        g_error_free(error);
        return;
    }
    double y = jsc_value_is_object(value) ? numberMember(value, "y") : NAN;
    double height = jsc_value_is_object(value) ? numberMember(value, "height") : NAN;
    g_object_unref(value);
    if (!isfinite(y) || !isfinite(height)) {
        run->moved(run, 0, 0, "the document does not report its scroll position");
        return;
    }
    run->moved(run, y, height, NULL);
}

// Runs the scroll script in the script world of the host with targetY and continues with moved.
static void scrollTo(capture *run, double targetY, scrolled moved) {
    run->moved = moved;
    GVariantDict arguments;
    g_variant_dict_init(&arguments, NULL);
    g_variant_dict_insert(&arguments, "targetY", "d", targetY);
    webkit_web_view_call_async_javascript_function(run->view, scrollScript, -1, g_variant_dict_end(&arguments), sp_document_world,
        NULL, NULL, scrollFinished, run);
}

// The still.

static void stillTaken(capture *run, cairo_surface_t *image, const char *error) {
    if (error) return fail(run, error);
    writeImage(run, image);
}

// The scroll.

static void scrollStep(capture *run);

static void restoredThenFail(capture *run, double y, double height, const char *error) {
    (void)y;
    (void)height;
    (void)error;
    // The failure of the step that restored the position is the failure that the capture replies.
    char *message = g_ptr_array_steal_index(run->framePaths, 0);
    fail(run, message);
    g_free(message);
}

// Restores the scroll position of the document, then replies with the error of a step.
static void restoreThenFail(capture *run, const char *message) {
    g_ptr_array_add(run->framePaths, g_strdup(message));
    scrollTo(run, run->originalY, restoredThenFail);
}

// Draws the image of each step into one image of the whole document, the image of each step at its scroll offset from the top, and
// writes it.
static void stitch(capture *run) {
    int scale = gtk_widget_get_scale_factor(GTK_WIDGET(run->view));
    int width = gtk_widget_get_allocated_width(GTK_WIDGET(run->view)) * scale;
    double bottom = 0;
    for (guint index = 0; index < run->frames->len; index++) {
        cairo_surface_t *frame = g_ptr_array_index(run->frames, index);
        double top = g_array_index(run->frameOffsets, double, index) * run->zoom * scale;
        bottom = MAX(bottom, top + cairo_image_surface_get_height(frame));
    }
    cairo_surface_t *whole = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, width, (int)lround(bottom));
    if (cairo_surface_status(whole) != CAIRO_STATUS_SUCCESS) {
        char *message = g_strdup_printf("the stitched image is not created: %s", cairo_status_to_string(cairo_surface_status(whole)));
        cairo_surface_destroy(whole);
        fail(run, message);
        g_free(message);
        return;
    }
    cairo_t *drawing = cairo_create(whole);
    cairo_set_operator(drawing, CAIRO_OPERATOR_SOURCE);
    for (guint index = 0; index < run->frames->len; index++) {
        cairo_surface_t *frame = g_ptr_array_index(run->frames, index);
        // The device scale of a snapshot maps its pixels to logical pixels, and the stitched image is drawn in device pixels.
        cairo_surface_set_device_scale(frame, 1, 1);
        double top = g_array_index(run->frameOffsets, double, index) * run->zoom * scale;
        // The operator source replaces the pixels of the steps before, so only the rectangle of the step is filled.
        cairo_set_source_surface(drawing, frame, 0, lround(top));
        cairo_rectangle(drawing, 0, lround(top), cairo_image_surface_get_width(frame), cairo_image_surface_get_height(frame));
        cairo_fill(drawing);
    }
    cairo_destroy(drawing);
    writeImage(run, whole);
    cairo_surface_destroy(whole);
}

static void restoredThenStitch(capture *run, double y, double height, const char *error) {
    (void)y;
    (void)height;
    if (error) return fail(run, error);
    stitch(run);
}

static void stepTaken(capture *run, cairo_surface_t *image, const char *error) {
    if (error) return restoreThenFail(run, error);
    g_ptr_array_add(run->frames, cairo_surface_reference(image));
    run->step++;
    scrollStep(run);
}

static void stepScrolled(capture *run, double y, double height, const char *error) {
    (void)height;
    if (error) return restoreThenFail(run, error);
    if (run->region->closed) return fail(run, "the document region is closed");
    // The image is placed at the position that the document reports, which is the requested offset unless the document clamps it.
    g_array_append_val(run->frameOffsets, y);
    takeViewport(run, stepTaken);
}

// Scrolls to the offset of the current step and takes its viewport; after the last step it restores the scroll position and
// stitches the images.
static void scrollStep(capture *run) {
    if (run->step == run->offsets->len) return scrollTo(run, run->originalY, restoredThenStitch);
    scrollTo(run, g_array_index(run->offsets, double, run->step), stepScrolled);
}

static void scrollMeasured(capture *run, double y, double height, const char *error) {
    if (error) return fail(run, error);
    run->originalY = y;
    double zoom = webkit_web_view_get_zoom_level(run->view);
    run->zoom = zoom > 0 ? zoom : 1;
    // The viewport of a step is the region height in CSS pixels, so consecutive viewports overlap or meet.
    double viewport = gtk_widget_get_allocated_height(GTK_WIDGET(run->view)) / run->zoom;
    if (height <= viewport) return takeViewport(run, stillTaken);
    run->offsets = g_array_new(FALSE, FALSE, sizeof(double));
    run->frames = g_ptr_array_new_with_free_func((GDestroyNotify)cairo_surface_destroy);
    run->frameOffsets = g_array_new(FALSE, FALSE, sizeof(double));
    run->framePaths = g_ptr_array_new_with_free_func(g_free);
    double last = height - viewport;
    for (double offset = 0; offset < last; offset += viewport) g_array_append_val(run->offsets, offset);
    g_array_append_val(run->offsets, last);
    scrollStep(run);
}

// The sequence.

// The minimum interval of a sequence in milliseconds for a display that refreshes refreshRate frames per second, or 0 when the
// display reports no positive finite refresh rate.
static double sequenceMinimum(double refreshRate) {
    if (!isfinite(refreshRate) || refreshRate <= 0.0) return 0.0;
    return 1000.0 / refreshRate;
}

// The refresh rate of the monitor of the window of view in frames per second, or 0 when GDK reports none, as for the screen of
// Xvfb.
static double refreshRate(WebKitWebView *view) {
    GdkWindow *window = gtk_widget_get_window(GTK_WIDGET(view));
    GdkMonitor *monitor = window ? gdk_display_get_monitor_at_window(gdk_window_get_display(window), window) : NULL;
    return monitor ? gdk_monitor_get_refresh_rate(monitor) / 1000.0 : 0.0;
}

// The path of frame index of a sequence: the requested path with -<index>.png in its folder, counted from 1 in capture order.
static char *sequenceFramePath(capture *run, guint index) {
    const char *dot = strrchr(run->path, '.');
    const char *slash = strrchr(run->path, '/');
    size_t stem = dot && (!slash || dot > slash) ? (size_t)(dot - run->path) : strlen(run->path);
    return g_strdup_printf("%.*s-%u.png", (int)stem, run->path, index);
}

// The error of a failed frame: its message and the frames that were written before it, so the caller knows what exists.
static char *sequenceFailure(capture *run, const char *message) {
    GString *written = g_string_new(NULL);
    for (guint index = 0; index < run->framePaths->len; index++) {
        if (index) g_string_append(written, ", ");
        g_string_append(written, g_ptr_array_index(run->framePaths, index));
    }
    char *text = g_strdup_printf("%s; frames written before it: %s", message, written->len ? written->str : "none");
    g_string_free(written, TRUE);
    return text;
}

static void stopSequence(capture *run) {
    if (run->tick) gtk_widget_remove_tick_callback(GTK_WIDGET(run->view), run->tick);
    run->tick = 0;
}

// Replies with the frames of the sequence, which the request bounds by its count or its duration alone.
static void finishSequence(capture *run) {
    stopSequence(run);
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "frames");
    json_builder_begin_array(builder);
    for (guint index = 0; index < run->framePaths->len; index++)
        json_builder_add_string_value(builder, g_ptr_array_index(run->framePaths, index));
    json_builder_end_array(builder);
    json_builder_set_member_name(builder, "count");
    json_builder_add_int_value(builder, run->framePaths->len);
    json_builder_end_object(builder);
    char *json = sp_document_json_text(builder);
    g_object_unref(builder);
    deliver(run, json);
    g_free(json);
}

static void sequenceFrameTaken(capture *run, cairo_surface_t *image, const char *error) {
    run->taking = false;
    if (error) {
        stopSequence(run);
        return fail(run, error);
    }
    char *path = sequenceFramePath(run, run->framePaths->len + 1);
    char *writeError = writePng(image, path);
    if (writeError) {
        stopSequence(run);
        char *message = sequenceFailure(run, writeError);
        fail(run, message);
        g_free(message);
        g_free(writeError);
        g_free(path);
        return;
    }
    g_ptr_array_add(run->framePaths, path);
}

// Takes the next frame at the first frame of the window whose frame time has reached its due time, the start plus the index times
// every. The sequence ends after count frames, or at the first due time that reaches the duration bound, and no frame is taken in
// flight.
static gboolean sequenceFrame(GtkWidget *widget, GdkFrameClock *clock, gpointer data) {
    (void)widget;
    capture *run = data;
    if (run->taking) return G_SOURCE_CONTINUE;
    gint64 now = gdk_frame_clock_get_frame_time(clock);
    if (!run->start) run->start = now;
    if (run->region->closed) {
        run->tick = 0;
        fail(run, "the document region is closed");
        return G_SOURCE_REMOVE;
    }
    guint taken = run->framePaths->len;
    double offset = taken * run->every;
    if ((run->count > 0 && taken >= run->count) || (run->duration > 0 && offset >= run->duration)) {
        run->tick = 0;
        finishSequence(run);
        return G_SOURCE_REMOVE;
    }
    if (now < run->start + (gint64)llround(offset * 1000.0)) return G_SOURCE_CONTINUE;
    run->taking = true;
    takeViewport(run, sequenceFrameTaken);
    return G_SOURCE_CONTINUE;
}

// Starts the frame loop of a sequence on the frame clock of the window, so every frame of the window is one opportunity.
static void runSequence(capture *run) {
    run->framePaths = g_ptr_array_new_with_free_func(g_free);
    run->tick = gtk_widget_add_tick_callback(GTK_WIDGET(run->view), sequenceFrame, run, NULL);
}

static void runCapture(capture *run) {
    if (run->region->closed) return fail(run, "the document region is closed");
    if (strcmp(run->mode, "sequence") == 0) return runSequence(run);
    if (strcmp(run->mode, "still") == 0) return takeViewport(run, stillTaken);
    scrollTo(run, -1, scrollMeasured);
}

// The reply of a refusal comes after the call returns, as the reply of a capture does.
typedef struct {
    sp_document_capture_reply reply;
    void *context;
    char *json;
} captureRefusal;

static gboolean refuseCapture(gpointer data) {
    captureRefusal *refusal = data;
    refusal->reply(refusal->context, refusal->json);
    g_free(refusal->json);
    g_free(refusal);
    return G_SOURCE_REMOVE;
}

static void refuseLater(sp_document_capture_reply reply, void *context, char *json) {
    captureRefusal *refusal = g_new(captureRefusal, 1);
    *refusal = (captureRefusal){reply, context, json};
    g_idle_add(refuseCapture, refusal);
}

// The number member name of the object, or 0 when it has none.
static double optionNumber(JsonObject *object, const char *name) {
    JsonNode *node = object && json_object_has_member(object, name) ? json_object_get_member(object, name) : NULL;
    return node && JSON_NODE_HOLDS_VALUE(node) ? json_node_get_double(node) : 0;
}

void sp_document_capture(void *document, const char *options, const char *path, sp_document_capture_reply reply, void *context) {
    sp_document_region *region = sp_document_region_of(document, "the capture");
    if (!region) return refuseLater(reply, context, replyText("error", "the document region is closed"));
    JsonParser *parser = json_parser_new();
    JsonObject *parsed = options && json_parser_load_from_data(parser, options, -1, NULL) && json_parser_get_root(parser) &&
                                 JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser))
                             ? json_node_get_object(json_parser_get_root(parser))
                             : NULL;
    JsonNode *modeNode = parsed && json_object_has_member(parsed, "mode") ? json_object_get_member(parsed, "mode") : NULL;
    const char *mode = modeNode && JSON_NODE_HOLDS_VALUE(modeNode) && json_node_get_value_type(modeNode) == G_TYPE_STRING
                           ? json_node_get_string(modeNode)
                           : NULL;
    double every = optionNumber(parsed, "every"), duration = optionNumber(parsed, "for"), count = optionNumber(parsed, "count");
    char *refusal = NULL;
    if (!mode || (strcmp(mode, "still") != 0 && strcmp(mode, "scroll") != 0 && strcmp(mode, "sequence") != 0)) {
        char *text = g_strdup_printf("document capture mode %s is not implemented by the linux host", mode ? mode : "(none)");
        refusal = replyText("error", text);
        g_free(text);
    } else if (!gtk_widget_get_visible(GTK_WIDGET(region->view))) {
        // A region that the page hides is hidden in its native plane, so it shows no image to capture.
        refusal = replyText("error", "document region is not shown");
    } else if (!webkit_web_view_get_uri(region->view) || !*webkit_web_view_get_uri(region->view)) {
        refusal = replyText("error", "document region has no document");
    } else if (strcmp(mode, "sequence") == 0) {
        // The minimum every is read from the monitor of the window at the request, so a refusal names the minimum of this request.
        double minimum = sequenceMinimum(refreshRate(region->view));
        if (minimum <= 0) {
            refusal = replyText("error", "the window's screen reports no refresh rate, so a sequence has no minimum interval");
        } else if (every < minimum) {
            char *text = g_strdup_printf("sequence every %g ms is below one display frame of %.3f ms", every, minimum);
            refusal = replyText("error", text);
            g_free(text);
        } else if (count < 1 && duration <= 0) {
            refusal = replyText("error", "document capture sequence needs count or for");
        }
    }
    if (refusal) {
        g_object_unref(parser);
        return refuseLater(reply, context, refusal);
    }
    capture *run = g_new0(capture, 1);
    run->region = region;
    run->view = g_object_ref(region->view);
    run->mode = g_strdup(mode);
    run->path = g_strdup(path);
    run->reply = reply;
    run->context = context;
    run->every = every;
    run->duration = duration;
    run->count = count >= 1 ? (guint)count : 0;
    g_object_unref(parser);
    if (!region->captures) region->captures = g_queue_new();
    g_queue_push_tail(region->captures, run);
    if (g_queue_get_length(region->captures) == 1) runCapture(run);
}
