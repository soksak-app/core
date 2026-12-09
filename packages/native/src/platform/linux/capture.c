// Stills of a window on Linux (capture.h): the image of a window and its transient windows that the X server holds in their
// Composite pixmaps, so a still of a window that other windows cover holds its own pixels (docs/spec/hosts.md#linux-state).
//
// A window that other windows cover keeps no pixels of the covered part on an X server without Composite redirection: the server
// draws each window into the screen and a covered part has no storage. A still therefore redirects each window that it takes into
// an offscreen pixmap with CompositeRedirectAutomatic, which keeps the window on the screen as before and gives every later drawing
// of the window its own storage, and the redirection stays for the life of the connection of the library (sp_window_server). A
// window that a still redirects for the first time held no pixels of its covered part, so the still makes GTK draw the whole window
// once more and waits for the end of that frame before it reads the pixmap. The top layer of a window (sp_foreign_top_set_layer) is
// a window of another client, such as GPUI, that no frame clock of GTK paints: the still sends it an Expose and waits for the
// first damage of its pixmap that the DAMAGE extension reports, the frame that the layer drew after the redirect. The end of the token of a still or of the start of a
// recording (sp_capture_end_wait) ends that wait, and the wait of the start for the map of a held window, because a window may draw
// no frame and the X server may report no map.
//
// A recording is a series of such stills, each one requested at its planned time (the second part of this file), and the recording
// of a new window starts on a window that the hold of its show kept off the screen.
#define _GNU_SOURCE
#include "capture.h"
#include "application_log.h"
#include "event_ring.h"
#include "foreign_top.h"
#include "observe_glib.h"
#include "stall_watch.h"
#include "ui_queue.h"
#include "window_facts_linux.h"
#include "window_order.h"
#include "window_reveal.h"

#include <cairo.h>
#include <errno.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <lcms2.h>
#include <lz4.h>
#include <math.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <X11/extensions/Xdamage.h>
#include <xcb/composite.h>
#include <zlib.h>

static bool captureFailure(char **error, const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    char *text = NULL;
    if (vasprintf(&text, format, arguments) < 0) {
        fprintf(stderr, "error: still capture: no memory for an error text\n");
        abort();
    }
    va_end(arguments);
    if (*error == NULL) *error = text;
    else free(text);
    return false;
}

static bool xFailure(char **error, const char *request, long windowNumber, xcb_generic_error_t *failure) {
    if (failure == NULL) return captureFailure(error, "the connection to the X server ended during the still of window %ld", windowNumber);
    uint8_t code = failure->error_code;
    free(failure);
    return captureFailure(error, "the X server answered %s of window %ld with error %u", request, windowNumber, code);
}

// One still request: the windows that GTK shows of the requested window, read on the main thread, and the wait for the frame that
// draws them again after their first redirection. Every field is guarded by lock.
typedef struct {
    GMutex lock;
    GCond changed;
    long windowNumber;
    // A still of the display (a recording with display): every window of the application on the monitor that holds the window,
    // in the rectangle of that monitor in root coordinates. scale is the scale factor of GDK of the window.
    bool display;
    GdkRectangle area;
    int scale;
    bool stepDone;
    char *failure;
    // The window and its transient windows that GTK shows, with their X windows, in the order of the walk.
    GPtrArray *windows;
    GArray *numbers;
    // The frame clocks that the still waits for and the handlers it connected, which the cleanup step disconnects.
    GPtrArray *clocks;
    GArray *clockHandlers;
    GArray *unmapHandlers;
    // The top layers that the still waits for, as windows that no GTK window is, with the damage object of each, 0 once its first
    // damage came; and whether the filter of their damage events is installed.
    GArray *layers;
    GArray *damages;
    bool filtering;
    int pendingPaints;
    // The held window that the start put on screen and the handlers of its map-event and destroy, until the map, the destroy or the
    // cleanup step.
    GtkWidget *shown;
    gulong mapHandler;
    gulong destroyHandler;
    // A request of a still (sp_capture_still) or of the start of a recording: the token whose end (sp_capture_end_wait) ends the
    // wait for the frame of a window that it redirected and for the map of the held window, the text of an ended wait, the reason
    // of that end and the error of the ended wait. A still of a recording has no token.
    bool endable;
    uint64_t token;
    const char *missing;
    char *endReason;
    char *ended;
} stillRequest;

// The lock and the condition of the recordings and of the ends of the waits (the second part of this file).
static GMutex recordingLock;
static GCond recordingChanged;
static const char *endOf(uint64_t token);
static void liveToken(uint64_t token);
static void forgetEnd(uint64_t token);
static char *endedWait(const char *missing, const char *end);
// The requests that wait for a step that the end of their token ends, which sp_capture_end_wait ends by their token. Guarded by
// recordingLock.
static GPtrArray *stillWaits;

typedef void (*mainStep)(stillRequest *request);
typedef struct {
    mainStep step;
    stillRequest *request;
} queuedStep;

// Ends the step that the caller waits for. After the end of the wait of a request, only the cleanup step ends a step: a signal of
// the ended step that comes before the cleanup step ran ends nothing.
static void finishStep(stillRequest *request) {
    g_mutex_lock(&request->lock);
    if (request->endReason == NULL) {
        request->stepDone = true;
        g_cond_broadcast(&request->changed);
    }
    g_mutex_unlock(&request->lock);
}
static void finishCleanup(stillRequest *request) {
    g_mutex_lock(&request->lock);
    request->stepDone = true;
    g_cond_broadcast(&request->changed);
    g_mutex_unlock(&request->lock);
}

static void runQueuedStep(uintptr_t context) {
    queuedStep *queued = (queuedStep *)context;
    queued->step(queued->request);
    g_free(queued);
}

// A copy of the failure of the steps, which the caller frees with free. The steps keep their own failure until the cleanup step,
// because a signal of a window may still read it on the main thread.
static char *stepFailure(stillRequest *request) {
    g_mutex_lock(&request->lock);
    const char *text = request->ended != NULL ? request->ended : request->failure;
    char *failure = text != NULL ? strdup(text) : NULL;
    g_mutex_unlock(&request->lock);
    return failure;
}

// Runs step on the main thread through the UI queue and waits until the step calls finishStep, which it may do in a later
// iteration of the main context.
static void runOnMain(stillRequest *request, mainStep step) {
    g_mutex_lock(&request->lock);
    request->stepDone = false;
    g_mutex_unlock(&request->lock);
    queuedStep *queued = g_new(queuedStep, 1);
    *queued = (queuedStep){ step, request };
    sp_ui_enqueue(runQueuedStep, (uintptr_t)queued);
    g_mutex_lock(&request->lock);
    while (!request->stepDone) g_cond_wait(&request->changed, &request->lock);
    g_mutex_unlock(&request->lock);
}

// Sets the end of the wait of request from the thread of the end. Call it with recordingLock held.
static void endStillWait(stillRequest *request, const char *reason) {
    g_mutex_lock(&request->lock);
    if (request->endReason == NULL) request->endReason = g_strdup(reason);
    g_cond_broadcast(&request->changed);
    g_mutex_unlock(&request->lock);
}

// Runs step on the main thread and waits until it ends or, for a request of a still or of the start of a recording, until the end
// of its token, also an end that came before this wait. An ended wait sets the error of the request, `<missing> before <end>`. When
// the step ended first, the request stays open to its next step, whose wait reads the end of the token again.
static void runEndableStep(stillRequest *request, mainStep step) {
    if (!request->endable) {
        runOnMain(request, step);
        return;
    }
    g_mutex_lock(&request->lock);
    request->stepDone = false;
    g_mutex_unlock(&request->lock);
    g_mutex_lock(&recordingLock);
    if (stillWaits == NULL) stillWaits = g_ptr_array_new();
    g_ptr_array_add(stillWaits, request);
    const char *end = endOf(request->token);
    if (end != NULL) endStillWait(request, end);
    g_mutex_unlock(&recordingLock);
    queuedStep *queued = g_new(queuedStep, 1);
    *queued = (queuedStep){ step, request };
    sp_ui_enqueue(runQueuedStep, (uintptr_t)queued);
    g_mutex_lock(&request->lock);
    while (!request->stepDone && request->endReason == NULL) g_cond_wait(&request->changed, &request->lock);
    char *reason = request->stepDone ? NULL : g_strdup(request->endReason);
    if (request->stepDone) g_clear_pointer(&request->endReason, g_free);
    g_mutex_unlock(&request->lock);
    g_mutex_lock(&recordingLock);
    g_ptr_array_remove_fast(stillWaits, request);
    char *ended = reason != NULL ? endedWait(request->missing, reason) : NULL;
    g_mutex_unlock(&recordingLock);
    if (reason == NULL) return;
    g_mutex_lock(&request->lock);
    request->ended = ended;
    g_mutex_unlock(&request->lock);
    g_free(reason);
}

// The window number of window (sp_window_number), 0 for a window that is not realized. A read of the window tree that the X server
// answers with an error gives 0 and sets *failure (freed with free) unless it is set.
static uint32_t windowNumberOf(GtkWidget *window, char **failure) {
    uint32_t number = 0;
    char *read = NULL;
    if (!sp_window_number(GTK_WINDOW(window), &number, &read)) captureFailure(failure, "%s", read);
    free(read);
    return number;
}

// The window number of window for a record of the application log, which records a failed read of the number.
static uint32_t loggedWindowNumber(GtkWidget *window) {
    char *failure = NULL;
    uint32_t number = windowNumberOf(window, &failure);
    if (failure != NULL) sp_log_error("still window number", failure);
    free(failure);
    return number;
}

static bool numberTaken(stillRequest *request, uint32_t number) {
    for (guint at = 0; at < request->numbers->len; at++) {
        if (g_array_index(request->numbers, uint32_t, at) == number) return true;
    }
    return false;
}

// Adds the windows of GTK that GTK shows with the window number number, and, recursively, the transient windows of them. The
// containers of the child web views of a foreign top-level window share its number, so the number names each of them, and the
// still reads the number once.
static void collectWindows(stillRequest *request, uint32_t number, GList *toplevels) {
    if (number == 0 || numberTaken(request, number)) return;
    g_array_append_val(request->numbers, number);
    // The top layer of a window lies above it and is no window of GTK, so its number follows the number of its window.
    uint32_t layer = sp_foreign_top_layer(number);
    if (layer != 0 && !numberTaken(request, layer)) g_array_append_val(request->numbers, layer);
    guint first = request->windows->len;
    for (GList *item = toplevels; item != NULL && request->failure == NULL; item = item->next) {
        if (gtk_widget_get_mapped(item->data) && windowNumberOf(item->data, &request->failure) == number)
            g_ptr_array_add(request->windows, g_object_ref(item->data));
    }
    guint last = request->windows->len;
    for (GList *item = toplevels; item != NULL && request->failure == NULL; item = item->next) {
        GtkWindow *owner = gtk_window_get_transient_for(item->data);
        for (guint at = first; at < last; at++) {
            if (owner != NULL && GTK_WIDGET(owner) == g_ptr_array_index(request->windows, at) && gtk_widget_get_mapped(item->data))
                collectWindows(request, windowNumberOf(item->data, &request->failure), toplevels);
        }
    }
}

// A window of GTK that GTK shows with the window number windowNumber, or NULL. A failed read of a number sets *failure.
static GtkWidget *shownWindow(long windowNumber, char **failure) {
    GtkWidget *found = NULL;
    GList *toplevels = gtk_window_list_toplevels();
    for (GList *item = toplevels; item != NULL && found == NULL && *failure == NULL; item = item->next) {
        if (windowNumber > 0 && gtk_widget_get_mapped(item->data) && windowNumberOf(item->data, failure) == (uint32_t)windowNumber)
            found = item->data;
    }
    g_list_free(toplevels);
    return found;
}

// Adds every window of the application that GTK shows and that meets the monitor that holds window, and sets the area of
// request to that monitor in root coordinates: GDK gives the geometry of a monitor in application pixels, which its scale
// factor turns into the pixels of the X server.
static void collectDisplay(stillRequest *request, GtkWidget *window) {
    GdkWindow *native = gtk_widget_get_window(window);
    GdkMonitor *monitor = gdk_display_get_monitor_at_window(gdk_window_get_display(native), native);
    if (monitor == NULL) {
        captureFailure(&request->failure, "window %ld is on no display", request->windowNumber);
        return;
    }
    GdkRectangle area;
    gdk_monitor_get_geometry(monitor, &area);
    int factor = gdk_monitor_get_scale_factor(monitor);
    request->area = (GdkRectangle){ area.x * factor, area.y * factor, area.width * factor, area.height * factor };
    GList *toplevels = gtk_window_list_toplevels();
    for (GList *item = toplevels; item != NULL && request->failure == NULL; item = item->next) {
        if (!gtk_widget_get_mapped(item->data)) continue;
        uint32_t number = windowNumberOf(item->data, &request->failure);
        if (number == 0) continue;
        GdkRectangle frame;
        gdk_window_get_frame_extents(gtk_widget_get_window(item->data), &frame);
        if (!gdk_rectangle_intersect(&frame, &area, NULL)) continue;
        g_ptr_array_add(request->windows, g_object_ref(item->data));
        if (!numberTaken(request, number)) g_array_append_val(request->numbers, number);
        uint32_t layer = sp_foreign_top_layer(number);
        if (layer != 0 && !numberTaken(request, layer)) g_array_append_val(request->numbers, layer);
    }
    g_list_free(toplevels);
}

