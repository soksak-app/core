// The frames of an image region on Linux (docs/spec/native-surfaces.md#linux). A supplier hands each frame over as the descriptor
// of a memfd sealed against shrinking and growing; the view checks the descriptor and asks its window for a paint. In the copy mode
// the view maps the file read-only, copies its rows into a cairo image surface that the library owns and unmaps it; in the lease
// mode it keeps a duplicate of the descriptor and a read-only mapping of the file, and paints a cairo image surface over that
// mapping until a later frame replaces it. The paint runs in the paint phase of the frame clock of the window, so the frames of a
// region follow the frames of its window and no timer paces them.
//
// GTK paints the view on the main thread, the thread of every function of this file, and a paint reads the storage only while it
// runs, so a frame of the size of the shown frame is copied into the storage that the view shows, and the view keeps no second
// copy of the frame; only a blur, which the view shows while a dialog is open, keeps a blurred copy beside it.
#define _GNU_SOURCE
#include "image_frame_linux.h"

#include "application_log.h"

#include <errno.h>
#include <math.h>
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

// The file of a frame that the view presents in the lease mode: a duplicate of the descriptor of the supplier and the read-only
// mapping of the file, which the cairo image surface of the frame paints. The surface owns it and ends it when cairo destroys the
// surface.
typedef struct {
    int descriptor;
    void *pixels;
    size_t bytes;
    dev_t device;
    ino_t inode;
} heldFile;

static const cairo_user_data_key_t HELD_FILE;

static void endHeldFile(void *data) {
    heldFile *held = data;
    munmap(held->pixels, held->bytes);
    close(held->descriptor);
    g_free(held);
}

typedef struct {
    cairo_surface_t *image; // NULL before the first accepted frame
    heldFile *held;         // the file that image paints in the lease mode, NULL for a copy
    int width, height;
    double scale;
    double blur;               // the standard deviation of the blur in logical pixels, 0 without a blur
    cairo_surface_t *blurred;  // the blurred copy of image while blur is set, made at the first paint after a change
} frameView;

static const char *const FRAME_VIEW = "sp-image-frame-view";

static void dropBlurred(frameView *frames) {
    if (frames->blurred) cairo_surface_destroy(frames->blurred);
    frames->blurred = NULL;
}

// Replaces the image that the view shows; destroying the earlier image ends the hold of its file in the lease mode.
static void showImage(frameView *frames, cairo_surface_t *image, heldFile *held) {
    if (image != frames->image && frames->image) cairo_surface_destroy(frames->image);
    frames->image = image;
    frames->held = held;
    dropBlurred(frames);
}

static void frameViewFree(gpointer data) {
    frameView *frames = data;
    showImage(frames, NULL, NULL);
    g_free(frames);
}

// One pass of a box blur of radius pixels along a line of count pixels of 4 bytes at step bytes apart, from source into target;
// a pixel outside the line repeats the pixel at its end, so a uniform frame keeps its color at its edges.
static void boxLine(const uint8_t *source, uint8_t *target, int count, size_t step, int radius) {
    int width = 2 * radius + 1;
    for (int channel = 0; channel < 4; channel++) {
        const uint8_t *in = source + channel;
        uint8_t *out = target + channel;
        long sum = 0;
        for (int offset = -radius; offset <= radius; offset++) sum += in[(size_t)CLAMP(offset, 0, count - 1) * step];
        for (int index = 0; index < count; index++) {
            out[(size_t)index * step] = (uint8_t)((sum + width / 2) / width);
            sum += in[(size_t)MIN(index + radius + 1, count - 1) * step] - in[(size_t)MAX(index - radius, 0) * step];
        }
    }
}

