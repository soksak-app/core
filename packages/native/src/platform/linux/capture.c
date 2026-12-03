// Stills of a window on Linux (capture.h): the image of a window and its transient windows that the X server holds in their
// Composite pixmaps, so a still of a window that other windows cover holds its own pixels (docs/spec/hosts.md#linux-state).
//
// A window that other windows cover keeps no pixels of the covered part on an X server without Composite redirection: the server
// draws each window into the screen and a covered part has no storage. A still therefore redirects each window that it takes into
// an offscreen pixmap with CompositeRedirectAutomatic, which keeps the window on the screen as before and gives every later drawing
// of the window its own storage, and the redirection stays for the life of the connection of the library (sp_window_server). A
// window that a still redirects for the first time held no pixels of its covered part, so the still makes GTK draw the whole window
// once more and waits for the end of that frame before it reads the pixmap.
#define _GNU_SOURCE
#include "capture.h"
#include "ui_queue.h"
#include "window_order.h"

#include <cairo.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <xcb/composite.h>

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
    bool stepDone;
    char *failure;
    // The window and its transient windows that GTK shows, with their X windows, in the order of the walk.
    GPtrArray *windows;
    GArray *numbers;
    // The frame clocks that the still waits for and the handlers it connected, which the cleanup step disconnects.
    GPtrArray *clocks;
    GArray *clockHandlers;
    GArray *unmapHandlers;
    int pendingPaints;
} stillRequest;

typedef void (*mainStep)(stillRequest *request);
typedef struct {
    mainStep step;
    stillRequest *request;
} queuedStep;