// Reads on the main thread the windows that a still of request takes: the window and its transient windows that GTK shows, or
// with display the windows of the application on its monitor.
static void readShownWindows(stillRequest *request) {
    GtkWidget *window = shownWindow(request->windowNumber, &request->failure);
    if (window == NULL) {
        captureFailure(&request->failure, "window %ld is not on screen", request->windowNumber);
        return;
    }
    request->scale = gdk_window_get_scale_factor(gtk_widget_get_window(window));
    if (request->display) {
        collectDisplay(request, window);
        return;
    }
    GList *toplevels = gtk_window_list_toplevels();
    collectWindows(request, (uint32_t)request->windowNumber, toplevels);
    g_list_free(toplevels);
}

static void resolveStep(stillRequest *request) {
    sp_stall_mark_capture_work();
    char *failure = NULL;
    if (sp_window_server(&failure) == NULL || (failure = sp_window_server_composite()) != NULL) {
        request->failure = failure;
        finishStep(request);
        return;
    }
    readShownWindows(request);
    finishStep(request);
}

// Ends the draw step once the last frame clock and the last top layer ended their frame.
static void frameEnded(stillRequest *request) {
    if (request->pendingPaints > 0 || request->failure != NULL) return;
    // The frame ended on the side of GTK and of each layer; the sync returns once the X server processed its drawing, so the
    // pixmap read that the still sends after this step reads that drawing.
    gdk_display_sync(gdk_display_get_default());
    finishStep(request);
}

static void painted(GdkFrameClock *clock, gpointer data) {
    stillRequest *request = data;
    for (guint at = 0; at < request->clocks->len; at++) {
        gulong *handler = &g_array_index(request->clockHandlers, gulong, at);
        if (g_ptr_array_index(request->clocks, at) == clock && *handler != 0) {
            g_signal_handler_disconnect(clock, *handler);
            *handler = 0;
            request->pendingPaints--;
        }
    }
    frameEnded(request);
}

// The first event base of the DAMAGE extension on the Xlib connection of GDK, or -1 when the X server has none.
static int damageEvents(Display *display) {
    static int base = -2;
    int error = 0;
    if (base == -2 && !XDamageQueryExtension(display, &base, &error)) base = -1;
    return base;
}

// The damage event of a top layer on the connection of GDK: the layer drew its frame into its pixmap.
static GdkFilterReturn layerDamaged(GdkXEvent *xevent, GdkEvent *event, gpointer data) {
    (void)event;
    stillRequest *request = data;
    const XEvent *x = xevent;
    Display *display = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    if (x->type != damageEvents(display) + XDamageNotify) return GDK_FILTER_CONTINUE;
    const XDamageNotifyEvent *notify = xevent;
    for (guint at = 0; at < request->layers->len; at++) {
        Damage *damage = &g_array_index(request->damages, Damage, at);
        if (g_array_index(request->layers, uint32_t, at) != notify->drawable || *damage == 0) continue;
        XDamageDestroy(display, *damage);
        *damage = 0;
        request->pendingPaints--;
        frameEnded(request);
    }
    return GDK_FILTER_CONTINUE;
}

static bool gtkWindowNumber(stillRequest *request, uint32_t number) {
    for (guint at = 0; at < request->windows->len; at++) {
        GdkWindow *drawn = gtk_widget_get_window(g_ptr_array_index(request->windows, at));
        if (drawn != NULL && GDK_WINDOW_XID(drawn) == number) return true;
    }
    return false;
}

// Sends each shown top layer of the still an Expose of its whole area and waits for the first damage of its pixmap. A layer that
// is not viewable draws no frame and holds no pixel of the still.
static void drawLayers(stillRequest *request) {
    Display *display = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    for (guint at = 0; at < request->numbers->len; at++) {
        uint32_t number = g_array_index(request->numbers, uint32_t, at);
        if (gtkWindowNumber(request, number)) continue;
        if (damageEvents(display) < 0) {
            captureFailure(&request->failure, "the X server has no DAMAGE extension for the top layer %u", number);
            finishStep(request);
            return;
        }
        XWindowAttributes attributes;
        gdk_x11_display_error_trap_push(gdk_display_get_default());
        bool viewable = XGetWindowAttributes(display, number, &attributes) && attributes.map_state == IsViewable;
        Damage damage = viewable ? XDamageCreate(display, number, XDamageReportNonEmpty) : 0;
        if (viewable) {
            XEvent expose = { .xexpose = { .type = Expose, .display = display, .window = number, .width = attributes.width,
                                  .height = attributes.height } };
            XSendEvent(display, number, False, ExposureMask, &expose);
        }
        if (gdk_x11_display_error_trap_pop(gdk_display_get_default()) != 0 || !viewable) continue;
        if (!request->filtering) gdk_window_add_filter(NULL, layerDamaged, request);
        request->filtering = true;
        g_array_append_val(request->layers, number);
        g_array_append_val(request->damages, damage);
        request->pendingPaints++;
    }
    XFlush(display);
}

static void unmapped(GtkWidget *window, gpointer data) {
    stillRequest *request = data;
    if (request->failure != NULL || request->pendingPaints == 0) return;
    captureFailure(&request->failure, "window %u was hidden before its still was drawn", loggedWindowNumber(window));
    finishStep(request);
}

// Makes GTK draw every window of the still in its next frame and finishes once each frame clock that paints them ended that frame.
static void drawStep(stillRequest *request) {
    sp_stall_mark_capture_work();
    for (guint at = 0; at < request->windows->len; at++) {
        GtkWidget *window = g_ptr_array_index(request->windows, at);
        gulong unmap = g_signal_connect(window, "unmap", G_CALLBACK(unmapped), request);
        g_array_append_val(request->unmapHandlers, unmap);
        GdkWindow *drawn = gtk_widget_get_mapped(window) ? gtk_widget_get_window(window) : NULL;
        if (drawn == NULL) {
            captureFailure(&request->failure, "window %u is not on screen", loggedWindowNumber(window));
            finishStep(request);
            return;
        }
        GdkFrameClock *clock = gdk_window_get_frame_clock(drawn);
        bool known = false;
        for (guint other = 0; other < request->clocks->len; other++)
            known = known || g_ptr_array_index(request->clocks, other) == clock;
        gdk_window_invalidate_rect(drawn, NULL, TRUE);
        if (known) continue;
        g_ptr_array_add(request->clocks, g_object_ref(clock));
        gulong handler = g_signal_connect(clock, "after-paint", G_CALLBACK(painted), request);
        g_array_append_val(request->clockHandlers, handler);
        request->pendingPaints++;
        gdk_frame_clock_request_phase(clock, GDK_FRAME_CLOCK_PHASE_PAINT);
    }
    drawLayers(request);
}

static void cleanupStep(stillRequest *request) {
    sp_stall_mark_capture_work();
    for (guint at = 0; at < request->clocks->len; at++) {
        gulong handler = g_array_index(request->clockHandlers, gulong, at);
        if (handler != 0) g_signal_handler_disconnect(g_ptr_array_index(request->clocks, at), handler);
    }
    if (request->filtering) gdk_window_remove_filter(NULL, layerDamaged, request);
    Display *display = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    gdk_x11_display_error_trap_push(gdk_display_get_default());
    for (guint at = 0; at < request->damages->len; at++) {
        Damage damage = g_array_index(request->damages, Damage, at);
        if (damage != 0) XDamageDestroy(display, damage);
    }
    gdk_x11_display_error_trap_pop_ignored(gdk_display_get_default());
    for (guint at = 0; at < request->unmapHandlers->len; at++)
        g_signal_handler_disconnect(g_ptr_array_index(request->windows, at), g_array_index(request->unmapHandlers, gulong, at));
    if (request->shown != NULL) {
        g_signal_handler_disconnect(request->shown, request->mapHandler);
        g_signal_handler_disconnect(request->shown, request->destroyHandler);
        g_clear_object(&request->shown);
    }
    g_ptr_array_unref(request->clocks);
    g_ptr_array_unref(request->windows);
    free(request->failure);
    request->failure = NULL;
    finishCleanup(request);
}

// Redirects window into an offscreen pixmap and sets *fresh when this call made the redirection. A client may hold one redirection
// of a window, so BadAccess answers a window that the connection of the library redirected before.
static bool redirect(xcb_connection_t *connection, uint32_t window, long windowNumber, bool *fresh, char **error) {
    xcb_generic_error_t *failure =
        xcb_request_check(connection, xcb_composite_redirect_window_checked(connection, window, XCB_COMPOSITE_REDIRECT_AUTOMATIC));
    if (failure == NULL) {
        *fresh = true;
        return true;
    }
    if (failure->error_code == XCB_ACCESS) {
        free(failure);
        return true;
    }
    if (failure->error_code == XCB_WINDOW) {
        free(failure);
        return captureFailure(error, "window %ld is not on screen", windowNumber);
    }
    return xFailure(error, "RedirectWindow", windowNumber, failure);
}

// The pixels of one window in its Composite pixmap and its place in root coordinates, the place of the outer edge of its border.
typedef struct {
    uint32_t window;
    size_t stacking;
    int x;
    int y;
    int width;
    int height;
    bool alpha;
    xcb_get_image_reply_t *image;
} windowImage;

static const xcb_visualtype_t *findVisual(const xcb_setup_t *setup, xcb_visualid_t id, uint8_t *depth) {
    for (xcb_screen_iterator_t screens = xcb_setup_roots_iterator(setup); screens.rem > 0; xcb_screen_next(&screens)) {
        for (xcb_depth_iterator_t depths = xcb_screen_allowed_depths_iterator(screens.data); depths.rem > 0; xcb_depth_next(&depths)) {
            for (xcb_visualtype_iterator_t visuals = xcb_depth_visuals_iterator(depths.data); visuals.rem > 0;
                 xcb_visualtype_next(&visuals)) {
                if (visuals.data->visual_id != id) continue;
                *depth = depths.data->depth;
                return visuals.data;
            }
        }
    }
    return NULL;
}

static uint8_t bitsPerPixel(const xcb_setup_t *setup, uint8_t depth) {
    for (xcb_format_iterator_t formats = xcb_setup_pixmap_formats_iterator(setup); formats.rem > 0; xcb_format_next(&formats)) {
        if (formats.data->depth == depth) return formats.data->bits_per_pixel;
    }
    return 0;
}