// A copy of image blurred by three box blurs in each direction, whose sizes approximate a Gaussian blur of the standard deviation
// sigma in device pixels. The rows of a CAIRO_FORMAT_ARGB32 image hold premultiplied channels, so each channel is blurred alike.
// Returns NULL when cairo makes no image.
static cairo_surface_t *blurredCopy(cairo_surface_t *image, double sigma) {
    int width = cairo_image_surface_get_width(image), height = cairo_image_surface_get_height(image);
    cairo_surface_t *copy = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, width, height);
    cairo_surface_t *spare = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, width, height);
    if (cairo_surface_status(copy) != CAIRO_STATUS_SUCCESS || cairo_surface_status(spare) != CAIRO_STATUS_SUCCESS) {
        cairo_surface_destroy(copy);
        cairo_surface_destroy(spare);
        return NULL;
    }
    cairo_surface_flush(image);
    int stride = cairo_image_surface_get_stride(image);
    uint8_t *rows = cairo_image_surface_get_data(copy), *other = cairo_image_surface_get_data(spare);
    memcpy(rows, cairo_image_surface_get_data(image), (size_t)stride * height);
    // The box sizes of three passes whose variance is that of the Gaussian (Kovesi, Fast almost-Gaussian filtering).
    double ideal = sqrt(12 * sigma * sigma / 3 + 1);
    int lower = (int)floor(ideal);
    if (lower % 2 == 0) lower--;
    int count = (int)lround((12 * sigma * sigma - 3.0 * lower * lower - 12.0 * lower - 9) / (-4.0 * lower - 4));
    for (int pass = 0; pass < 3; pass++) {
        int radius = ((pass < count ? lower : lower + 2) - 1) / 2;
        if (radius <= 0) continue;
        for (int y = 0; y < height; y++) boxLine(rows + (size_t)y * stride, other + (size_t)y * stride, width, 4, radius);
        for (int x = 0; x < width; x++) boxLine(other + (size_t)x * 4, rows + (size_t)x * 4, height, (size_t)stride, radius);
    }
    cairo_surface_destroy(spare);
    cairo_surface_mark_dirty(copy);
    double scaleX, scaleY;
    cairo_surface_get_device_scale(image, &scaleX, &scaleY);
    cairo_surface_set_device_scale(copy, scaleX, scaleY);
    return copy;
}

