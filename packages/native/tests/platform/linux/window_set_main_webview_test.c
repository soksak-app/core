// The host registers the web view of the framework as the main web view of its window, found in the window or named by the host,
// and reads it back (packages/native/src/platform/linux/window_facts_linux.h).
#include "host_api_webview.h"
#include "window_facts_linux.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int failures;
static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// GObject frees the data of an object in its finalization, and clears weak pointers and calls weak reference notifies in its
// dispose, which the destruction of a widget runs while references remain, so the free of the mark tells that no reference keeps
// the web view.
static bool finalized;
static void webviewFinalized(gpointer data) { *(bool *)data = true; }
static bool isFinalized(void *data) { return *(bool *)data; }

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

    // A host whose framework gives the web view names it. The web view of another window and a missing web view are refused with
    // that cause, and the window keeps no registration.
    mainWindow named = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    const char *foreign = "the main web view to register is missing or belongs to another window";
    failure = main_sp_window_register_main_webview((uintptr_t)named.window, window.webview);
    check(failure && strcmp(failure, foreign) == 0, "the web view of another window is refused with its cause");
    free(failure);
    failure = main_sp_window_register_main_webview((uintptr_t)named.window, NULL);
    check(failure && strcmp(failure, foreign) == 0, "a missing web view is refused with its cause");
    free(failure);
    check(main_sp_window_main_webview((uintptr_t)named.window) == NULL, "a refused registration registers nothing");
    failure = main_sp_window_register_main_webview((uintptr_t)named.window, named.webview);
    check(failure == NULL && main_sp_window_main_webview((uintptr_t)named.window) == named.webview,
          "the named web view of the window is registered as its main web view");
    free(failure);
    failure = main_sp_window_register_main_webview((uintptr_t)named.window, named.webview);
    check(failure == NULL && main_sp_window_main_webview((uintptr_t)named.window) == named.webview,
          "a second registration of the named web view keeps the registered main web view");
    free(failure);

    // A step of the registration that fails leaves no registration, so a second call runs the steps again and names the same
    // cause. The drawing watch fails when the user content manager of the web view has its script message handler already.
    mainWindow refused = mainWindowCreate(0, 0, 320, 240, "<!doctype html><html><body></body></html>");
    WebKitUserContentManager *manager = webkit_web_view_get_user_content_manager(refused.webview);
    if (!webkit_user_content_manager_register_script_message_handler(manager, "surfaceDrawn")) {
        fprintf(stderr, "FAIL: the check registers no script message handler surfaceDrawn\n");
        return 1;
    }
    const char *taken = "the user content manager of the main page already has a handler surfaceDrawn";
    failure = main_sp_window_register_main_webview((uintptr_t)refused.window, refused.webview);
    check(failure && strcmp(failure, taken) == 0, "a failed step of the registration names its cause");
    free(failure);
    check(main_sp_window_main_webview((uintptr_t)refused.window) == NULL, "a failed step of the registration registers nothing");
    failure = main_sp_window_register_main_webview((uintptr_t)refused.window, refused.webview);
    check(failure && strcmp(failure, taken) == 0, "a second registration after a failed step runs the steps and names the cause");
    free(failure);
    check(main_sp_window_main_webview((uintptr_t)refused.window) == NULL,
          "a second registration after a failed step registers nothing");
    webkit_user_content_manager_unregister_script_message_handler(manager, "surfaceDrawn");
    failure = main_sp_window_register_main_webview((uintptr_t)refused.window, refused.webview);
    check(failure == NULL && main_sp_window_main_webview((uintptr_t)refused.window) == refused.webview,
          "a registration whose steps pass registers the web view");
    free(failure);

    // The web view leaves the window and ends. The destruction runs the dispose of the web view, which ends the registration at
    // once; WebKit releases its last references in later turns of the main context, and the web view is then finalized.
    g_object_set_data_full(G_OBJECT(window.webview), "finalization", &finalized, webviewFinalized);
    gtk_widget_destroy(GTK_WIDGET(window.webview));
    check(main_sp_window_main_webview((uintptr_t)window.window) == NULL,
          "the registration ends when the main web view is disposed");
    eventWait("the finalization of the main web view", isFinalized, &finalized);
    check(finalized, "the destroyed main web view is finalized");

    mainWindowEnd();
    return failures ? 1 : 0;
}
