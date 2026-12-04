#include "support/foreign_window.h"

#include <gdk/gdkx.h>
#include <stdbool.h>

#include "support/event_wait.h"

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

static void windowDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    *(bool *)data = true;
}
static bool isDestroyed(void *data) { return *(bool *)data; }

void foreignContainerEnd(GtkWindow *window) {
    GdkWindow *foreign = gtk_widget_get_window(GTK_WIDGET(window));
    gdk_window_set_user_data(foreign, window);
    // wry destroys its web view before the container, so GDK destroys the X windows of the web view itself.
    gtk_widget_destroy(gtk_bin_get_child(GTK_BIN(window)));
    // GDK hears the DestroyNotify of the container only through the structure events of its own connection.
    gdk_window_set_events(foreign, gdk_window_get_events(foreign) | GDK_STRUCTURE_MASK);
    bool destroyed = false;
    g_signal_connect(window, "destroy", G_CALLBACK(windowDestroyed), &destroyed);
    Display *display = GDK_WINDOW_XDISPLAY(foreign);
    XDestroyWindow(display, GDK_WINDOW_XID(foreign));
    XSync(display, False);
    eventWait("the destruction of the GtkWindow of the ended container", isDestroyed, &destroyed);
}
