// The frames of an image region on Linux (docs/spec/native-surfaces.md#linux). A supplier hands each frame over as the descriptor
// of a memfd sealed against shrinking and growing; the view checks the descriptor, maps it read-only, copies its rows into a cairo
// image surface that the library owns and asks its window for a paint. The paint runs in the paint phase of the frame clock of the
// window, so the frames of a region follow the frames of its window and no timer paces them.
//
// GTK paints the view on the main thread, the thread of every function of this file, and a paint reads the storage only while it
// runs, so a frame of the size of the shown frame is copied into the storage that the view shows, and the view keeps no second
// copy.
#define _GNU_SOURCE
#include "image_frame_linux.h"

#include <errno.h>
#include <stdarg.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

// The bgra8 format of the image envelope is the byte order B, G, R, A, which CAIRO_FORMAT_ARGB32, a 32-bit value in the native
// byte order with alpha in the high byte, holds only on a little-endian machine.
_Static_assert(__BYTE_ORDER__ == __ORDER_LITTLE_ENDIAN__, "the bgra8 frames of an image region are CAIRO_FORMAT_ARGB32 only on a "
                                                          "little-endian machine");

// The largest width and height of a cairo image surface.
#define FRAME_SIDE_LIMIT 32767

typedef struct {
    cairo_surface_t *image; // NULL before the first accepted frame
    int width, height;
    double scale;
} frameView;

static const char *const FRAME_VIEW = "sp-image-frame-view";

static void frameViewFree(gpointer data) {
    frameView *frames = data;
    if (frames->image) cairo_surface_destroy(frames->image);
    g_free(frames);
}

static gboolean frameViewDraw(GtkWidget *widget, cairo_t *cr, gpointer data) {
    (void)widget;
    frameView *frames = data;
    if (!frames->image) return FALSE;
    cairo_set_source_surface(cr, frames->image, 0, 0);
    cairo_paint(cr);
    return FALSE;
}

GtkWidget *sp_image_frame_view_new(void) {
    GtkWidget *view = gtk_drawing_area_new();
    frameView *frames = g_new0(frameView, 1);
    g_object_set_data_full(G_OBJECT(view), FRAME_VIEW, frames, frameViewFree);
    g_signal_connect(view, "draw", G_CALLBACK(frameViewDraw), frames);
    return view;
}

static const char *refuse(char **detail, const char *reason, const char *format, ...) G_GNUC_PRINTF(3, 4);
static const char *refuse(char **detail, const char *reason, const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    *detail = g_strdup_vprintf(format, arguments);
    va_end(arguments);
    return reason;
}

const char *sp_image_frame_present(GtkWidget *view, int descriptor, int width, int height, double scale, char **detail) {
    *detail = NULL;
    frameView *frames = g_object_get_data(G_OBJECT(view), FRAME_VIEW);
    struct stat file;
    if (fstat(descriptor, &file) != 0) {
        return refuse(detail, "notFound", "descriptor %d: %s", descriptor, strerror(errno));
    }
    // Only a memfd created with MFD_ALLOW_SEALING takes F_SEAL_SHRINK and F_SEAL_GROW, so the seals also show that the descriptor
    // is a memfd; F_GET_SEALS fails with EINVAL for a file that has no seals at all, such as a pipe or a file of a disk.
    int seals = fcntl(descriptor, F_GET_SEALS);
    if (seals < 0) {
        return refuse(detail, "unsupported", "descriptor %d is no sealed memfd: F_GET_SEALS: %s", descriptor, strerror(errno));
    }
    if ((seals & (F_SEAL_SHRINK | F_SEAL_GROW)) != (F_SEAL_SHRINK | F_SEAL_GROW)) {
        return refuse(detail, "unsupported", "descriptor %d carries the seals 0x%x without F_SEAL_SHRINK and F_SEAL_GROW", descriptor,
            (unsigned int)seals);
    }
    if (width <= 0 || height <= 0 || width > FRAME_SIDE_LIMIT || height > FRAME_SIDE_LIMIT) {
        return refuse(detail, "size", "a frame of %d × %d pixels is outside 1 to %d pixels on each side", width, height,
            FRAME_SIDE_LIMIT);
    }
    off_t bytes = (off_t)width * 4 * height;
    if (file.st_size != bytes) {
        return refuse(detail, "size", "the memfd holds %lld bytes and a frame of %d × %d pixels %lld", (long long)file.st_size, width,
            height, (long long)bytes);
    }
    GtkAllocation allocation;
    gtk_widget_get_allocation(view, &allocation);
    int factor = gtk_widget_get_scale_factor(view);
    if (width != allocation.width * factor || height != allocation.height * factor) {
        return refuse(detail, "size", "a frame of %d × %d pixels for the raster %d × %d of the region", width, height,
            allocation.width * factor, allocation.height * factor);
    }
    if (scale != factor) {
        return refuse(detail, "scale", "a frame of scale %g for the window scale %d", scale, factor);
    }
    const uint8_t *pixels = mmap(NULL, (size_t)bytes, PROT_READ, MAP_SHARED, descriptor, 0);
    if (pixels == MAP_FAILED) {
        return refuse(detail, "presentFailed", "the memfd of %lld bytes is not mapped: %s", (long long)bytes, strerror(errno));
    }
    cairo_surface_t *image = frames->image;
    if (!image || frames->width != width || frames->height != height) {
        image = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, width, height);
        if (cairo_surface_status(image) != CAIRO_STATUS_SUCCESS) {
            const char *reason = cairo_status_to_string(cairo_surface_status(image));
            cairo_surface_destroy(image);
            munmap((void *)pixels, (size_t)bytes);
            return refuse(detail, "presentFailed", "cairo creates no image of %d × %d pixels: %s", width, height, reason);
        }
    }
    cairo_surface_flush(image);
    uint8_t *rows = cairo_image_surface_get_data(image);
    int stride = cairo_image_surface_get_stride(image);
    for (int y = 0; y < height; y++) memcpy(rows + (size_t)y * stride, pixels + (size_t)y * width * 4, (size_t)width * 4);
    cairo_surface_mark_dirty(image);
    cairo_surface_set_device_scale(image, scale, scale);
    munmap((void *)pixels, (size_t)bytes);
    if (image != frames->image) {
        if (frames->image) cairo_surface_destroy(frames->image);
        frames->image = image;
    }
    frames->width = width;
    frames->height = height;
    frames->scale = scale;
    gtk_widget_queue_draw(view);
    return NULL;
}

bool sp_image_frame_presented(GtkWidget *view, double *out) {
    frameView *frames = g_object_get_data(G_OBJECT(view), FRAME_VIEW);
    if (!frames->image) return false;
    out[0] = frames->width;
    out[1] = frames->height;
    out[2] = frames->scale;
    return true;
}
