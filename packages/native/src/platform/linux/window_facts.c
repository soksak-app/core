// The main web view of a window (window_facts.h, window_facts_linux.h).
#include "window_facts.h"
#include "window_facts_linux.h"

// The registration of a window: a weak pointer to its main web view, which GObject clears when the web view is finalized. The
// window owns the record, which removes the weak pointer when the window is finalized first.
typedef struct {
    WebKitWebView *main;
} mainRegistration;

static const char *const registrationKey = "soksak-main-webview";

static void endRegistration(gpointer data) {
    mainRegistration *registration = data;
    if (registration->main) g_object_remove_weak_pointer(G_OBJECT(registration->main), (gpointer *)&registration->main);
    g_free(registration);
}

bool sp_window_register_main(GtkWindow *window, WebKitWebView *main, const char **failure) {
    if (!GTK_IS_WINDOW(window) || !WEBKIT_IS_WEB_VIEW(main)
        || gtk_widget_get_toplevel(GTK_WIDGET(main)) != GTK_WIDGET(window)) {
        *failure = "the main web view to register is missing or belongs to another window";
        return false;
    }
    mainRegistration *registered = g_object_get_data(G_OBJECT(window), registrationKey);
    if (registered && registered->main) {
        if (registered->main == main) return true;
        *failure = "the window already has another main web view";
        return false;
    }
    mainRegistration *registration = g_new(mainRegistration, 1);
    registration->main = main;
    g_object_add_weak_pointer(G_OBJECT(main), (gpointer *)&registration->main);
    // Replacing the data ends a registration whose web view was finalized.
    g_object_set_data_full(G_OBJECT(window), registrationKey, registration, endRegistration);
    return true;
}

void *sp_window_main_webview(void *handle) {
    if (!GTK_IS_WINDOW(handle)) return NULL;
    mainRegistration *registration = g_object_get_data(G_OBJECT(handle), registrationKey);
    return registration ? registration->main : NULL;
}
