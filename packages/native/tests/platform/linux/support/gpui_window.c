#include "support/gpui_window.h"

#include <X11/Xatom.h>
#include <gdk/gdkx.h>
#include <stdio.h>
#include <stdlib.h>

#include "composition_window.h"
#include "webview_geometry.h"

gpuiWindow gpuiWindowOpen(int x, int y, int width, int height) {
    gpuiWindow opened = {0};
    opened.client = XOpenDisplay(NULL);
    if (!opened.client) {
        fprintf(stderr, "FAIL: the GPUI stand-in opens no connection to the X server\n");
        exit(1);
    }
    opened.top = XCreateSimpleWindow(opened.client, DefaultRootWindow(opened.client), x, y, width, height, 0, 0, 0);
    XSetWindowAttributes keys = {.event_mask = KeyPressMask | KeyReleaseMask};
    opened.proxy = XCreateWindow(opened.client, opened.top, -1, -1, 1, 1, 0, 0, InputOnly, CopyFromParent, CWEventMask, &keys);
    unsigned long proxy = opened.proxy;
    XChangeProperty(opened.client, opened.top, XInternAtom(opened.client, "_GPUI_FOCUS_PROXY", False), XA_WINDOW, 32,
        PropModeReplace, (unsigned char *)&proxy, 1);
    XMapWindow(opened.client, opened.proxy);
    XMapWindow(opened.client, opened.top);
    XSync(opened.client, False);
    char *failure = NULL;
    opened.window = sp_composition_window_create(opened.top, opened.proxy, &failure);
    if (!opened.window) {
        fprintf(stderr, "FAIL: the composition window is not created: %s\n", failure ? failure : "(no reason)");
        exit(1);
    }
    XSync(GDK_DISPLAY_XDISPLAY(gdk_display_get_default()), False);
    return opened;
}

void gpuiWindowTakeView(gpuiWindow *window, GtkWindow *page, WebKitWebView *view, int x, int y, int width, int height) {
    GtkWidget *widget = g_object_ref(GTK_WIDGET(view));
    gtk_container_remove(GTK_CONTAINER(gtk_widget_get_parent(widget)), widget);
    const char *failure = NULL;
    if (!sp_composition_add_view(sp_window_native_view(window->window), view, &failure)) {
        fprintf(stderr, "FAIL: the composition takes no web view: %s\n", failure);
        exit(1);
    }
    g_object_unref(widget);
    sp_composition_view_frame(view, x, y, width, height);
    gtk_widget_show(widget);
    gtk_widget_destroy(GTK_WIDGET(page));
}

void gpuiWindowClose(gpuiWindow *window) {
    char *failure = NULL;
    // The close destroys the composition window and waits until the X server ran the requests of the destruction, so the
    // stand-in destroys the window that held it after the close.
    if (!sp_composition_window_close(window->window, &failure)) {
        fprintf(stderr, "FAIL: the composition window does not close: %s\n", failure ? failure : "(no reason)");
        exit(1);
    }
    XDestroyWindow(window->client, window->top);
    XCloseDisplay(window->client);
    *window = (gpuiWindow){0};
}
