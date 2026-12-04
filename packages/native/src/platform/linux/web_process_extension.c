#define _GNU_SOURCE
#include "web_process_extension.h"
#include "application_log.h"
#include "observe_glib.h"

#include <dlfcn.h>
#include <webkit2/webkit2.h>

// The folder of the web process extension, web-process/ beside the library, or NULL when the registration failed; the failure
// then states the reason, which each collection request writes to the application log.
static char *extensionFolder;
static char *registrationFailure;

static gboolean initializeExtensions(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    WebKitWebContext *context = count > 0 ? g_value_get_object(&values[0]) : NULL;
    if (WEBKIT_IS_WEB_CONTEXT(context)) webkit_web_context_set_web_extensions_directory(context, extensionFolder);
    return TRUE;
}

// Runs when the dynamic loader loads the library, so the hook exists before a framework creates a web context and starts its
// first web process.
__attribute__((constructor)) static void registerExtension(void) {
    Dl_info library;
    if (!dladdr((void *)sp_webview_collect_garbage, &library) || !library.dli_fname) {
        registrationFailure = g_strdup("the web process extension has no folder: the dynamic loader names no file of the library");
        return;
    }
    char *directory = g_path_get_dirname(library.dli_fname);
    char *folder = g_build_filename(directory, "web-process", NULL);
    char *file = g_build_filename(folder, "libsoksak-linux-web-process.so", NULL);
    g_free(directory);
    if (!g_file_test(file, G_FILE_TEST_IS_REGULAR)) {
        registrationFailure = g_strdup_printf("the web process extension %s is not a regular file", file);
        g_free(file);
        g_free(folder);
        return;
    }
    g_free(file);
    if (!sp_observe_emission_hook("web_process_extension.initialize", SP_OBSERVE_COUNT, WEBKIT_TYPE_WEB_CONTEXT,
            "initialize-web-extensions", initializeExtensions, NULL)) {
        registrationFailure = g_strdup("the web process extension has no hook on the web contexts: the event native.observe.failed "
                                       "states the reason");
        g_free(folder);
        return;
    }
    extensionFolder = folder;
}

static void collected(GObject *source, GAsyncResult *result, gpointer data) {
    (void)data;
    GError *error = NULL;
    WebKitUserMessage *reply = webkit_web_view_send_message_to_page_finish(WEBKIT_WEB_VIEW(source), result, &error);
    if (!reply) {
        char *text = g_strdup_printf("the JavaScript garbage collection request failed: %s", error->message);
        sp_log_error("webview process", text);
        g_free(text);
        g_error_free(error);
        return;
    }
    g_object_unref(reply);
}

bool sp_webview_collect_garbage(void *view) {
    if (!WEBKIT_IS_WEB_VIEW(view)) {
        sp_log_error("webview process", "the JavaScript garbage collection request names no web view");
        return false;
    }
    if (registrationFailure) {
        sp_log_error("webview process", registrationFailure);
        return false;
    }
    webkit_web_view_send_message_to_page(
        view, webkit_user_message_new(SP_WEB_PROCESS_COLLECT_GARBAGE, NULL), NULL, collected, NULL);
    return true;
}