static gboolean frameViewDraw(GtkWidget *widget, cairo_t *cr, gpointer data) {
    (void)widget;
    frameView *frames = data;
    if (!frames->image) return FALSE;
    cairo_surface_t *shown = frames->image;
    if (frames->blur > 0) {
        if (!frames->blurred) frames->blurred = blurredCopy(frames->image, frames->blur * frames->scale);
        if (!frames->blurred) {
            sp_log_error("image region", "cairo makes no image for the blur of the frame, so the frame shows without the blur");
        } else {
            shown = frames->blurred;
        }
    }
    cairo_set_source_surface(cr, shown, 0, 0);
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

// Checks the frame that descriptor holds in the order of the specification and answers NULL with the size of the file in *bytes
// and its identity in *file, or the reason of the refusal with its detail.
static const char *checkFrame(GtkWidget *view, int descriptor, int width, int height, double scale, off_t *bytes, struct stat *file,
    char **detail) {
    if (fstat(descriptor, file) != 0) {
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
    *bytes = (off_t)width * 4 * height;
    if (file->st_size != *bytes) {
        return refuse(detail, "size", "the memfd holds %lld bytes and a frame of %d × %d pixels %lld", (long long)file->st_size,
            width, height, (long long)*bytes);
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
    return NULL;
}

// Shows image, the accepted frame of width × height pixels at scale, and asks the window for its paint.
static void accept(GtkWidget *view, frameView *frames, cairo_surface_t *image, heldFile *held, int width, int height,
    double scale) {
    showImage(frames, image, held);
    frames->width = width;
    frames->height = height;
    frames->scale = scale;
    gtk_widget_queue_draw(view);
}

const char *sp_image_frame_present(GtkWidget *view, int descriptor, int width, int height, double scale, char **detail) {
    *detail = NULL;
    frameView *frames = g_object_get_data(G_OBJECT(view), FRAME_VIEW);
    off_t bytes;
    struct stat file;
    const char *reason = checkFrame(view, descriptor, width, height, scale, &bytes, &file, detail);
    if (reason) return reason;
    const uint8_t *pixels = mmap(NULL, (size_t)bytes, PROT_READ, MAP_SHARED, descriptor, 0);
    if (pixels == MAP_FAILED) {
        return refuse(detail, "presentFailed", "the memfd of %lld bytes is not mapped: %s", (long long)bytes, strerror(errno));
    }
    // The storage of a copy is reused for a frame of its size; the read-only mapping of a held file is never written.
    cairo_surface_t *image = frames->image;
    if (!image || frames->held || frames->width != width || frames->height != height) {
        image = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, width, height);
        if (cairo_surface_status(image) != CAIRO_STATUS_SUCCESS) {
            const char *failure = cairo_status_to_string(cairo_surface_status(image));
            cairo_surface_destroy(image);
            munmap((void *)pixels, (size_t)bytes);
            return refuse(detail, "presentFailed", "cairo creates no image of %d × %d pixels: %s", width, height, failure);
        }
    }
    cairo_surface_flush(image);
    uint8_t *rows = cairo_image_surface_get_data(image);
    int stride = cairo_image_surface_get_stride(image);
    for (int y = 0; y < height; y++) memcpy(rows + (size_t)y * stride, pixels + (size_t)y * width * 4, (size_t)width * 4);
    cairo_surface_mark_dirty(image);
    cairo_surface_set_device_scale(image, scale, scale);
    munmap((void *)pixels, (size_t)bytes);
    accept(view, frames, image, NULL, width, height, scale);
    return NULL;
}

const char *sp_image_frame_hold(GtkWidget *view, int descriptor, int width, int height, double scale, bool *ended,
    char **detail) {
    *detail = NULL;
    *ended = false;
    frameView *frames = g_object_get_data(G_OBJECT(view), FRAME_VIEW);
    off_t bytes;
    struct stat file;
    const char *reason = checkFrame(view, descriptor, width, height, scale, &bytes, &file, detail);
    if (reason) return reason;
    // The rows of a frame have no padding, so cairo paints them in place only when its stride for the width is width × 4 bytes.
    int stride = cairo_format_stride_for_width(CAIRO_FORMAT_ARGB32, width);
    if (stride != width * 4) {
        return refuse(detail, "presentFailed", "cairo paints rows of %d pixels with the stride %d and not %d bytes", width, stride,
            width * 4);
    }
    // The duplicate keeps the file open after the caller closes its descriptor.
    int duplicate = fcntl(descriptor, F_DUPFD_CLOEXEC, 0);
    if (duplicate < 0) {
        return refuse(detail, "presentFailed", "descriptor %d is not duplicated: %s", descriptor, strerror(errno));
    }
    void *pixels = mmap(NULL, (size_t)bytes, PROT_READ, MAP_SHARED, duplicate, 0);
    if (pixels == MAP_FAILED) {
        int error = errno;
        close(duplicate);
        return refuse(detail, "presentFailed", "the memfd of %lld bytes is not mapped: %s", (long long)bytes, strerror(error));
    }
    heldFile *held = g_new0(heldFile, 1);
    *held = (heldFile){duplicate, pixels, (size_t)bytes, file.st_dev, file.st_ino};
    // cairo reads the pixels of a source surface and does not write them, so the read-only mapping serves as its data.
    cairo_surface_t *image = cairo_image_surface_create_for_data(pixels, CAIRO_FORMAT_ARGB32, width, height, stride);
    cairo_status_t status = cairo_surface_status(image);
    if (status == CAIRO_STATUS_SUCCESS) status = cairo_surface_set_user_data(image, &HELD_FILE, held, endHeldFile);
    if (status != CAIRO_STATUS_SUCCESS) {
        cairo_surface_destroy(image);
        endHeldFile(held);
        return refuse(detail, "presentFailed", "cairo creates no image of %d × %d pixels over the memfd: %s", width, height,
            cairo_status_to_string(status));
    }
    cairo_surface_set_device_scale(image, scale, scale);
    // The hold of the earlier file ends when the new image replaces it, unless the supplier sent the held file again.
    *ended = frames->held && (frames->held->device != file.st_dev || frames->held->inode != file.st_ino);
    accept(view, frames, image, held, width, height, scale);
    return NULL;
}

bool sp_image_frame_drop(GtkWidget *view) {
    frameView *frames = g_object_get_data(G_OBJECT(view), FRAME_VIEW);
    bool held = frames->held != NULL;
    if (frames->image) gtk_widget_queue_draw(view);
    showImage(frames, NULL, NULL);
    return held;
}

void sp_image_frame_set_blur(GtkWidget *view, double sigma) {
    frameView *frames = g_object_get_data(G_OBJECT(view), FRAME_VIEW);
    if (frames->blur == sigma) return;
    frames->blur = sigma;
    dropBlurred(frames);
    gtk_widget_queue_draw(view);
}

double sp_image_frame_blur(GtkWidget *view) {
    frameView *frames = g_object_get_data(G_OBJECT(view), FRAME_VIEW);
    return frames->blur;
}

bool sp_image_frame_presented(GtkWidget *view, double *out) {
    frameView *frames = g_object_get_data(G_OBJECT(view), FRAME_VIEW);
    if (!frames->image) return false;
    out[0] = frames->width;
    out[1] = frames->height;
    out[2] = frames->scale;
    return true;
}
