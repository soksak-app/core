#define _GNU_SOURCE
#include "web_process_extension.h"
#include "application_log.h"
#include "observe_glib.h"

#include <dlfcn.h>
#include <string.h>
#include <webkit2/webkit2.h>

// The folder of the web process extension, web-process/ beside the library, or NULL when the registration failed; the failure
// then states the reason, which each collection request writes to the application log.
static char *extensionFolder;
static char *registrationFailure;
// The reason that the library records no process of its web views, or NULL while it records them.
static char *processFailure;

// The process id of the web process of each page, by the identifier of the page, which the extension reported. Only the thread of
// the default main context, which emits the signals of WebKit, reads and changes it.
static GHashTable *pageProcesses;

static gboolean messageReceived(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    WebKitUserMessage *message = count > 1 ? g_value_get_object(&values[1]) : NULL;
    const char *name = WEBKIT_IS_USER_MESSAGE(message) ? webkit_user_message_get_name(message) : NULL;
    bool created = name != NULL && strcmp(name, SP_WEB_PROCESS_IDENTITY) == 0;
    if (!created && (name == NULL || strcmp(name, SP_WEB_PROCESS_PAGE_ENDED) != 0)) return TRUE;
    GVariant *parameters = webkit_user_message_get_parameters(message);
    guint64 page = 0;
    guint32 process = 0;
    if (parameters != NULL && g_variant_is_of_type(parameters, G_VARIANT_TYPE("(tu)"))) g_variant_get(parameters, "(tu)", &page, &process);
    if (page == 0 || process == 0) {
        char *printed = parameters != NULL ? g_variant_print(parameters, TRUE) : g_strdup("(none)");
        char *text = g_strdup_printf("the web process extension reported no page and process id: the value %s", printed);
        sp_log_error("webview process", text);
        g_free(text);
        g_free(printed);
        return TRUE;
    }
    if (created) g_hash_table_insert(pageProcesses, g_memdup2(&page, sizeof page), GUINT_TO_POINTER(process));
    else if (GPOINTER_TO_UINT(g_hash_table_lookup(pageProcesses, &page)) == process) g_hash_table_remove(pageProcesses, &page);
    return TRUE;
}

// A web view has no web process after the end of its process until the extension of the process of its next page reports one.
static gboolean processTerminated(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    GObject *view = count > 0 ? g_value_get_object(&values[0]) : NULL;
    if (WEBKIT_IS_WEB_VIEW(view)) {
        guint64 page = webkit_web_view_get_page_id(WEBKIT_WEB_VIEW(view));
        g_hash_table_remove(pageProcesses, &page);
    }
    return TRUE;
}

static gboolean initializeExtensions(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    WebKitWebContext *context = count > 0 ? g_value_get_object(&values[0]) : NULL;
    if (!WEBKIT_IS_WEB_CONTEXT(context)) return TRUE;
    // The hooks on the web views are added at the first web process, after the application initialized GTK, and before a web
    // process creates a page and reports its process.
    if (pageProcesses == NULL) {
        pageProcesses = g_hash_table_new_full(g_int64_hash, g_int64_equal, g_free, NULL);
        if (!sp_observe_emission_hook("web_process_extension.process", SP_OBSERVE_COUNT, WEBKIT_TYPE_WEB_CONTEXT,
                "user-message-received", messageReceived, NULL) ||
            !sp_observe_emission_hook("web_process_extension.process_end", SP_OBSERVE_COUNT, WEBKIT_TYPE_WEB_VIEW,
                "web-process-terminated", processTerminated, NULL))
            processFailure = g_strdup("the web process extension has no hook on the web views: the event "
                                      "native.observe.failed states the reason");
    }
    webkit_web_context_set_web_extensions_directory(context, extensionFolder);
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

pid_t sp_webview_web_process(void *view) {
    if (!WEBKIT_IS_WEB_VIEW(view) || pageProcesses == NULL) return 0;
    guint64 page = webkit_web_view_get_page_id(view);
    return (pid_t)GPOINTER_TO_UINT(g_hash_table_lookup(pageProcesses, &page));
}

const char *sp_web_process_extension_failure(void) { return registrationFailure ? registrationFailure : processFailure; }