// Reads the pixels of window from its Composite pixmap. The library reads 32-bit TrueColor pixels in the byte order B, G, R and
// alpha or padding, the layout of CAIRO_FORMAT_ARGB32 on a little-endian machine; another layout fails with what it found.
static bool readWindow(xcb_connection_t *connection, uint32_t root, windowImage *image, long windowNumber, char **error) {
    xcb_generic_error_t *failure = NULL;
    xcb_get_geometry_reply_t *geometry =
        xcb_get_geometry_reply(connection, xcb_get_geometry(connection, image->window), &failure);
    if (geometry == NULL) return xFailure(error, "GetGeometry", windowNumber, failure);
    xcb_get_window_attributes_reply_t *attributes =
        xcb_get_window_attributes_reply(connection, xcb_get_window_attributes(connection, image->window), &failure);
    if (attributes == NULL) {
        free(geometry);
        return xFailure(error, "GetWindowAttributes", windowNumber, failure);
    }
    xcb_translate_coordinates_reply_t *place =
        xcb_translate_coordinates_reply(connection, xcb_translate_coordinates(connection, image->window, root, 0, 0), &failure);
    if (place == NULL) {
        free(geometry);
        free(attributes);
        return xFailure(error, "TranslateCoordinates", windowNumber, failure);
    }
    int border = geometry->border_width;
    image->x = place->dst_x - border;
    image->y = place->dst_y - border;
    image->width = geometry->width + 2 * border;
    image->height = geometry->height + 2 * border;
    const xcb_setup_t *setup = xcb_get_setup(connection);
    uint8_t depth = 0;
    const xcb_visualtype_t *visual = findVisual(setup, attributes->visual, &depth);
    uint8_t bits = bitsPerPixel(setup, geometry->depth);
    bool layout = visual != NULL && visual->_class == XCB_VISUAL_CLASS_TRUE_COLOR && visual->red_mask == 0xff0000 &&
        visual->green_mask == 0xff00 && visual->blue_mask == 0xff && bits == 32 &&
        setup->image_byte_order == XCB_IMAGE_ORDER_LSB_FIRST && (geometry->depth == 24 || geometry->depth == 32);
    uint8_t windowDepth = geometry->depth;
    free(geometry);
    free(attributes);
    free(place);
    if (!layout) {
        return captureFailure(error,
            "window %u has pixels of depth %u, %u bits per pixel, %s byte order and a visual that is not 32-bit TrueColor BGRA",
            image->window, windowDepth, bits, setup->image_byte_order == XCB_IMAGE_ORDER_LSB_FIRST ? "LSB first" : "MSB first");
    }
    image->alpha = windowDepth == 32;
    xcb_pixmap_t pixmap = xcb_generate_id(connection);
    failure = xcb_request_check(connection, xcb_composite_name_window_pixmap_checked(connection, image->window, pixmap));
    if (failure != NULL) return xFailure(error, "NameWindowPixmap", windowNumber, failure);
    image->image = xcb_get_image_reply(connection,
        xcb_get_image(connection, XCB_IMAGE_FORMAT_Z_PIXMAP, pixmap, 0, 0, image->width, image->height, UINT32_MAX), &failure);
    xcb_free_pixmap(connection, pixmap);
    xcb_flush(connection);
    if (image->image == NULL) return xFailure(error, "GetImage", windowNumber, failure);
    if (xcb_get_image_data_length(image->image) < image->width * image->height * 4) {
        return captureFailure(error, "the X server gave %d bytes for the %dx%d pixels of window %u",
            xcb_get_image_data_length(image->image), image->width, image->height, image->window);
    }
    return true;
}

static int byStacking(const void *a, const void *b) {
    const windowImage *left = a, *right = b;
    return left->stacking < right->stacking ? -1 : left->stacking > right->stacking;
}

// A buffer of bytes mapped from the system, zero-filled, not from malloc: its unmapping gives its pages back to the system at once,
// where the allocator kept freed large blocks of stills as memory of the process.
static uint8_t *mapBuffer(size_t bytes) {
    void *buffer = mmap(NULL, bytes, PROT_READ | PROT_WRITE, MAP_ANONYMOUS | MAP_PRIVATE, -1, 0);
    return buffer == MAP_FAILED ? NULL : buffer;
}
static void unmapBuffer(uint8_t *buffer, size_t bytes) {
    if (buffer != NULL) munmap(buffer, bytes);
}

// The image of a still: header bytes that the caller fills, then the BGRA pixels of the rectangle that the windows of the still
// cover (or of the area of a still of the display), premultiplied alpha, width × 4 bytes per row, in a mapping of mapped bytes.
// windows holds the windows of the still from the front to the back.
typedef struct {
    uint8_t *mapping;
    size_t mapped;
    size_t header;
    int width;
    int height;
    int stride;
    GArray *windows;
} composedImage;

static void releaseImage(composedImage *image) {
    unmapBuffer(image->mapping, image->mapped);
    image->mapping = NULL;
    if (image->windows != NULL) g_array_unref(image->windows);
    image->windows = NULL;
}

// Takes the images of the windows numbers and draws them from the bottom to the top of their stacking order into one image of the
// rectangle that holds them, or of area when it is given, after header bytes of the mapping.
static bool composeImage(xcb_connection_t *connection, GArray *numbers, long windowNumber, const GdkRectangle *area, size_t header,
    composedImage *composed, char **error) {
    *composed = (composedImage){ .header = header };
    if (numbers->len == 0) return captureFailure(error, "window %ld is not on screen", windowNumber);
    xcb_generic_error_t *failure = NULL;
    xcb_query_tree_reply_t *own = xcb_query_tree_reply(connection,
        xcb_query_tree(connection, g_array_index(numbers, uint32_t, 0)), &failure);
    if (own == NULL) return xFailure(error, "QueryTree", windowNumber, failure);
    uint32_t root = own->root;
    free(own);
    xcb_query_tree_reply_t *tree = xcb_query_tree_reply(connection, xcb_query_tree(connection, root), &failure);
    if (tree == NULL) return xFailure(error, "QueryTree of the root window", windowNumber, failure);
    xcb_window_t *children = xcb_query_tree_children(tree);
    int length = xcb_query_tree_children_length(tree);
    guint count = numbers->len;
    windowImage *images = g_new0(windowImage, count);
    bool read = true;
    for (guint at = 0; at < count && read; at++) {
        images[at].window = g_array_index(numbers, uint32_t, at);
        uint32_t top = 0;
        char *topFailure = NULL;
        if (!sp_window_top(connection, images[at].window, &top, &topFailure)) {
            read = captureFailure(error, "window %ld is not on screen: %s", windowNumber, topFailure);
            free(topFailure);
            break;
        }
        images[at].stacking = (size_t)length;
        for (int index = 0; index < length; index++) {
            if (children[index] == top) images[at].stacking = (size_t)index;
        }
        read = readWindow(connection, root, &images[at], windowNumber, error);
    }
    free(tree);
    bool drawn = false;
    if (read) {
        qsort(images, count, sizeof *images, byStacking);
        int left = images[0].x, top = images[0].y, right = left + images[0].width, bottom = top + images[0].height;
        for (guint at = 1; at < count; at++) {
            left = MIN(left, images[at].x);
            top = MIN(top, images[at].y);
            right = MAX(right, images[at].x + images[at].width);
            bottom = MAX(bottom, images[at].y + images[at].height);
        }
        if (area != NULL) left = area->x, top = area->y, right = area->x + area->width, bottom = area->y + area->height;
        int width = right - left, height = bottom - top, stride = cairo_format_stride_for_width(CAIRO_FORMAT_ARGB32, width);
        size_t page = (size_t)sysconf(_SC_PAGESIZE);
        size_t mapped = (header + (size_t)stride * (size_t)height + page - 1) / page * page;
        uint8_t *mapping = width > 0 && height > 0 ? mapBuffer(mapped) : NULL;
        if (mapping == NULL) {
            captureFailure(error, "no memory for the %dx%d still of window %ld", width, height, windowNumber);
        } else {
            uint8_t *canvas = mapping + header;
            for (guint at = 0; at < count; at++) {
                const uint8_t *source = xcb_get_image_data(images[at].image);
                // The columns and rows of the window inside the image: a still of the display holds only its area.
                int fromX = MAX(0, left - images[at].x), toX = MIN(images[at].width, right - images[at].x);
                for (int y = MAX(0, top - images[at].y); y < MIN(images[at].height, bottom - images[at].y); y++) {
                    const uint8_t *from = source + ((size_t)y * (size_t)images[at].width + (size_t)fromX) * 4;
                    uint8_t *to = canvas + (size_t)(images[at].y - top + y) * (size_t)stride + (size_t)(images[at].x - left + fromX) * 4;
                    for (int x = fromX; x < toX; x++, from += 4, to += 4) {
                        if (!images[at].alpha) {
                            to[0] = from[0], to[1] = from[1], to[2] = from[2], to[3] = 0xff;
                            continue;
                        }
                        // A 32-bit window holds premultiplied alpha, as CAIRO_FORMAT_ARGB32 does: source over destination.
                        unsigned keep = 255u - from[3];
                        for (int channel = 0; channel < 4; channel++)
                            to[channel] = (uint8_t)(from[channel] + (to[channel] * keep + 127u) / 255u);
                    }
                }
            }
            GArray *windows = g_array_sized_new(FALSE, FALSE, sizeof(uint32_t), count);
            for (guint at = count; at > 0; at--) g_array_append_val(windows, images[at - 1].window);
            *composed = (composedImage){ mapping, mapped, header, width, height, stride, windows };
            drawn = true;
        }
    }
    for (guint at = 0; at < count; at++) free(images[at].image);
    g_free(images);
    return drawn;
}

static stillRequest *newRequest(long windowNumber, bool display) {
    stillRequest *request = g_new0(stillRequest, 1);
    *request = (stillRequest){
        .windowNumber = windowNumber,
        .display = display,
        .windows = g_ptr_array_new_with_free_func(g_object_unref),
        .numbers = g_array_new(FALSE, FALSE, sizeof(uint32_t)),
        .clocks = g_ptr_array_new_with_free_func(g_object_unref),
        .clockHandlers = g_array_new(FALSE, FALSE, sizeof(gulong)),
        .unmapHandlers = g_array_new(FALSE, FALSE, sizeof(gulong)),
        .layers = g_array_new(FALSE, FALSE, sizeof(uint32_t)),
        .damages = g_array_new(FALSE, FALSE, sizeof(Damage)),
    };
    g_mutex_init(&request->lock);
    g_cond_init(&request->changed);
    return request;
}

// Ends request on the main thread and frees it.
static void endRequest(stillRequest *request) {
    runOnMain(request, cleanupStep);
    g_array_unref(request->numbers);
    g_array_unref(request->clockHandlers);
    g_array_unref(request->unmapHandlers);
    g_array_unref(request->layers);
    g_array_unref(request->damages);
    g_free(request->endReason);
    g_free(request->ended);
    g_mutex_clear(&request->lock);
    g_cond_clear(&request->changed);
    g_free(request);
}

// Reads the windows of request on the main thread and, unless only is set, redirects each into its Composite pixmap; a window that
// this call redirected for the first time is drawn again in full before it returns. Returns the XCB connection, or NULL with
// *failure.
static xcb_connection_t *prepareWindows(stillRequest *request, bool only, char **failure) {
    runOnMain(request, resolveStep);
    *failure = stepFailure(request);
    if (*failure != NULL) return NULL;
    xcb_connection_t *connection = sp_window_server(failure);
    if (connection == NULL || only) return connection;
    bool fresh = false;
    for (guint at = 0; at < request->numbers->len; at++) {
        if (!redirect(connection, g_array_index(request->numbers, uint32_t, at), request->windowNumber, &fresh, failure)) return NULL;
    }
    if (fresh) {
        runEndableStep(request, drawStep);
        *failure = stepFailure(request);
        if (*failure != NULL) return NULL;
    }
    return connection;
}

// Forgets the end of token when its still returns, and returns taken.
static bool stillReturned(uint64_t token, bool taken) {
    g_mutex_lock(&recordingLock);
    forgetEnd(token);
    g_mutex_unlock(&recordingLock);
    return taken;
}