static void finishStep(stillRequest *request) {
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
    char *failure = request->failure != NULL ? strdup(request->failure) : NULL;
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

static uint32_t windowNumberOf(GtkWidget *window) {
    GdkWindow *native = gtk_widget_get_window(window);
    return native != NULL && GDK_IS_X11_WINDOW(native) ? (uint32_t)gdk_x11_window_get_xid(native) : 0;
}

// Adds the window and, recursively, the transient windows of it that GTK shows.
static void collectWindows(stillRequest *request, GtkWidget *window, GList *toplevels) {
    uint32_t number = windowNumberOf(window);
    if (!gtk_widget_get_mapped(window) || number == 0) return;
    g_ptr_array_add(request->windows, g_object_ref(window));
    g_array_append_val(request->numbers, number);
    for (GList *item = toplevels; item != NULL; item = item->next) {
        if (gtk_window_get_transient_for(item->data) == GTK_WINDOW(window)) collectWindows(request, item->data, toplevels);
    }
}

static void resolveStep(stillRequest *request) {
    char *failure = NULL;
    if (sp_window_server(&failure) == NULL || (failure = sp_window_server_composite()) != NULL) {
        request->failure = failure;
        finishStep(request);
        return;
    }
    GList *toplevels = gtk_window_list_toplevels();
    for (GList *item = toplevels; item != NULL; item = item->next) {
        if (request->windowNumber > 0 && windowNumberOf(item->data) == (uint32_t)request->windowNumber) {
            collectWindows(request, item->data, toplevels);
            break;
        }
    }
    g_list_free(toplevels);
    if (request->windows->len == 0) captureFailure(&request->failure, "window %ld is not on screen", request->windowNumber);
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
    if (request->pendingPaints > 0 || request->failure != NULL) return;
    // The frame ended on the side of GTK; the sync returns once the X server processed its drawing, so the pixmap read that the
    // still sends after this step reads that drawing.
    gdk_display_sync(gdk_display_get_default());
    finishStep(request);
}

static void unmapped(GtkWidget *window, gpointer data) {
    stillRequest *request = data;
    if (request->failure != NULL || request->pendingPaints == 0) return;
    captureFailure(&request->failure, "window %u was hidden before its still was drawn", windowNumberOf(window));
    finishStep(request);
}

// Makes GTK draw every window of the still in its next frame and finishes once the frame clock of each one ended that frame.
static void drawStep(stillRequest *request) {
    for (guint at = 0; at < request->windows->len; at++) {
        GtkWidget *window = g_ptr_array_index(request->windows, at);
        gulong unmap = g_signal_connect(window, "unmap", G_CALLBACK(unmapped), request);
        g_array_append_val(request->unmapHandlers, unmap);
        GdkWindow *native = gtk_widget_get_window(window);
        if (!gtk_widget_get_mapped(window) || native == NULL) {
            captureFailure(&request->failure, "window %u is not on screen", g_array_index(request->numbers, uint32_t, at));
            finishStep(request);
            return;
        }
        GdkFrameClock *clock = gdk_window_get_frame_clock(native);
        bool known = false;
        for (guint other = 0; other < request->clocks->len; other++) known = known || g_ptr_array_index(request->clocks, other) == clock;
        gdk_window_invalidate_rect(native, NULL, TRUE);
        if (known) continue;
        g_ptr_array_add(request->clocks, g_object_ref(clock));
        gulong handler = g_signal_connect(clock, "after-paint", G_CALLBACK(painted), request);
        g_array_append_val(request->clockHandlers, handler);
        request->pendingPaints++;
        gdk_frame_clock_request_phase(clock, GDK_FRAME_CLOCK_PHASE_PAINT);
    }
}

static void cleanupStep(stillRequest *request) {
    for (guint at = 0; at < request->clocks->len; at++) {
        gulong handler = g_array_index(request->clockHandlers, gulong, at);
        if (handler != 0) g_signal_handler_disconnect(g_ptr_array_index(request->clocks, at), handler);
    }
    for (guint at = 0; at < request->unmapHandlers->len; at++)
        g_signal_handler_disconnect(g_ptr_array_index(request->windows, at), g_array_index(request->unmapHandlers, gulong, at));
    g_ptr_array_unref(request->clocks);
    g_ptr_array_unref(request->windows);
    free(request->failure);
    request->failure = NULL;
    finishStep(request);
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

// Takes the images of the windows of request and draws them from the bottom to the top of their stacking order into one image of
// the rectangle that holds them, which it writes to path as PNG.
static bool composeStill(xcb_connection_t *connection, stillRequest *request, const char *path, char **error) {
    long windowNumber = request->windowNumber;
    xcb_generic_error_t *failure = NULL;
    xcb_query_tree_reply_t *own = xcb_query_tree_reply(connection,
        xcb_query_tree(connection, g_array_index(request->numbers, uint32_t, 0)), &failure);
    if (own == NULL) return xFailure(error, "QueryTree", windowNumber, failure);
    uint32_t root = own->root;
    free(own);
    xcb_query_tree_reply_t *tree = xcb_query_tree_reply(connection, xcb_query_tree(connection, root), &failure);
    if (tree == NULL) return xFailure(error, "QueryTree of the root window", windowNumber, failure);
    xcb_window_t *children = xcb_query_tree_children(tree);
    int length = xcb_query_tree_children_length(tree);
    guint count = request->numbers->len;
    windowImage *images = g_new0(windowImage, count);
    bool read = true;
    for (guint at = 0; at < count && read; at++) {
        images[at].window = g_array_index(request->numbers, uint32_t, at);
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
    bool written = false;
    if (read) {
        qsort(images, count, sizeof *images, byStacking);
        int left = images[0].x, top = images[0].y, right = left + images[0].width, bottom = top + images[0].height;
        for (guint at = 1; at < count; at++) {
            left = MIN(left, images[at].x);
            top = MIN(top, images[at].y);
            right = MAX(right, images[at].x + images[at].width);
            bottom = MAX(bottom, images[at].y + images[at].height);
        }
        int width = right - left, height = bottom - top, stride = cairo_format_stride_for_width(CAIRO_FORMAT_ARGB32, width);
        uint8_t *canvas = calloc((size_t)stride * (size_t)height, 1);
        if (canvas == NULL) {
            captureFailure(error, "no memory for the %dx%d still of window %ld", width, height, windowNumber);
        } else {
            for (guint at = 0; at < count; at++) {
                const uint8_t *source = xcb_get_image_data(images[at].image);
                for (int y = 0; y < images[at].height; y++) {
                    const uint8_t *from = source + (size_t)y * (size_t)images[at].width * 4;
                    uint8_t *to = canvas + (size_t)(images[at].y - top + y) * (size_t)stride + (size_t)(images[at].x - left) * 4;
                    for (int x = 0; x < images[at].width; x++, from += 4, to += 4) {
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
            cairo_surface_t *surface = cairo_image_surface_create_for_data(canvas, CAIRO_FORMAT_ARGB32, width, height, stride);
            cairo_status_t status = cairo_surface_write_to_png(surface, path);
            cairo_surface_destroy(surface);
            free(canvas);
            written = status == CAIRO_STATUS_SUCCESS ||
                captureFailure(error, "cannot write %s: %s", path, cairo_status_to_string(status));
        }
    }
    for (guint at = 0; at < count; at++) free(images[at].image);
    g_free(images);
    return written;
}

bool sp_capture_still(long windowNumber, const char *path, char **error) {
    if (error == NULL) {
        fprintf(stderr, "error: still capture: an error output is required\n");
        return false;
    }
    *error = NULL;
    if (path == NULL) return captureFailure(error, "still capture needs a path");
    // The still waits for steps on the main thread, so a call on the main thread would wait for itself.
    if (gettid() == getpid()) return captureFailure(error, "a still is taken off the main thread");
    stillRequest request = {
        .windowNumber = windowNumber,
        .windows = g_ptr_array_new_with_free_func(g_object_unref),
        .numbers = g_array_new(FALSE, FALSE, sizeof(uint32_t)),
        .clocks = g_ptr_array_new_with_free_func(g_object_unref),
        .clockHandlers = g_array_new(FALSE, FALSE, sizeof(gulong)),
        .unmapHandlers = g_array_new(FALSE, FALSE, sizeof(gulong)),
    };
    g_mutex_init(&request.lock);
    g_cond_init(&request.changed);
    runOnMain(&request, resolveStep);
    char *failure = stepFailure(&request);
    bool taken = failure == NULL;
    xcb_connection_t *connection = NULL;
    if (taken) connection = sp_window_server(&failure);
    taken = connection != NULL;
    bool fresh = false;
    for (guint at = 0; taken && at < request.numbers->len; at++)
        taken = redirect(connection, g_array_index(request.numbers, uint32_t, at), windowNumber, &fresh, &failure);
    if (taken && fresh) {
        runOnMain(&request, drawStep);
        failure = stepFailure(&request);
        taken = failure == NULL;
    }
    if (taken) taken = composeStill(connection, &request, path, &failure);
    runOnMain(&request, cleanupStep);
    g_array_unref(request.numbers);
    g_array_unref(request.clockHandlers);
    g_array_unref(request.unmapHandlers);
    g_mutex_clear(&request.lock);
    g_cond_clear(&request.changed);
    *error = failure;
    return taken;
}
