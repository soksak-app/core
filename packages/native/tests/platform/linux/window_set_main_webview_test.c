// The host registers the web view of the framework as the main web view of its window and reads it back
// (packages/native/src/platform/linux/window_facts_linux.h).
#include "host_api_webview.h"
#include "support/main_window.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static bool finalized;
static void webviewFinalized(gpointer data, GObject *object) {
    (void)data;
    (void)object;
    finalized = true;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);

    GtkWindow *empty = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_container_add(GTK_CONTAINER(empty), gtk_box_new(GTK_ORIENTATION_VERTICAL, 0));
    char *failure = nativeWindowSetMainWebview((uintptr_t)empty);
    check(failure && strcmp(failure, "the window holds no main web view in its widget tree") == 0,
          "a window without a web view registers nothing and names the cause");
    free(failure);
    check(main_sp_window_main_webview((uintptr_t)empty) == NULL, "a window without a registration has no main web view");

    mainWindow window = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    check(main_sp_window_main_webview((uintptr_t)window.window) == NULL,
          "the web view of a window is no main web view before its registration");
    failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    check(failure == NULL, "the web view of the framework is registered as the main web view of its window");
    free(failure);
    check(main_sp_window_main_webview((uintptr_t)window.window) == window.webview,
          "the registered main web view is the web view of the framework");
    failure = nativeWindowSetMainWebview((uintptr_t)window.window);
    check(failure == NULL && main_sp_window_main_webview((uintptr_t)window.window) == window.webview,
          "a second registration keeps the registered main web view");
    free(failure);

    // The web view leaves the window and ends; the registration ends with it.
    g_object_weak_ref(G_OBJECT(window.webview), webviewFinalized, NULL);
    gtk_widget_destroy(GTK_WIDGET(window.webview));
    check(finalized && main_sp_window_main_webview((uintptr_t)window.window) == NULL,
          "the registration ends when the main web view is finalized");

    mainWindowEnd();
    return failures ? 1 : 0;
}