bool sp_capture_still(long windowNumber, const char *path, uint64_t token, char **error) {
    if (error == NULL) {
        fprintf(stderr, "error: still capture: an error output is required\n");
        return stillReturned(token, false);
    }
    *error = NULL;
    if (path == NULL) return stillReturned(token, captureFailure(error, "still capture needs a path"));
    // The still waits for steps on the main thread, so a call on the main thread would wait for itself.
    if (gettid() == getpid()) return stillReturned(token, captureFailure(error, "a still is taken off the main thread"));
    g_mutex_lock(&recordingLock);
    liveToken(token);
    g_mutex_unlock(&recordingLock);
    stillRequest *request = newRequest(windowNumber, false);
    // The end of token ends the wait for the frame of a window that the still redirected for the first time.
    request->endable = true;
    request->token = token;
    request->missing = "still capture did not answer";
    char *failure = NULL;
    xcb_connection_t *connection = prepareWindows(request, false, &failure);
    composedImage image;
    bool taken = connection != NULL && composeImage(connection, request->numbers, windowNumber, NULL, 0, &image, &failure);
    if (taken) {
        cairo_surface_t *surface =
            cairo_image_surface_create_for_data(image.mapping, CAIRO_FORMAT_ARGB32, image.width, image.height, image.stride);
        cairo_status_t status = cairo_surface_write_to_png(surface, path);
        cairo_surface_destroy(surface);
        releaseImage(&image);
        taken = status == CAIRO_STATUS_SUCCESS || captureFailure(&failure, "cannot write %s: %s", path, cairo_status_to_string(status));
    }
    endRequest(request);
    *error = failure;
    return stillReturned(token, taken);
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Recordings (capture.h, docs/spec/diagnostics.md): a series of stills of the prepared window, each requested at its planned time.
//
// Still n is planned at the request of still 0 plus n·gap. A thread of the recording waits for the planned time of the next still
// and requests it on a worker, whether or not the stills before it completed: the plan is a time that the caller set, and no event
// of the X server or of GTK marks it, so the thread waits for that time on the clock of the recording. A recording without a gap
// (gap 0) plans each still after still 0 at a frame of the recorded window: the after-paint of the frame clock that paints it
// (sp_widget_frame_clock), which the recording keeps updating so that the clock runs a frame at each refresh that GDK paces, also
// while nothing in the window changes. The handler plans and requests the next still at each after-paint on the main thread, so
// the recording follows the frames that the window gets and assumes no refresh rate. Each still reads the
// Composite pixmaps of its windows on its worker through the XCB connection of the library, as a still does, so the main thread
// neither waits for the X server nor moves a request. The windows of the next still follow GTK: each map and unmap of a window of
// the application reads, on the main thread, the windows that GTK shows of the recorded window.
//
// The times of a recording are CLOCK_MONOTONIC nanoseconds, the clock of sp_mono_ns, written in the fields of the raw Mach ticks of
// the macOS recording with the timebase 1/1. display-link.json holds the state unavailable and no observation (kNoDisplayLink).

// The frame file: header (12 bytes of uint32, 64 bytes of float64), marker, compressed count, checksum, then the LZ4 block.
static const size_t kFrameHeader = 3 * sizeof(uint32_t) + 8 * sizeof(double);
static const size_t kFrameEncodedHeader = kFrameHeader + 12;
// The bytes of an LZ4 block of a still of pixels bytes: the worst case of LZ4 (LZ4_compressBound), pixels + pixels / 255 + 16,
// with the 128 bytes that the macOS recording adds for its encoder, so the bounds of the writer are those of the contract.
static size_t encodedCapacity(size_t pixels) { return pixels + pixels / 255 + 16 + 128; }
static size_t pageRound(size_t bytes) {
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    return (bytes + page - 1) / page * page;
}

// The upper limit of the bytes of the encoded frames that wait for the writer, and of the stills in flight from their request until
// their pixels are unmapped (docs/spec/diagnostics.md).
static const size_t kCapturePendingBytes = 128u << 20;
static const guint kCaptureInFlight = 8;

enum { STILL_NOT_REQUESTED, STILL_WRITTEN, STILL_FAILED };
static const char *const outcomeNames[] = { "not-requested", "written", "failed" };
enum { STAGE_WRITE_START, STAGE_WRITE_COMPLETE, STAGE_WRITER_ENQUEUED, STAGE_WRITER_START, STAGE_WRITER_COMPLETE, STAGE_COUNT };
static const char *const stageNames[] = { "writeStartTime", "writeCompleteTime", "writerEnqueuedTime", "writerStartTime",
    "writerCompleteTime" };

// The record of one planned still, a row of stills.jsonl. A time of 0 is a time that was not read.
typedef struct {
    int outcome;
    // The planned time of a still of a recording without a gap: the after-paint that requested it, or 0 before it.
    uint64_t planned;
    uint64_t requested;
    uint64_t completed;
    char *error;
    bool frame;
    bool profile;
    // The windows of the still from the front to the back; NULL for a still that was not requested.
    GArray *windows;
    uint64_t stages[STAGE_COUNT];
} stillRow;

// One recording. Every field after the plan is guarded by recordingLock.
typedef struct {
    char *session;
    char *directory;
    long windowNumber;
    bool display;
    // The gap of the plan in ms, or 0 for a recording that takes a still at each frame of the window.
    double gap;
    guint planned;
    uint64_t start;
    stillRow *rows;
    guint nextIndex;
    guint outcomes;
    guint inFlight;
    int written;
    bool closed;
    bool requestsDone;
    bool firstSettled;
    bool stopArmed;
    bool stopReached;
    uint64_t stopAfter;
    bool profileWritten;
    // The windows of the next still, refreshed on the main thread, or the reason that GTK shows no window of it.
    GArray *target;
    char *targetFailure;
    GdkRectangle area;
    int scale;
    GThread *requests;
    GThreadPool *workers;
    GThreadPool *writer;
    // The recorded window and the handler of its destroy, which ends the recording.
    GtkWidget *window;
    gulong closeHandler;
    // The frame clock of a recording without a gap and its after-paint handler, or the reason that the recording observes none.
    GdkFrameClock *clock;
    gulong paintHandler;
    char *clockFailure;
} recording;

// The state of the recordings and of the waits of the capture calls, guarded by recordingLock. recordingChanged announces each
// change of it.
static recording *current;
static long preparedWindow = -1;
static bool preparedDisplay;
static uint64_t sessionSequence;
static GString *recordingError;
// The texts that sp_capture_error gave out, kept until the next start clears the error.
static GPtrArray *errorTexts;
static int recordingMissed;
static int recordingLate;
static double recordingLongestGap;
// The live tokens of the capture calls and the end of each (sp_capture_end_wait), NULL until it ends: a token lives from the first
// of sp_capture_begin_wait and the start of its call until its call returns or sp_capture_finish_wait, so the table holds no token
// whose call returned.
static GHashTable *captureEnds;
// The bytes of the encoded frames that wait for the writer.
static GMutex pendingLock;
static size_t pendingBytes;

static uint64_t plannedTime(recording *r, guint index) {
    if (r->gap == 0) return r->rows[index].planned;
    return r->start + (uint64_t)llround((double)index * r->gap * 1e6);
}

static bool operationFailure(char **error, const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    char *text = NULL;
    if (vasprintf(&text, format, arguments) < 0) {
        fprintf(stderr, "error: capture: no memory for an error text\n");
        abort();
    }
    va_end(arguments);
    *error = text;
    return false;
}

// Appends message to the error of the recordings. Call it with recordingLock held.
static void appendError(const char *message) {
    if (recordingError == NULL) recordingError = g_string_new(message);
    else g_string_append_printf(recordingError, "; %s", message);
}

// Sets an error of the recording and stores it as an error record of the application.
static void setCaptureError(const char *message) {
    g_mutex_lock(&recordingLock);
    appendError(message);
    g_mutex_unlock(&recordingLock);
    sp_log_error("capture", message);
}

// Clears the error of the recordings at the start of a recording. Call it with recordingLock held.
static void clearError(void) {
    if (recordingError != NULL) g_string_free(recordingError, TRUE);
    recordingError = NULL;
    if (errorTexts != NULL) g_ptr_array_set_size(errorTexts, 0);
}

const char *sp_capture_error(void) {
    g_mutex_lock(&recordingLock);
    if (errorTexts == NULL) errorTexts = g_ptr_array_new_with_free_func(g_free);
    char *text = g_strdup(recordingError != NULL ? recordingError->str : "");
    g_ptr_array_add(errorTexts, text);
    g_mutex_unlock(&recordingLock);
    return text;
}

static bool hasError(void) {
    g_mutex_lock(&recordingLock);
    bool has = recordingError != NULL;
    g_mutex_unlock(&recordingLock);
    return has;
}

// The end of the wait of token, or NULL. Call it with recordingLock held.
static const char *endOf(uint64_t token) { return captureEnds != NULL ? g_hash_table_lookup(captureEnds, &token) : NULL; }

// Makes token live, keeping an end that it has already. Call it with recordingLock held.
static void liveToken(uint64_t token) {
    if (captureEnds == NULL) captureEnds = g_hash_table_new_full(g_int64_hash, g_int64_equal, g_free, g_free);
    if (!g_hash_table_contains(captureEnds, &token)) g_hash_table_insert(captureEnds, g_memdup2(&token, sizeof token), NULL);
}

// Forgets token and its end when the call of token returns. Only that call reads the end of its token, and calls of several tokens
// wait at once, so the return of a call keeps the other tokens, also earlier ones whose calls have not read their ends. Call it
// with recordingLock held.
static void forgetEnd(uint64_t token) {
    if (captureEnds != NULL) g_hash_table_remove(captureEnds, &token);
}

void sp_capture_begin_wait(uint64_t token) {
    g_mutex_lock(&recordingLock);
    liveToken(token);
    g_mutex_unlock(&recordingLock);
}

void sp_capture_finish_wait(uint64_t token) {
    g_mutex_lock(&recordingLock);
    forgetEnd(token);
    g_mutex_unlock(&recordingLock);
}

size_t sp_capture_test_live_tokens(void) {
    g_mutex_lock(&recordingLock);
    size_t count = captureEnds != NULL ? g_hash_table_size(captureEnds) : 0;
    g_mutex_unlock(&recordingLock);
    return count;
}

void sp_capture_end_wait(uint64_t token, const char *reason) {
    const char *text = reason != NULL ? reason : "its wait ended";
    g_mutex_lock(&recordingLock);
    if (captureEnds == NULL || !g_hash_table_contains(captureEnds, &token)) {
        g_mutex_unlock(&recordingLock);
        // The call of token returned, or the token never lived, so the end reaches no wait.
        char *dropped = g_strdup_printf("the end of token %" G_GUINT64_FORMAT " came after its call returned: %s", token, text);
        sp_log_info("capture wait", dropped);
        g_free(dropped);
        return;
    }
    if (endOf(token) == NULL) g_hash_table_replace(captureEnds, g_memdup2(&token, sizeof token), g_strdup(text));
    for (guint at = 0; stillWaits != NULL && at < stillWaits->len; at++) {
        stillRequest *request = g_ptr_array_index(stillWaits, at);
        if (request->token == token) endStillWait(request, endOf(token));
    }
    g_cond_broadcast(&recordingChanged);
    g_mutex_unlock(&recordingLock);
}

// The error of a wait that the end of its token ended, `<missing> before <end>`, which the caller frees with g_free. Call it with
// recordingLock held.
static char *endedWait(const char *missing, const char *end) {
    char *message = g_strdup_printf("%s before %s", missing, end);
    sp_log_error("capture wait", message);
    return message;
}

static void emitLifecycle(recording *r, const char *phase, uint8_t level, long index, const char *reason) {
    if (!sp_event_gate(SP_CLASS_LIFECYCLE, level)) return;
    g_mutex_lock(&recordingLock);
    int written = r->written;
    guint settled = r->outcomes;
    uint64_t requested = index >= 0 ? r->rows[index].requested : 0, completed = index >= 0 ? r->rows[index].completed : 0;
    g_mutex_unlock(&recordingLock);
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "session");
    json_builder_add_string_value(builder, r->session);
    json_builder_set_member_name(builder, "phase");
    json_builder_add_string_value(builder, phase);
    json_builder_set_member_name(builder, "windowNumber");
    json_builder_add_int_value(builder, r->windowNumber);
    json_builder_set_member_name(builder, "display");
    json_builder_add_boolean_value(builder, r->display);
    json_builder_set_member_name(builder, "gap");
    if (r->gap > 0) json_builder_add_double_value(builder, r->gap);
    else json_builder_add_null_value(builder);
    json_builder_set_member_name(builder, "plannedStills");
    json_builder_add_int_value(builder, r->planned);
    const char *names[] = { "plannedMachTicks", "requestedMachTicks", "completedMachTicks" };
    uint64_t times[] = { index >= 0 ? plannedTime(r, (guint)index) : 0, requested, completed };
    json_builder_set_member_name(builder, "index");
    if (index >= 0) json_builder_add_int_value(builder, index);
    else json_builder_add_null_value(builder);
    for (int at = 0; at < 3; at++) {
        json_builder_set_member_name(builder, names[at]);
        if (times[at] == 0) {
            json_builder_add_null_value(builder);
            continue;
        }
        char *text = g_strdup_printf("%" G_GUINT64_FORMAT, times[at]);
        json_builder_add_string_value(builder, text);
        g_free(text);
    }
    json_builder_set_member_name(builder, "machTimebaseNumerator");
    json_builder_add_int_value(builder, 1);
    json_builder_set_member_name(builder, "machTimebaseDenominator");
    json_builder_add_int_value(builder, 1);
    json_builder_set_member_name(builder, "written");
    json_builder_add_int_value(builder, written);
    json_builder_set_member_name(builder, "settled");
    json_builder_add_int_value(builder, settled);
    // The windows of a still are read when GTK maps or unmaps a window, so no read is ever skipped.
    json_builder_set_member_name(builder, "skippedWindowReads");
    json_builder_add_int_value(builder, 0);
    json_builder_set_member_name(builder, "reason");
    if (reason != NULL) json_builder_add_string_value(builder, reason);
    else json_builder_add_null_value(builder);
    json_builder_end_object(builder);
    JsonNode *root = json_builder_get_root(builder);
    char *fields = json_to_string(root, FALSE);
    if (!sp_event(SP_CLASS_LIFECYCLE, level, "native.capture.lifecycle", fields))
        sp_log_error("capture lifecycle", "capture lifecycle event was not stored");
    g_free(fields);
    json_node_unref(root);
    g_object_unref(builder);
}

