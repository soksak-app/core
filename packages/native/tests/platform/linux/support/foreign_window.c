#include "support/foreign_window.h"

#include <gdk/gdkx.h>

// Sets the foreign GdkWindow of the container as the window of the GtkWindow at its realize, as wry does.
static void realizeForeign(GtkWidget *widget, gpointer data) { gtk_widget_set_window(widget, g_object_ref(data)); }

void foreignContainer(GtkWindow *window, Window top, int x, int y, int width, int height) {
    Display *display = GDK_DISPLAY_XDISPLAY(gdk_display_get_default());
    Window container = XCreateSimpleWindow(display, top, x, y, width, height, 0, 0, 0);
    XMapWindow(display, container);
    GdkWindow *foreign = gdk_x11_window_foreign_new_for_display(gdk_display_get_default(), container);
    g_signal_connect_data(window, "realize", G_CALLBACK(realizeForeign), foreign, (GClosureNotify)g_object_unref, 0);
    GtkWidget *box = g_object_ref(gtk_bin_get_child(GTK_BIN(window)));
    gtk_container_remove(GTK_CONTAINER(window), box);
    gtk_widget_set_has_window(GTK_WIDGET(window), TRUE);
    gtk_widget_realize(GTK_WIDGET(window));
    gtk_container_add(GTK_CONTAINER(window), box);
    g_object_unref(box);
    gtk_widget_show_all(GTK_WIDGET(window));
    gtk_window_move(window, x, y);
    gdk_window_resize(gtk_widget_get_window(GTK_WIDGET(window)), width, height);
    GtkAllocation allocation = {0, 0, width, height};
    gtk_widget_size_allocate(GTK_WIDGET(window), &allocation);
    XSync(display, False);
}

void foreignContainerEnd(GtkWindow *window) { gdk_window_set_user_data(gtk_widget_get_window(GTK_WIDGET(window)), window); }
