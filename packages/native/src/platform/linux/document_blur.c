// The blur of a document region while a dialog is open (docs/spec/native-surfaces.md#document-regions). GTK 3 has no filter of a
// widget, so the region draws its web view into an image of its own, blurs the image and paints it: the radius is that of the CSS
// blur(3px) of the surface documents, a standard deviation of 3 CSS pixels, which the zoom of the page and the scale of the window
// make device pixels. Three box blurs of the width that W3C Filter Effects gives for a Gaussian blur make the blur.
#include "document_region_linux.h"

#include <math.h>
#include <stdint.h>
#include <string.h>

// One box blur of the rows (or the columns, with step and stride exchanged) of the premultiplied ARGB pixels of an image: each
// output pixel is the mean of the box of width pixels around it, and the box stops at the edges of the image.
static void boxBlur(uint8_t *pixels, int lines, int length, int step, int stride, int width, uint8_t *line) {
    int before = width / 2, after = width - before - 1;
    for (int index = 0; index < lines; index++) {
        uint8_t *start = pixels + (size_t)index * stride;
        for (int at = 0; at < length; at++) memcpy(line + at * 4, start + (size_t)at * step, 4);
        for (int channel = 0; channel < 4; channel++) {
            uint32_t sum = 0;
            int count = 0;
            for (int at = 0; at <= after && at < length; at++, count++) sum += line[at * 4 + channel];
            for (int at = 0; at < length; at++) {
                start[(size_t)at * step + channel] = (uint8_t)((sum + count / 2) / count);
                int enter = at + after + 1, leave = at - before;
                if (enter < length) {
                    sum += line[enter * 4 + channel];
                    count++;
                }
                if (leave >= 0) {
                    sum -= line[leave * 4 + channel];
                    count--;
                }
            }
        }
    }
}

static void blurImage(cairo_surface_t *image, double deviation) {
    cairo_surface_flush(image);
    int width = cairo_image_surface_get_width(image), height = cairo_image_surface_get_height(image);
    int stride = cairo_image_surface_get_stride(image);
    uint8_t *pixels = cairo_image_surface_get_data(image);
    int box = (int)floor(deviation * 3 * sqrt(2 * G_PI) / 4 + 0.5);
    if (box < 1 || width < 1 || height < 1) return;
    uint8_t *line = g_malloc((size_t)MAX(width, height) * 4);
    for (int pass = 0; pass < 3; pass++) {
        boxBlur(pixels, height, width, 4, stride, box, line);
        boxBlur(pixels, width, height, stride, 4, box, line);
    }
    g_free(line);
    cairo_surface_mark_dirty(image);
}

static gboolean drawBlurred(GtkWidget *widget, cairo_t *cr, gpointer data) {
    sp_document_region *region = data;
    if (!region->blurred) return FALSE;
    int scale = gtk_widget_get_scale_factor(widget);
    int width = gtk_widget_get_allocated_width(widget), height = gtk_widget_get_allocated_height(widget);
    cairo_surface_t *image = cairo_image_surface_create(CAIRO_FORMAT_ARGB32, width * scale, height * scale);
    cairo_surface_set_device_scale(image, scale, scale);
    cairo_t *drawing = cairo_create(image);
    GTK_WIDGET_GET_CLASS(widget)->draw(widget, drawing);
    cairo_destroy(drawing);
    blurImage(image, 3 * region->zoom * scale);
    cairo_set_source_surface(cr, image, 0, 0);
    cairo_paint(cr);
    cairo_surface_destroy(image);
    return TRUE;
}

void sp_document_blur_install(sp_document_region *region) {
    g_signal_connect(region->view, "draw", G_CALLBACK(drawBlurred), region);
}

void sp_document_blur_apply(sp_document_region *region) { gtk_widget_queue_draw(GTK_WIDGET(region->view)); }

void sp_document_background(void *document, bool enabled) {
    sp_document_region *region = sp_document_region_of(document, "the blur");
    if (!region) return;
    region->blurred = enabled;
    sp_document_blur_apply(region);
}