// Settles still index: its outcome, its error and whether it wrote its frame. The first settled still 0 ends the wait of the start,
// and the stop waits until every requested still settled.
static void settleStill(recording *r, guint index, int outcome, const char *error) {
    g_mutex_lock(&recordingLock);
    stillRow *row = &r->rows[index];
    row->outcome = outcome;
    g_free(row->error);
    row->error = g_strdup(error);
    row->frame = outcome == STILL_WRITTEN;
    if (!row->frame) row->profile = false;
    if (row->frame) r->written++;
    r->outcomes++;
    if (index == 0) r->firstSettled = true;
    // A recording is a record of the window, so a still that it lost is a fact of the recording (the stop reply, the outcome of
    // its row and the warn event still-failed), not an error record of the application.
    if (error != NULL) {
        char *message = g_strdup_printf("still %u: %s", index, error);
        appendError(message);
        g_free(message);
    }
    g_cond_broadcast(&recordingChanged);
    g_mutex_unlock(&recordingLock);
    if (error != NULL) emitLifecycle(r, "still-failed", SP_EVENT_WARN, index, error);
}

static void setStage(recording *r, guint index, int stage, uint64_t time) {
    g_mutex_lock(&recordingLock);
    r->rows[index].stages[stage] = time;
    g_mutex_unlock(&recordingLock);
}

// The ICC profile of the stills and its file name in a recording folder, color-<first 16 hex digits of its SHA-256>.icc. GTK 3 and
// WebKitGTK draw the values of sRGB into the windows and convert no colour for a display, so the pixels of a still are sRGB values;
// lcms2 makes the sRGB profile, once per process, so every still of the process names the same file.
typedef struct {
    GBytes *bytes;
    char *name;
    char *failure;
} colorProfile;
static gpointer makeProfile(gpointer unused) {
    (void)unused;
    colorProfile *profile = g_new0(colorProfile, 1);
    cmsHPROFILE srgb = cmsCreate_sRGBProfile();
    cmsUInt32Number size = 0;
    void *bytes = NULL;
    if (srgb == NULL || !cmsSaveProfileToMem(srgb, NULL, &size) || size == 0 || (bytes = g_malloc(size)) == NULL
        || !cmsSaveProfileToMem(srgb, bytes, &size)) {
        profile->failure = g_strdup("lcms2 made no sRGB profile");
        g_free(bytes);
    } else {
        profile->bytes = g_bytes_new_take(bytes, size);
        char *digest = g_compute_checksum_for_bytes(G_CHECKSUM_SHA256, profile->bytes);
        profile->name = g_strdup_printf("color-%.16s.icc", digest);
        g_free(digest);
    }
    if (srgb != NULL) cmsCloseProfile(srgb);
    return profile;
}
static colorProfile *srgbProfile(void) {
    static GOnce once = G_ONCE_INIT;
    return g_once(&once, makeProfile, NULL);
}

// Writes the profile file into the folder of r once and returns its name, or NULL with *failure.
static const char *profileFile(recording *r, char **failure) {
    colorProfile *profile = srgbProfile();
    if (profile->failure != NULL) {
        *failure = g_strdup(profile->failure);
        return NULL;
    }
    g_mutex_lock(&recordingLock);
    if (!r->profileWritten) {
        char *path = g_build_filename(r->directory, profile->name, NULL);
        GError *error = NULL;
        gsize size = 0;
        const char *data = g_bytes_get_data(profile->bytes, &size);
        if (g_file_set_contents(path, data, (gssize)size, &error)) {
            r->profileWritten = true;
        } else {
            *failure = g_strdup_printf("the colour profile %s could not be written: %s", profile->name, error->message);
            g_error_free(error);
        }
        g_free(path);
    }
    bool written = r->profileWritten;
    g_mutex_unlock(&recordingLock);
    return written ? profile->name : NULL;
}

// Reserves the bytes of an encoded frame, or answers false without waiting when they would pass kCapturePendingBytes.
static bool reservePending(size_t bytes) {
    g_mutex_lock(&pendingLock);
    bool admitted = bytes <= kCapturePendingBytes && pendingBytes <= kCapturePendingBytes - bytes;
    if (admitted) pendingBytes += bytes;
    g_mutex_unlock(&pendingLock);
    return admitted;
}
static void releasePending(size_t bytes) {
    g_mutex_lock(&pendingLock);
    pendingBytes -= bytes;
    g_mutex_unlock(&pendingLock);
}
static bool pendingFull(void) {
    g_mutex_lock(&pendingLock);
    bool full = pendingBytes >= kCapturePendingBytes;
    g_mutex_unlock(&pendingLock);
    return full;
}
static char *pendingFailure(void) {
    return g_strdup_printf("capture pending writer capacity exceeded (%zu bytes)", kCapturePendingBytes);
}

// One encoded frame that waits for the writer.
typedef struct {
    guint index;
    uint8_t *encoded;
    size_t bytes;
    size_t mapped;
} pendingFrame;

static char *fileFailure(const char *operation, const char *path, int error) {
    return g_strdup_printf("%s %s: %s", operation, path, g_strerror(error));
}

// Writes an encoded frame on the serial writer: first to a .partial file that is renamed when whole. The writer unmaps the frame
// and gives its bytes back to the limit of the writer.
static void writeFrame(gpointer data, gpointer user) {
    pendingFrame *frame = data;
    recording *r = user;
    setStage(r, frame->index, STAGE_WRITER_START, sp_mono_ns());
    char *name = g_strdup_printf("frame-%04u.bgra", frame->index);
    char *path = g_build_filename(r->directory, name, NULL);
    char *pending = g_strdup_printf("%s.partial", path);
    char *failure = NULL;
    FILE *file = fopen(pending, "wb");
    if (file == NULL) {
        // A path that could not be opened is not owned by this write, so it is not deleted.
        failure = fileFailure("open", pending, errno);
    } else {
        bool whole = fwrite(frame->encoded, frame->bytes, 1, file) == 1;
        if (!whole) failure = fileFailure("write", pending, errno);
        // Closes also after a write failure. Each failure keeps its own system error.
        bool closed = fclose(file) == 0;
        if (!closed) {
            char *closeFailure = fileFailure("close", pending, errno);
            char *joined = failure != NULL ? g_strdup_printf("%s; %s", failure, closeFailure) : g_strdup(closeFailure);
            g_free(failure);
            g_free(closeFailure);
            failure = joined;
        }
        if (whole && closed && rename(pending, path) != 0) failure = fileFailure("commit", path, errno);
        if (failure != NULL && unlink(pending) != 0 && errno != ENOENT) {
            char *removeFailure = fileFailure("remove", pending, errno);
            char *joined = g_strdup_printf("%s; %s", failure, removeFailure);
            g_free(failure);
            g_free(removeFailure);
            failure = joined;
        }
    }
    unmapBuffer(frame->encoded, frame->mapped);
    releasePending(frame->bytes);
    setStage(r, frame->index, STAGE_WRITER_COMPLETE, sp_mono_ns());
    if (failure != NULL) {
        char *message = g_strdup_printf("the frame was not written: %s", failure);
        settleStill(r, frame->index, STILL_FAILED, message);
        g_free(message);
    } else {
        settleStill(r, frame->index, STILL_WRITTEN, NULL);
    }
    g_free(failure);
    g_free(pending);
    g_free(path);
    g_free(name);
    g_free(frame);
}

// Encodes the frame of pixels bytes behind its header into a new mapping: the header, the marker, the compressed count, the CRC-32
// of the pixels and the lossless LZ4 block of all pixels and row padding. NULL with *failure when it cannot be encoded.
static uint8_t *encodeFrame(const uint8_t *frame, size_t pixels, size_t *bytes, size_t *mapped, char **failure) {
    size_t capacity = encodedCapacity(pixels);
    size_t reserved = pageRound(kFrameEncodedHeader + capacity);
    uint8_t *encoded = capacity <= (size_t)LZ4_MAX_INPUT_SIZE ? mapBuffer(reserved) : NULL;
    int compressed = 0;
    if (encoded != NULL) {
        memcpy(encoded, frame, kFrameHeader);
        memcpy(encoded + kFrameHeader, "LZ4S", 4);
        compressed = LZ4_compress_default((const char *)frame + kFrameHeader, (char *)encoded + kFrameEncodedHeader, (int)pixels,
            (int)capacity);
        uint32_t count = (uint32_t)compressed;
        uint32_t checksum = (uint32_t)crc32(0, frame + kFrameHeader, (uInt)pixels);
        memcpy(encoded + kFrameHeader + 4, &count, sizeof count);
        memcpy(encoded + kFrameHeader + 8, &checksum, sizeof checksum);
    }
    if (encoded == NULL || compressed <= 0) {
        unmapBuffer(encoded, reserved);
        *failure = g_strdup_printf("the frame could not be losslessly compressed (capacity %zu)", capacity);
        return NULL;
    }
    *bytes = kFrameEncodedHeader + (size_t)compressed;
    *mapped = pageRound(*bytes);
    // The pages after the encoded frame were mapped for the worst case only; they go back to the system now.
    if (*mapped < reserved) munmap(encoded + *mapped, reserved - *mapped);
    return encoded;
}

// Processes the image of still index after its completion: the header of its frame, the colour profile, the compression and the
// write of its frame. It releases the image on every way out.
static void processStill(recording *r, guint index, composedImage *image, int scale, uint64_t requested, uint64_t completed) {
    uint64_t processStarted = sp_mono_ns();
    size_t pixels = (size_t)image->stride * (size_t)image->height;
    // A still that waits for the writer would move the requests after it, so a still that finds the writer at its byte limit
    // fails instead.
    if (pendingFull()) {
        releaseImage(image);
        char *failure = pendingFailure();
        settleStill(r, index, STILL_FAILED, failure);
        g_free(failure);
        return;
    }
    char *profileFailure = NULL;
    const char *profile = profileFile(r, &profileFailure);
    if (profile == NULL) {
        releaseImage(image);
        settleStill(r, index, STILL_FAILED, profileFailure);
        g_free(profileFailure);
        return;
    }
    g_mutex_lock(&recordingLock);
    r->rows[index].profile = true;
    g_mutex_unlock(&recordingLock);
    uint32_t head[3] = { (uint32_t)image->width, (uint32_t)image->height, (uint32_t)image->stride };
    double info[8] = { 0, 0, (double)image->width / scale, (double)image->height / scale, 1, scale, (double)requested / 1e6,
        (double)completed / 1e6 };
    memcpy(image->mapping, head, sizeof head);
    memcpy(image->mapping + sizeof head, info, sizeof info);
    size_t bytes = 0, mapped = 0;
    char *encodeFailure = NULL;
    uint8_t *encoded = encodeFrame(image->mapping, pixels, &bytes, &mapped, &encodeFailure);
    // The pixels go back to the system once they are compressed: only the encoded frame waits for the writer.
    releaseImage(image);
    setStage(r, index, STAGE_WRITE_START, processStarted);
    setStage(r, index, STAGE_WRITE_COMPLETE, sp_mono_ns());
    if (encoded == NULL) {
        char *message = g_strdup_printf("the frame was not written: %s", encodeFailure);
        settleStill(r, index, STILL_FAILED, message);
        g_free(message);
        g_free(encodeFailure);
        return;
    }
    if (!reservePending(bytes)) {
        unmapBuffer(encoded, mapped);
        char *failure = pendingFailure();
        settleStill(r, index, STILL_FAILED, failure);
        g_free(failure);
        return;
    }
    pendingFrame *frame = g_new(pendingFrame, 1);
    *frame = (pendingFrame){ index, encoded, bytes, mapped };
    setStage(r, index, STAGE_WRITER_ENQUEUED, sp_mono_ns());
    GError *error = NULL;
    if (!g_thread_pool_push(r->writer, frame, &error)) {
        unmapBuffer(encoded, mapped);
        releasePending(bytes);
        g_free(frame);
        char *message = g_strdup_printf("the frame was not written: the writer did not start: %s", error->message);
        g_error_free(error);
        settleStill(r, index, STILL_FAILED, message);
        g_free(message);
    }
}

// Draws the window of the X window number again in full, on the main thread: a recording redirected it for the first time, so it
// held no pixels of its covered part before.
static void drawAgain(uintptr_t number) {
    sp_stall_mark_capture_work();
    GdkWindow *window = gdk_x11_window_lookup_for_display(gdk_display_get_default(), (Window)number);
    if (window != NULL) {
        gdk_window_invalidate_rect(window, NULL, TRUE);
        return;
    }
    // A top layer, a window of another client, draws again in answer to an Expose of its whole area.
    Display *display = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    XWindowAttributes attributes;
    gdk_x11_display_error_trap_push(gdk_display_get_default());
    if (XGetWindowAttributes(display, (Window)number, &attributes)) {
        XEvent expose = { .xexpose = { .type = Expose, .display = display, .window = (Window)number, .width = attributes.width,
                              .height = attributes.height } };
        XSendEvent(display, (Window)number, False, ExposureMask, &expose);
    }
    gdk_x11_display_error_trap_pop_ignored(gdk_display_get_default());
}

