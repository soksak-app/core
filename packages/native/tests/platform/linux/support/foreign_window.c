#include "support/foreign_window.h"

#include <gdk/gdkx.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>

#include "support/event_wait.h"

void foreignContainer(GtkWindow *window, Window top, int x, int y, int width, int height) {
    GdkDisplay *display = gdk_display_get_default();
    GdkWindow *parent = gdk_x11_window_foreign_new_for_display(display, top);
    if (parent == NULL) {
        fprintf(stderr, "FAIL: the X window 0x%lx of the container does not exist\n", top);
        exit(1);
    }
    gtk_window_set_default_size(window, width, height);
    gtk_window_move(window, x, y);
    gtk_widget_realize(GTK_WIDGET(window));
    GdkWindow *native = gtk_widget_get_window(GTK_WIDGET(window));
    // No window manager answers the frame synchronization of a window in another X window, as for GtkPlug.
    gdk_x11_window_set_frame_sync_enabled(native, FALSE);
    gdk_window_reparent(native, parent, x, y);
    g_object_unref(parent);
    gtk_widget_show_all(GTK_WIDGET(window));
    gtk_window_move(window, x, y);
    gdk_window_resize(native, width, height);
    GtkAllocation allocation = {0, 0, width, height};
    gtk_widget_size_allocate(GTK_WIDGET(window), &allocation);
    XSync(GDK_DISPLAY_XDISPLAY(display), False);
}

static void windowDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    *(bool *)data = true;
}
static bool isDestroyed(void *data) { return *(bool *)data; }

void foreignContainerEnd(GtkWindow *window) {
    bool destroyed = false;
    g_signal_connect(window, "destroy", G_CALLBACK(windowDestroyed), &destroyed);
    Display *display = GDK_DISPLAY_XDISPLAY(gtk_widget_get_display(GTK_WIDGET(window)));
    gtk_widget_destroy(GTK_WIDGET(window));
    XSync(display, False);
    eventWait("the destruction of the GtkWindow of the ended container", isDestroyed, &destroyed);
}
