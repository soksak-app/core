// The diagnostic viewport marker of a document region (document_view.h, docs/spec/native-surfaces.md#document-regions). The
// marker is a draw handler of the web view of the region that runs after the web view drew its page, so the border stands above
// the page inside the allocation of the web view and follows its clip and its visibility, as a border of the layer of the view
// does on macOS.
#include "document_region_linux.h"

#include <stdlib.h>
#include <string.h>

#include "observe_glib.h"

// The width of the border in logical pixels and its color.
static const double markerWidth = 2;
static const uint8_t markerColor[3] = {0, 255, 255};

static gboolean drawMarker(GtkWidget *view, cairo_t *cairo, gpointer data) {
    (void)data;
    double width = gtk_widget_get_allocated_width(view), height = gtk_widget_get_allocated_height(view);
    cairo_save(cairo);
    cairo_set_source_rgb(cairo, markerColor[0] / 255.0, markerColor[1] / 255.0, markerColor[2] / 255.0);
    cairo_set_line_width(cairo, markerWidth);
    // A stroke is centered on its path, so the path lies half the width inside the bounds.
    cairo_rectangle(cairo, markerWidth / 2, markerWidth / 2, width - markerWidth, height - markerWidth);
    cairo_stroke(cairo);
    cairo_restore(cairo);
    return FALSE;
}

static bool markerError(char **error, const char *message) {
    *error = strdup(message);
    return false;
}

bool sp_document_viewport_marker(void *document, bool enabled, uint8_t *rgb3, double *borderWidth, char **error) {
    if (!error) return false;
    *error = NULL;
    if (!rgb3 || !borderWidth) return markerError(error, "viewport marker metadata outputs are required");
    memcpy(rgb3, markerColor, sizeof markerColor);
    *borderWidth = markerWidth;
    if (!document && !enabled) return true;
    if (!document) return markerError(error, "the document view is required to enable the viewport marker");
    sp_document_region *region = sp_document_region_of(document, "the viewport marker");
    if (!region) return markerError(error, "the document view is closed");
    if (!enabled) {
        if (region->viewportMarker == 0) return true;
        g_signal_handler_disconnect(region->view, region->viewportMarker);
        region->viewportMarker = 0;
        gtk_widget_queue_draw(GTK_WIDGET(region->view));
        return true;
    }
    if (region->viewportMarker != 0) return true;
    region->viewportMarker = sp_observe_signal("document_view.viewport_marker", SP_OBSERVE_COUNT, region->view, "draw",
        G_CALLBACK(drawMarker), NULL, G_CONNECT_AFTER);
    if (region->viewportMarker == 0) {
        return markerError(error, "the web view of the region takes no draw handler: the event native.observe.failed states the "
                                  "reason");
    }
    gtk_widget_queue_draw(GTK_WIDGET(region->view));
    return true;
}