// Takes still index on its worker: reads the request time right before the reads of the X server and the completion time right
// after the pixels of its windows are drawn into one image, and records both with the windows that the still took.
static void takeStill(gpointer data, gpointer user) {
    recording *r = user;
    guint index = GPOINTER_TO_UINT(data) - 1;
    g_mutex_lock(&recordingLock);
    GArray *numbers = r->target != NULL ? g_array_copy(r->target) : NULL;
    char *targetFailure = g_strdup(r->targetFailure);
    GdkRectangle area = r->area;
    int scale = r->scale;
    g_mutex_unlock(&recordingLock);
    uint64_t requested = sp_mono_ns();
    if (targetFailure != NULL) {
        g_mutex_lock(&recordingLock);
        r->rows[index].requested = requested;
        r->rows[index].windows = g_array_new(FALSE, FALSE, sizeof(uint32_t));
        g_mutex_unlock(&recordingLock);
        settleStill(r, index, STILL_FAILED, targetFailure);
    } else {
        char *failure = NULL;
        composedImage image = { 0 };
        xcb_connection_t *connection = sp_window_server(&failure);
        bool taken = connection != NULL;
        for (guint at = 0; taken && at < numbers->len; at++) {
            bool fresh = false;
            uint32_t number = g_array_index(numbers, uint32_t, at);
            taken = redirect(connection, number, r->windowNumber, &fresh, &failure);
            if (taken && fresh) sp_ui_enqueue(drawAgain, number);
        }
        if (taken) taken = composeImage(connection, numbers, r->windowNumber, r->display ? &area : NULL, kFrameHeader, &image, &failure);
        uint64_t completed = sp_mono_ns();
        g_mutex_lock(&recordingLock);
        stillRow *row = &r->rows[index];
        row->requested = requested;
        row->completed = completed;
        row->windows = g_array_copy(taken ? image.windows : numbers);
        if (r->stopArmed && !r->stopReached && requested >= r->stopAfter) r->stopReached = true;
        g_cond_broadcast(&recordingChanged);
        g_mutex_unlock(&recordingLock);
        if (taken) processStill(r, index, &image, scale, requested, completed);
        else settleStill(r, index, STILL_FAILED, failure);
        free(failure);
    }
    g_free(targetFailure);
    if (numbers != NULL) g_array_unref(numbers);
    g_mutex_lock(&recordingLock);
    r->inFlight--;
    g_cond_broadcast(&recordingChanged);
    g_mutex_unlock(&recordingLock);
}

// Requests still index at now: on a worker, or, when kCaptureInFlight stills are in flight, it fails at once with no window, so the
// requests after it keep their planned times. Call it with recordingLock held; it returns with it held.
static void requestStill(recording *r, guint index, uint64_t now) {
    GError *error = NULL;
    if (r->inFlight < kCaptureInFlight) {
        r->inFlight++;
        if (g_thread_pool_push(r->workers, GUINT_TO_POINTER(index + 1), &error)) return;
        r->inFlight--;
    }
    stillRow *row = &r->rows[index];
    row->requested = now;
    row->windows = g_array_new(FALSE, FALSE, sizeof(uint32_t));
    char *failure = error != NULL ? g_strdup_printf("the worker of the still did not start: %s", error->message)
        : g_strdup_printf("capture in-flight capacity exceeded (%u stills)", kCaptureInFlight);
    if (error != NULL) g_error_free(error);
    g_mutex_unlock(&recordingLock);
    settleStill(r, index, STILL_FAILED, failure);
    g_mutex_lock(&recordingLock);
    g_free(failure);
}

// Requests every still whose planned time has come. A recording without a gap plans a still only at a frame of the window
// (framePainted), so no time makes one due. Call it with recordingLock held; it returns with it held.
static void requestDueStills(recording *r, uint64_t now) {
    while (r->gap > 0 && !r->closed && r->nextIndex < r->planned && plannedTime(r, r->nextIndex) <= now)
        requestStill(r, r->nextIndex++, now);
    if (r->nextIndex >= r->planned) r->requestsDone = true;
}

// The after-paint of the frame clock of the recorded window, on the main thread: a recording without a gap plans the next still at
// this frame and requests it. Still 0 is the still of the start, so a frame before the start plans no still.
static void framePainted(GdkFrameClock *clock, gpointer data) {
    (void)clock;
    recording *r = data;
    sp_stall_mark_capture_work();
    uint64_t now = sp_mono_ns();
    g_mutex_lock(&recordingLock);
    if (r->nextIndex > 0 && !r->closed && r->nextIndex < r->planned) {
        guint index = r->nextIndex++;
        r->rows[index].planned = now;
        requestStill(r, index, now);
        if (r->nextIndex >= r->planned) r->requestsDone = true;
        g_cond_broadcast(&recordingChanged);
    }
    g_mutex_unlock(&recordingLock);
}

// Closes the requests of r: no later still is requested, and the stills not requested fail with failure when it is given. Call it
// with recordingLock held.
static void closeRequests(recording *r, const char *failure) {
    r->closed = true;
    r->requestsDone = true;
    for (guint index = r->nextIndex; failure != NULL && index < r->planned; index++) {
        r->rows[index].outcome = STILL_FAILED;
        g_free(r->rows[index].error);
        r->rows[index].error = g_strdup(failure);
    }
    g_cond_broadcast(&recordingChanged);
}

// The thread of the plan: it waits for the planned time of the next still on the clock of g_get_monotonic_time, CLOCK_MONOTONIC as
// sp_mono_ns, and requests the stills that are due, until the requests close.
static gpointer requestStills(gpointer data) {
    recording *r = data;
    g_mutex_lock(&recordingLock);
    while (!r->closed && r->nextIndex < r->planned) {
        uint64_t due = plannedTime(r, r->nextIndex), now = sp_mono_ns();
        if (now < due) {
            // The wait ends at the microsecond at or after the planned time, or earlier at a change of the state.
            g_cond_wait_until(&recordingChanged, &recordingLock, (gint64)((due + 999) / 1000));
            continue;
        }
        requestDueStills(r, now);
    }
    g_mutex_unlock(&recordingLock);
    return NULL;
}

// Reads the windows of the next still of the current recording on the main thread.
static void refreshTarget(recording *r) {
    stillRequest *request = newRequest(r->windowNumber, r->display);
    readShownWindows(request);
    g_mutex_lock(&recordingLock);
    if (r->target != NULL) g_array_unref(r->target);
    g_free(r->targetFailure);
    r->target = request->failure == NULL ? g_array_ref(request->numbers) : NULL;
    r->targetFailure = request->failure != NULL ? g_strdup(request->failure) : NULL;
    r->area = request->area;
    r->scale = request->scale;
    g_mutex_unlock(&recordingLock);
    free(request->failure);
    g_ptr_array_unref(request->windows);
    g_ptr_array_unref(request->clocks);
    g_array_unref(request->numbers);
    g_array_unref(request->clockHandlers);
    g_array_unref(request->unmapHandlers);
    g_mutex_clear(&request->lock);
    g_cond_clear(&request->changed);
    g_free(request);
}

static void refreshCurrent(uintptr_t unused) {
    (void)unused;
    sp_stall_mark_capture_work();
    // Only the main thread sets and clears the recording whose windows it reads, so it stays while this step runs.
    g_mutex_lock(&recordingLock);
    recording *r = current;
    g_mutex_unlock(&recordingLock);
    if (r != NULL) refreshTarget(r);
}

// A window of the application mapped or unmapped: the windows of the next still are read again after GTK finished the change.
static gboolean windowShownOrHidden(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint, (void)data;
    if (count > 0 && GTK_IS_WINDOW(g_value_get_object(&values[0]))) {
        g_mutex_lock(&recordingLock);
        bool recorded = current != NULL;
        g_mutex_unlock(&recordingLock);
        if (recorded) sp_ui_enqueue(refreshCurrent, 0);
    }
    return TRUE;
}

static void recordedWindowClosed(GtkWidget *window, gpointer data) {
    (void)window;
    recording *r = data;
    char *closed = g_strdup_printf("the recorded window %ld closed", r->windowNumber);
    // The error is set before the requests close: closing them can end the wait of a stop, which reads whether the recording has
    // an error to decide whether the plan ended before its time.
    setCaptureError(closed);
    g_mutex_lock(&recordingLock);
    closeRequests(r, closed);
    g_mutex_unlock(&recordingLock);
    g_free(closed);
}

// Runs a step of a recording on the main thread and returns after it ran.
typedef struct {
    void (*step)(recording *r);
    recording *r;
    GMutex lock;
    GCond ran;
    bool done;
} recordingStep;
static void runRecordingStep(uintptr_t data) {
    recordingStep *queued = (recordingStep *)data;
    sp_stall_mark_capture_work();
    queued->step(queued->r);
    g_mutex_lock(&queued->lock);
    queued->done = true;
    g_cond_signal(&queued->ran);
    g_mutex_unlock(&queued->lock);
}
static void onMain(void (*step)(recording *r), recording *r) {
    if (gettid() == getpid()) {
        sp_stall_mark_capture_work();
        step(r);
        return;
    }
    recordingStep queued = { .step = step, .r = r };
    g_mutex_init(&queued.lock);
    g_cond_init(&queued.ran);
    sp_ui_enqueue(runRecordingStep, (uintptr_t)&queued);
    g_mutex_lock(&queued.lock);
    while (!queued.done) g_cond_wait(&queued.ran, &queued.lock);
    g_mutex_unlock(&queued.lock);
    g_mutex_clear(&queued.lock);
    g_cond_clear(&queued.ran);
}

// Starts the observations of a recording on the main thread: the hooks of the windows of the application, installed once, and the
// destroy of the recorded window, which ends the recording.
static void attachStep(recording *r) {
    static bool hooked;
    if (!hooked) {
        hooked = true;
        sp_observe_emission_hook("capture.windows", SP_OBSERVE_COUNT, GTK_TYPE_WIDGET, "map", windowShownOrHidden, NULL);
        sp_observe_emission_hook("capture.windows", SP_OBSERVE_COUNT, GTK_TYPE_WIDGET, "unmap", windowShownOrHidden, NULL);
    }
    char *failure = NULL;
    GtkWidget *window = shownWindow(r->windowNumber, &failure);
    if (failure != NULL) sp_log_error("recording window", failure);
    free(failure);
    if (window == NULL) return;
    r->window = g_object_ref(window);
    r->closeHandler = sp_observe_signal("capture.window_close", SP_OBSERVE_COUNT, window, "destroy",
        G_CALLBACK(recordedWindowClosed), r, 0);
    if (r->gap > 0) return;
    GdkFrameClock *clock = sp_widget_frame_clock(window);
    if (clock == NULL) {
        r->clockFailure = g_strdup_printf("the recorded window %ld has no frame clock", r->windowNumber);
        return;
    }
    r->paintHandler = sp_observe_signal("capture.frames", SP_OBSERVE_COUNT, clock, "after-paint", G_CALLBACK(framePainted), r, 0);
    if (r->paintHandler == 0) {
        r->clockFailure = g_strdup_printf("the frames of the recorded window %ld are not observed", r->windowNumber);
        return;
    }
    r->clock = g_object_ref(clock);
    // A frame clock that updates runs a frame at each refresh that GDK paces, so a window whose content does not change still has
    // its frames.
    gdk_frame_clock_begin_updating(clock);
}

static void detachStep(recording *r) {
    if (r->clock != NULL) {
        g_signal_handler_disconnect(r->clock, r->paintHandler);
        gdk_frame_clock_end_updating(r->clock);
        g_object_unref(r->clock);
        r->clock = NULL;
    }
    if (r->window == NULL) return;
    // The dispose of a destroyed window removed its handlers already.
    if (r->closeHandler != 0 && g_signal_handler_is_connected(r->window, r->closeHandler))
        g_signal_handler_disconnect(r->window, r->closeHandler);
    g_object_unref(r->window);
    r->window = NULL;
}

static void addTime(JsonBuilder *builder, const char *name, uint64_t time) {
    json_builder_set_member_name(builder, name);
    if (time == 0) {
        json_builder_add_null_value(builder);
        return;
    }
    char *text = g_strdup_printf("%" G_GUINT64_FORMAT, time);
    json_builder_add_string_value(builder, text);
    g_free(text);
}

