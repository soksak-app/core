// The draw of a web view whose clip covers part of its height on Linux (webview_paint.h).
#include "webview_paint.h"

#include "application_log.h"

static const char *const installedKey = "soksak-webview-paint";

bool sp_webview_paint_mirrors_clip(void) {
    guint major = webkit_get_major_version(), minor = webkit_get_minor_version(), micro = webkit_get_micro_version();
    return major < 2 || (major == 2 && (minor < 54 || (minor == 54 && micro < 2)));
}

// Draws the web view into an image of the columns of the clip over the full height of the web view, whose rectangle the vertical
// flip of WebKit maps onto itself, and composites the image over what lies below inside the clip of cr.
static gboolean drawFullHeight(GtkWidget *widget, cairo_t *cr, gpointer data) {
    (void)data;
    GdkRectangle clip;
    if (!gdk_cairo_get_clip_rectangle(cr, &clip)) return FALSE;
    int height = gtk_widget_get_allocated_height(widget);
    if (clip.y <= 0 && clip.y + clip.height >= height) return FALSE;
    cairo_surface_t *image =
        gdk_window_create_similar_surface(gtk_widget_get_window(widget), CAIRO_CONTENT_COLOR_ALPHA, clip.width, height);
    if (cairo_surface_status(image) != CAIRO_STATUS_SUCCESS) {
        sp_log_error("webview paint", "cairo makes no image for the columns of the clip, so WebKit draws the clip itself");
        cairo_surface_destroy(image);
        return FALSE;
    }
    cairo_t *columns = cairo_create(image);
    cairo_translate(columns, -clip.x, 0);
    GTK_WIDGET_GET_CLASS(widget)->draw(widget, columns);
    cairo_destroy(columns);
    cairo_save(cr);
    cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
    cairo_set_source_surface(cr, image, clip.x, 0);
    cairo_paint(cr);
    cairo_restore(cr);
    cairo_surface_destroy(image);
    return TRUE;
}

void sp_webview_paint_install(WebKitWebView *view) {
    if (!sp_webview_paint_mirrors_clip() || g_object_get_data(G_OBJECT(view), installedKey)) return;
    g_object_set_data(G_OBJECT(view), installedKey, GINT_TO_POINTER(1));
    g_signal_connect(view, "draw", G_CALLBACK(drawFullHeight), NULL);
}