static bool writeStills(recording *r) {
    GString *contents = g_string_new(NULL);
    g_mutex_lock(&recordingLock);
    for (guint index = 0; index < r->planned; index++) {
        stillRow *row = &r->rows[index];
        JsonBuilder *builder = json_builder_new();
        json_builder_begin_object(builder);
        json_builder_set_member_name(builder, "index");
        json_builder_add_int_value(builder, index);
        addTime(builder, "planned", plannedTime(r, index));
        addTime(builder, "requested", row->requested);
        addTime(builder, "completed", row->completed);
        json_builder_set_member_name(builder, "outcome");
        json_builder_add_string_value(builder, outcomeNames[row->outcome]);
        json_builder_set_member_name(builder, "error");
        if (row->error != NULL) json_builder_add_string_value(builder, row->error);
        else json_builder_add_null_value(builder);
        json_builder_set_member_name(builder, "frame");
        if (row->frame) {
            char *frame = g_strdup_printf("frame-%04u.bgra", index);
            json_builder_add_string_value(builder, frame);
            g_free(frame);
        } else {
            json_builder_add_null_value(builder);
        }
        json_builder_set_member_name(builder, "windows");
        if (row->windows != NULL) {
            json_builder_begin_array(builder);
            for (guint at = 0; at < row->windows->len; at++) json_builder_add_int_value(builder, g_array_index(row->windows, uint32_t, at));
            json_builder_end_array(builder);
        } else {
            json_builder_add_null_value(builder);
        }
        // The X server names no colour space, so a still names its space by its profile only.
        json_builder_set_member_name(builder, "colorSpace");
        json_builder_add_null_value(builder);
        json_builder_set_member_name(builder, "colorProfile");
        if (row->frame && row->profile) json_builder_add_string_value(builder, srgbProfile()->name);
        else json_builder_add_null_value(builder);
        json_builder_set_member_name(builder, "requestedGap");
        if (r->gap > 0) json_builder_add_double_value(builder, r->gap);
        else json_builder_add_null_value(builder);
        json_builder_set_member_name(builder, "machTimebaseNumerator");
        json_builder_add_int_value(builder, 1);
        json_builder_set_member_name(builder, "machTimebaseDenominator");
        json_builder_add_int_value(builder, 1);
        for (int stage = 0; stage < STAGE_COUNT; stage++) addTime(builder, stageNames[stage], row->stages[stage]);
        json_builder_end_object(builder);
        JsonNode *node = json_builder_get_root(builder);
        char *line = json_to_string(node, FALSE);
        g_string_append(contents, line);
        g_string_append_c(contents, '\n');
        g_free(line);
        json_node_unref(node);
        g_object_unref(builder);
    }
    g_mutex_unlock(&recordingLock);
    char *path = g_build_filename(r->directory, "stills.jsonl", NULL);
    GError *error = NULL;
    bool written = g_file_set_contents(path, contents->str, (gssize)contents->len, &error);
    if (!written) {
        char *message = g_strdup_printf("stills.jsonl could not be written to %s: %s", path, error->message);
        setCaptureError(message);
        g_free(message);
        g_error_free(error);
    }
    g_free(path);
    g_string_free(contents, TRUE);
    return written;
}

// The record of the display link: the X protocol reports no refresh of the display, and the frame clock of GTK holds the refresh
// interval of a display only when a compositing manager reports it (_NET_WM_FRAME_TIMINGS); on Xvfb, which has no refresh, its
// timings hold none and its frames follow an interval that GTK assumes (docs/spec/hosts.md#linux-state). The record holds none.
static const char *const kNoDisplayLink = "the X server reports no refresh of the display, so a recording on Linux observes no "
    "display link";

static bool writeDisplayLink(recording *r) {
    char *text = g_strdup_printf("{\n  \"state\": \"unavailable\",\n  \"reason\": \"%s\",\n  \"observations\": [],\n"
        "  \"omittedObservations\": 0\n}\n", kNoDisplayLink);
    char *path = g_build_filename(r->directory, "display-link.json", NULL);
    GError *error = NULL;
    bool written = g_file_set_contents(path, text, -1, &error);
    if (!written) {
        char *message = g_strdup_printf("capture display-link trace could not write %s: %s", path, error->message);
        setCaptureError(message);
        g_free(message);
        g_error_free(error);
    }
    g_free(path);
    g_free(text);
    return written;
}

static void freeRecording(recording *r) {
    for (guint index = 0; index < r->planned; index++) {
        g_free(r->rows[index].error);
        if (r->rows[index].windows != NULL) g_array_unref(r->rows[index].windows);
    }
    g_free(r->rows);
    if (r->target != NULL) g_array_unref(r->target);
    g_free(r->targetFailure);
    g_free(r->clockFailure);
    g_free(r->session);
    g_free(r->directory);
    g_free(r);
}

// Ends the recording: every still whose planned time has come is requested, no later still is requested, every requested still
// settles, the records are written, and the counts of the recording become those of sp_capture_missed, sp_capture_late and
// sp_capture_longest_gap.
static int finishRecording(recording *r) {
    g_mutex_lock(&recordingLock);
    requestDueStills(r, sp_mono_ns());
    closeRequests(r, NULL);
    g_mutex_unlock(&recordingLock);
    if (r->requests != NULL) g_thread_join(r->requests);
    g_mutex_lock(&recordingLock);
    while (r->outcomes < r->nextIndex || r->inFlight > 0) g_cond_wait(&recordingChanged, &recordingLock);
    g_mutex_unlock(&recordingLock);
    g_thread_pool_free(r->workers, FALSE, TRUE);
    g_thread_pool_free(r->writer, FALSE, TRUE);
    onMain(detachStep, r);
    writeStills(r);
    writeDisplayLink(r);
    int written = 0, missed = 0, late = 0;
    double longest = 0;
    uint64_t previous = 0, gap = (uint64_t)llround(r->gap * 1e6);
    g_mutex_lock(&recordingLock);
    written = r->written;
    for (guint index = 0; index < r->planned; index++) {
        stillRow *row = &r->rows[index];
        if (row->outcome != STILL_WRITTEN) {
            missed++;
        } else {
            if (previous != 0 && row->requested > previous) longest = MAX(longest, (double)(row->requested - previous) / 1e6);
            previous = row->requested;
        }
        // A still of a recording without a gap is planned when it is requested, so it is never late.
        if (r->gap > 0 && row->requested > plannedTime(r, index) + gap) late++;
    }
    recordingMissed = missed;
    recordingLate = late;
    recordingLongestGap = longest;
    bool failed = recordingError != NULL;
    char *reason = failed ? g_strdup(recordingError->str) : NULL;
    g_mutex_unlock(&recordingLock);
    // A recording with an error ends at warn: a failure that is not a lost still was stored as an error where it happened.
    g_free(reason);
    g_mutex_lock(&recordingLock);
    if (current == r) current = NULL;
    g_mutex_unlock(&recordingLock);
    char *summary = g_strdup_printf("%d of %u planned stills written, %d missed, %d late, longest gap %.1fms", written, r->planned,
        missed, late, longest);
    sp_log_info("capture", summary);
    g_free(summary);
    freeRecording(r);
    return written;
}

// The plan of a start, or the reason it is refused. The arguments are checked before the prepared window.
// The recording of a new window from its first still (sp_capture_hold_new_window). The hold is set while it waits for or holds a
// show, and the held window, off the screen, keeps its X window number until the start of its recording puts it on screen and
// takes still 0 of it. The state is guarded by recordingLock, and recordingChanged announces the held show to the wait.
static bool holdSet;
static bool heldShown;
static long heldNumber = -1;

// Takes the held window on the main thread: GTK creates the X window of a window that it has not shown at its realization, so the
// window is realized off the screen and the wait reports that X window.
static void windowHeld(void *context, GtkWindow *window) {
    (void)context;
    gtk_widget_realize(GTK_WIDGET(window));
    long number = loggedWindowNumber(GTK_WIDGET(window));
    g_mutex_lock(&recordingLock);
    heldNumber = number;
    heldShown = true;
    g_cond_broadcast(&recordingChanged);
    g_mutex_unlock(&recordingLock);
}

static bool isHeldWindow(long windowNumber) {
    g_mutex_lock(&recordingLock);
    bool held = heldShown && heldNumber > 0 && heldNumber == windowNumber;
    g_mutex_unlock(&recordingLock);
    return held;
}

// Clears the state of the hold of this file, after the hold of the show ended.
static void forgetHold(void) {
    g_mutex_lock(&recordingLock);
    holdSet = false;
    heldShown = false;
    heldNumber = -1;
    g_cond_broadcast(&recordingChanged);
    g_mutex_unlock(&recordingLock);
}

bool sp_capture_hold_new_window(char **error) {
    if (error == NULL) {
        sp_log_error("capture hold", "an error output is required");
        return false;
    }
    *error = NULL;
    if (gettid() != getpid()) return operationFailure(error, "the hold of a new window is set on the main thread");
    g_mutex_lock(&recordingLock);
    bool running = current != NULL;
    // The failure of the wait that this hold begins is the error of the recordings, so the hold begins it without the failures of
    // earlier waits, as the start of a recording does.
    if (!running) clearError();
    g_mutex_unlock(&recordingLock);
    if (running) return operationFailure(error, "capture is already running");
    if (!sp_window_show_hold_next(windowHeld, NULL)) return operationFailure(error, "a new window is already held for a recording");
    g_mutex_lock(&recordingLock);
    holdSet = true;
    heldShown = false;
    heldNumber = -1;
    g_mutex_unlock(&recordingLock);
    return true;
}

long sp_capture_wait_new_window(uint64_t token) {
    g_mutex_lock(&recordingLock);
    liveToken(token);
    char *failure = NULL;
    long number = -1;
    if (!holdSet) {
        failure = g_strdup("no new window is held for a recording");
    } else {
        const char *end = NULL;
        while (holdSet && !heldShown && (end = endOf(token)) == NULL) g_cond_wait(&recordingChanged, &recordingLock);
        if (heldShown && heldNumber > 0) number = heldNumber;
        else if (heldShown) failure = g_strdup("the held window has no X window");
        else if (end != NULL) failure = endedWait("no new window was shown", end);
        else failure = g_strdup("no new window was shown before the hold ended");
    }
    bool held = holdSet;
    forgetEnd(token);
    g_mutex_unlock(&recordingLock);
    if (failure == NULL) return number;
    setCaptureError(failure);
    g_free(failure);
    if (held) sp_capture_release_new_window();
    return -1;
}

static void releaseHeldWindow(void) {
    GtkWindow *window = sp_window_show_release_held();
    if (window != NULL) g_object_unref(window);
    forgetHold();
}

static void releaseHeldStep(uintptr_t unused) {
    (void)unused;
    releaseHeldWindow();
}

void sp_capture_release_new_window(void) {
    if (gettid() == getpid()) releaseHeldWindow();
    else sp_ui_enqueue(releaseHeldStep, 0);
}

// The wait of the start for the map of the held window ends at the map-event of the window, at its destroy or at the end of the
// token of the start, after which the cleanup step disconnects the handlers. Each end runs on the main thread.
static void endHeldShow(stillRequest *request, const char *failure) {
    g_signal_handler_disconnect(request->shown, request->mapHandler);
    g_signal_handler_disconnect(request->shown, request->destroyHandler);
    g_clear_object(&request->shown);
    if (failure != NULL) captureFailure(&request->failure, "%s", failure);
    finishStep(request);
}

static gboolean heldMapped(GtkWidget *window, GdkEvent *event, gpointer data) {
    (void)window, (void)event;
    endHeldShow(data, NULL);
    return FALSE;
}

static void heldShowDestroyed(GtkWidget *window, gpointer data) {
    (void)window;
    stillRequest *request = data;
    char *failure = g_strdup_printf("the held window %ld was destroyed before it was mapped", request->windowNumber);
    endHeldShow(request, failure);
    g_free(failure);
}

// Puts the held window on screen on the main thread (sp_window_show_release_held) and finishes once the X server mapped it, which
// it reports with map-event: a window manager maps a window that a client asks to map in a later request of its own, and a still
// reads the pixmap of a mapped window only.
static void showHeldStep(stillRequest *request) {
    sp_stall_mark_capture_work();
    GtkWindow *window = sp_window_show_release_held();
    forgetHold();
    if (window == NULL) {
        captureFailure(&request->failure, "the held window %ld was destroyed before its recording", request->windowNumber);
        finishStep(request);
        return;
    }
    request->shown = GTK_WIDGET(window);
    request->mapHandler = g_signal_connect(window, "map-event", G_CALLBACK(heldMapped), request);
    request->destroyHandler = g_signal_connect(window, "destroy", G_CALLBACK(heldShowDestroyed), request);
}

static char *planStills(double gap, double seconds, int frames, guint *planned) {
    if (gap != 0 && (!isfinite(gap) || gap < 1 || gap > 1000)) return g_strdup("gap must be a number of milliseconds from 1 to 1000");
    bool hasSeconds = seconds != 0, hasFrames = frames != 0;
    if (hasSeconds && hasFrames) return g_strdup("give seconds or frames, not both");
    if (!hasSeconds && !hasFrames) return g_strdup("a recording needs seconds or frames");
    // The frames of a window come at times that no plan knows, so a length in seconds gives no number of stills.
    if (gap == 0 && hasSeconds) return g_strdup("a recording without a gap takes frames, not seconds");
    if (hasSeconds) {
        if (!(seconds > 0 && seconds <= 600)) return g_strdup("seconds must be above 0 and at most 600");
        // Every still whose planned time n·gap is before the length.
        double count = ceil(seconds * 1000 / gap);
        if (count > 4096) return g_strdup_printf("the recording plans %.0f stills, more than 4096", count);
        *planned = (guint)count;
        return NULL;
    }
    if (frames < 1 || frames > 4096) return g_strdup("frames must be an integer from 1 to 4096");
    *planned = (guint)frames;
    return NULL;
}

bool sp_capture_open(long windowNumber, bool display, char **error) {
    if (error == NULL) {
        sp_log_error("capture open", "an error output is required");
        return false;
    }
    *error = NULL;
    g_mutex_lock(&recordingLock);
    bool running = current != NULL;
    // A failed open leaves no prepared window, so a later start does not record the window of an earlier open.
    if (!running) preparedWindow = -1;
    g_mutex_unlock(&recordingLock);
    if (running) return operationFailure(error, "capture is already running");
    // The open reads the windows on the main thread and waits for that step.
    if (gettid() == getpid()) return operationFailure(error, "a recording is opened off the main thread");
    // The held window is off the screen until the start puts it there.
    if (display || !isHeldWindow(windowNumber)) {
        stillRequest *request = newRequest(windowNumber, display);
        char *failure = NULL;
        bool prepared = prepareWindows(request, true, &failure) != NULL;
        endRequest(request);
        if (!prepared) {
            *error = failure;
            return false;
        }
    }
    g_mutex_lock(&recordingLock);
    preparedWindow = windowNumber;
    preparedDisplay = display;
    g_mutex_unlock(&recordingLock);
    return true;
}

// The error of sp_capture_start, which the caller frees with free (capture.h): a copy from malloc of a text of GLib, which it frees.
static char *startError(char *failure) {
    char *text = strdup(failure);
    g_free(failure);
    if (text == NULL) {
        fprintf(stderr, "error: capture: no memory for an error text\n");
        abort();
    }
    return text;
}

// Ends a start that failed before its recording began: its token is forgotten and its error, a text of GLib, returned.
static bool refuseStart(uint64_t token, char **error, char *failure) {
    g_mutex_lock(&recordingLock);
    forgetEnd(token);
    g_mutex_unlock(&recordingLock);
    *error = startError(failure);
    return false;
}

bool sp_capture_start(const char *directory, double gap, double seconds, int frames, uint64_t token, char **error) {
    if (error == NULL) {
        sp_log_error("capture start", "an error output is required");
        return false;
    }
    *error = NULL;
    g_mutex_lock(&recordingLock);
    liveToken(token);
    bool running = current != NULL;
    if (!running) clearError();
    long windowNumber = preparedWindow;
    bool display = preparedDisplay;
    g_mutex_unlock(&recordingLock);
    if (running) return refuseStart(token, error, g_strdup("capture is already running"));
    guint planned = 0;
    char *refused = planStills(gap, seconds, frames, &planned);
    if (refused != NULL) return refuseStart(token, error, refused);
    if (windowNumber < 0) return refuseStart(token, error, g_strdup("capture has no prepared window"));
    if (directory == NULL) return refuseStart(token, error, g_strdup("capture directory is null"));
    if (!g_utf8_validate(directory, -1, NULL)) return refuseStart(token, error, g_strdup("capture directory is not valid UTF-8"));
    // The start prepares the windows on the main thread and waits for that step.
    if (gettid() == getpid()) return refuseStart(token, error, g_strdup("a recording is started off the main thread"));

    recording *r = g_new0(recording, 1);
    r->directory = g_strdup(directory);
    r->windowNumber = windowNumber;
    r->display = display;
    r->gap = gap;
    r->planned = planned;
    r->rows = g_new0(stillRow, planned);
    r->scale = 1;
    GError *poolError = NULL;
    r->workers = g_thread_pool_new(takeStill, r, (gint)kCaptureInFlight, FALSE, &poolError);
    if (r->workers != NULL) r->writer = g_thread_pool_new(writeFrame, r, 1, FALSE, &poolError);
    if (r->writer == NULL) {
        char *failure = g_strdup_printf("the workers of the stills could not be made: %s", poolError->message);
        g_error_free(poolError);
        if (r->workers != NULL) g_thread_pool_free(r->workers, TRUE, TRUE);
        freeRecording(r);
        return refuseStart(token, error, failure);
    }
    // Still 0 takes the windows that the start prepares: a window that the recording redirects for the first time is drawn again
    // in full before still 0 reads it. A window that GTK does not show fails still 0 and with it the start. A held window goes on
    // screen first, and still 0 takes it once the X server mapped it.
    // The end of the token ends the wait for the map of the held window and for the frame of a redirected window; the start then
    // fails before its recording begins.
    stillRequest *request = newRequest(windowNumber, display);
    request->endable = true;
    request->token = token;
    request->missing = "the first still was not written";
    char *prepareFailure = NULL;
    if (!display && isHeldWindow(windowNumber)) {
        runEndableStep(request, showHeldStep);
        prepareFailure = stepFailure(request);
    }
    if (prepareFailure == NULL && prepareWindows(request, false, &prepareFailure) != NULL) r->target = g_array_ref(request->numbers);
    else {
        // The failure of a step comes from malloc, and the recording keeps its texts in GLib strings.
        r->targetFailure = g_strdup(prepareFailure);
        free(prepareFailure);
    }
    r->area = request->area;
    r->scale = request->scale > 0 ? request->scale : 1;
    g_mutex_lock(&request->lock);
    bool prepareEnded = request->ended != NULL;
    g_mutex_unlock(&request->lock);
    endRequest(request);

    g_mutex_lock(&recordingLock);
    if (current != NULL || prepareEnded) {
        g_mutex_unlock(&recordingLock);
        g_thread_pool_free(r->workers, TRUE, TRUE);
        g_thread_pool_free(r->writer, TRUE, TRUE);
        char *failure = g_strdup(prepareEnded ? r->targetFailure : "capture is already running");
        if (prepareEnded) setCaptureError(failure);
        freeRecording(r);
        return refuseStart(token, error, failure);
    }
    r->session = g_strdup_printf("capture-%" G_GUINT64_FORMAT, ++sessionSequence);
    current = r;
    g_mutex_unlock(&recordingLock);
    onMain(attachStep, r);

    // The plan starts at the request of still 0; the thread of the plan requests stills 1 and later at their planned times whether
    // or not still 0 has completed.
    char *timerFailure = NULL;
    g_mutex_lock(&recordingLock);
    r->start = sp_mono_ns();
    if (gap == 0) r->rows[0].planned = r->start;
    r->nextIndex = 1;
    r->inFlight = 1;
    r->requestsDone = planned == 1;
    g_mutex_unlock(&recordingLock);
    GError *threadError = NULL;
    if (r->clockFailure != NULL) {
        // A recording without a gap that observes no frame of its window requests no still after still 0.
        timerFailure = g_strdup(r->clockFailure);
        g_mutex_lock(&recordingLock);
        closeRequests(r, NULL);
        g_mutex_unlock(&recordingLock);
    } else if (planned > 1 && gap > 0) {
        r->requests = g_thread_try_new("soksak.capture.requests", requestStills, r, &threadError);
        if (r->requests == NULL) {
            timerFailure = g_strdup_printf("the timer of the still requests could not be made: %s", threadError->message);
            g_error_free(threadError);
            g_mutex_lock(&recordingLock);
            closeRequests(r, NULL);
            g_mutex_unlock(&recordingLock);
        }
    }
    GError *pushError = NULL;
    if (!g_thread_pool_push(r->workers, GUINT_TO_POINTER(1), &pushError)) {
        char *failure = g_strdup_printf("the worker of the still did not start: %s", pushError->message);
        g_error_free(pushError);
        g_mutex_lock(&recordingLock);
        r->inFlight--;
        r->rows[0].requested = r->start;
        r->rows[0].windows = g_array_new(FALSE, FALSE, sizeof(uint32_t));
        g_mutex_unlock(&recordingLock);
        settleStill(r, 0, STILL_FAILED, failure);
        g_free(failure);
    }

    g_mutex_lock(&recordingLock);
    const char *end = NULL;
    while (!r->firstSettled && (end = endOf(token)) == NULL) g_cond_wait(&recordingChanged, &recordingLock);
    char *ended = !r->firstSettled && end != NULL ? endedWait("the first still was not written", end) : NULL;
    forgetEnd(token);
    char *firstError = ended == NULL && r->rows[0].outcome != STILL_WRITTEN ? g_strdup(r->rows[0].error) : NULL;
    g_mutex_unlock(&recordingLock);
    if (ended == NULL && firstError == NULL && timerFailure == NULL) return true;
    char *failure = ended != NULL ? g_strdup(ended) : firstError != NULL ? g_strdup(firstError) : g_strdup(timerFailure);
    if (ended != NULL) setCaptureError(ended);
    else if (firstError == NULL) setCaptureError(timerFailure);
    finishRecording(r);
    g_free(ended);
    g_free(firstError);
    g_free(timerFailure);
    *error = startError(failure);
    return false;
}

int sp_capture_stop(double after, uint64_t token) {
    g_mutex_lock(&recordingLock);
    liveToken(token);
    recording *r = current;
    if (r == NULL) {
        appendError("capture is not running");
        forgetEnd(token);
        g_mutex_unlock(&recordingLock);
        sp_log_error("capture", "capture is not running");
        return 0;
    }
    g_mutex_unlock(&recordingLock);
    char *stopReason = after > 0 ? g_strdup_printf("after %.3f ms", after) : NULL;
    g_free(stopReason);
    if (after > 0) {
        // Waits until a still requested at or after after completed, the plan ended without one, or the recording ended.
        uint64_t afterTime = (uint64_t)(after * 1e6);
        bool reached = false, ended = false;
        char *waitEnded = NULL;
        g_mutex_lock(&recordingLock);
        r->stopAfter = afterTime;
        r->stopArmed = true;
        for (guint index = 0; index < r->planned; index++)
            reached = reached || (r->rows[index].completed != 0 && r->rows[index].requested >= afterTime);
        r->stopReached = reached;
        for (;;) {
            reached = r->stopReached;
            ended = r->requestsDone && r->outcomes == r->nextIndex && r->inFlight == 0;
            if (reached || ended) break;
            const char *end = endOf(token);
            if (end != NULL) {
                waitEnded = endedWait("no still was requested at the requested time", end);
                break;
            }
            g_cond_wait(&recordingChanged, &recordingLock);
        }
        uint64_t last = 0;
        for (guint index = 0; index < r->planned; index++) {
            if (r->rows[index].requested != 0) last = r->rows[index].requested;
        }
        g_mutex_unlock(&recordingLock);
        if (waitEnded != NULL) {
            setCaptureError(waitEnded);
            g_free(waitEnded);
        } else if (!reached && ended && !hasError()) {
            char *message = g_strdup_printf("the recording ended at %.3f ms, before the requested time %.3f ms", (double)last / 1e6, after);
            setCaptureError(message);
            g_free(message);
        }
    }
    g_mutex_lock(&recordingLock);
    forgetEnd(token);
    g_mutex_unlock(&recordingLock);
    return finishRecording(r);
}

int sp_capture_missed(void) {
    g_mutex_lock(&recordingLock);
    int missed = recordingMissed;
    g_mutex_unlock(&recordingLock);
    return missed;
}

int sp_capture_late(void) {
    g_mutex_lock(&recordingLock);
    int late = recordingLate;
    g_mutex_unlock(&recordingLock);
    return late;
}

double sp_capture_longest_gap(void) {
    g_mutex_lock(&recordingLock);
    double longest = recordingLongestGap;
    g_mutex_unlock(&recordingLock);
    return longest;
}

double sp_capture_clock(void) { return (double)sp_mono_ns() / 1e6; }
