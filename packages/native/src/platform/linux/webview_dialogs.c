// The dialogs of the pages of a window on Linux (webview_dialogs.h). WebKitGTK asks for a file chooser with the signal
// run-file-chooser of the web view and for the destination of a download with the signal decide-destination of the download, which
// the signal download-started of the web context gives. A handler that returns TRUE takes the request and may answer it later:
// webkit_file_chooser_request_select_files or webkit_file_chooser_request_cancel answers a file chooser, and since WebKitGTK 2.40
// a download waits for webkit_download_set_destination or webkit_download_cancel.
#include "webview_dialogs.h"
#include "application_log.h"
#include "observe_glib.h"

#include <json-glib/json-glib.h>
#include <string.h>

// A request of a held window that waits for its answer, or a download whose answer waits for its end.
typedef struct {
    uint64_t number;
    void *hold;
    // An open: the request of the file chooser.
    WebKitFileChooserRequest *chooser;
    // A download, and after its answer the end of the answer.
    WebKitDownload *download;
    sp_dialog_answered answered;
    void *answeredContext;
} dialogRequest;

// The hold of a window. The window keeps it as data, and it keeps a reference to the window, so the address that the host holds
// stays valid after the window was destroyed, until sp_window_release_dialogs ends the hold; the requests keep its address only.
typedef struct {
    GtkWindow *window;
    sp_dialog_requested requested;
    void *context;
} dialogHold;

static const char *const holdKey = "soksak-dialog-hold";
static const char *const routedKey = "soksak-dialog-route";
// The source of the deliveries of the file chooser route and of the download route in the native entrance.
static const char *const chooserSource = "webview.file_chooser";
static const char *const downloadSource = "webview.download";

static uint64_t lastRequest;
// The requests by number, while they wait for an answer or, for a download, for its end.
static GHashTable *waiting;
static char *downloadFolder;

static dialogHold *holdOf(GtkWidget *widget) {
    GtkWidget *top = widget ? gtk_widget_get_toplevel(widget) : NULL;
    return GTK_IS_WINDOW(top) ? g_object_get_data(G_OBJECT(top), holdKey) : NULL;
}

static void freeRequest(dialogRequest *request) {
    if (request->chooser) g_object_unref(request->chooser);
    if (request->download) g_object_unref(request->download);
    g_free(request);
}

// Gives the request to the hold: it waits under its number until it is answered. The JSON holds every field of a request, null
// or false where the kind has none.
static void ask(dialogHold *hold, dialogRequest *request, const char *kind, const char *suggestedName, bool multiple,
    const char *url) {
    if (!waiting) waiting = g_hash_table_new(g_int64_hash, g_int64_equal);
    request->number = ++lastRequest;
    request->hold = hold;
    g_hash_table_insert(waiting, &request->number, request);
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "kind");
    json_builder_add_string_value(builder, kind);
    json_builder_set_member_name(builder, "suggestedName");
    if (suggestedName) json_builder_add_string_value(builder, suggestedName);
    else json_builder_add_null_value(builder);
    json_builder_set_member_name(builder, "directory");
    json_builder_add_null_value(builder);
    json_builder_set_member_name(builder, "multiple");
    json_builder_add_boolean_value(builder, multiple);
    // WebKitFileChooserRequest tells only whether the input takes several files and which types it accepts; WebKitGTK gives no
    // choice of folders to the request, so an open takes files.
    json_builder_set_member_name(builder, "directories");
    json_builder_add_boolean_value(builder, false);
    json_builder_set_member_name(builder, "url");
    if (url) json_builder_add_string_value(builder, url);
    else json_builder_add_null_value(builder);
    json_builder_end_object(builder);
    JsonNode *root = json_builder_get_root(builder);
    char *json = json_to_string(root, false);
    json_node_unref(root);
    g_object_unref(builder);
    hold->requested(hold->context, request->number, json);
    g_free(json);
}

// Answers request as cancelled: an open receives no file, and a download is cancelled before it starts.
static void cancel(dialogRequest *request) {
    if (request->chooser) webkit_file_chooser_request_cancel(request->chooser);
    if (request->download) webkit_download_cancel(request->download);
}

static gboolean chooserRequested(WebKitWebView *view, WebKitFileChooserRequest *chooser, gpointer data) {
    (void)data;
    dialogHold *hold = holdOf(GTK_WIDGET(view));
    // default: without a hold the next handler of the signal, or the file chooser dialog of WebKitGTK, takes the request.
    if (!hold) return FALSE;
    dialogRequest *request = g_new0(dialogRequest, 1);
    request->chooser = g_object_ref(chooser);
    ask(hold, request, "open", NULL, webkit_file_chooser_request_get_select_multiple(chooser), NULL);
    return TRUE;
}

// A name in folder that no file takes: name, then name 2, name 3 and on, before the extension. The extension starts at the last
// dot that is not the first character of the name.
static char *freePath(const char *folder, const char *name) {
    char *path = g_build_filename(folder, name, NULL);
    const char *dot = strrchr(name, '.');
    size_t stem = dot && dot != name ? (size_t)(dot - name) : strlen(name);
    for (unsigned count = 2; g_file_test(path, G_FILE_TEST_EXISTS); count++) {
        g_free(path);
        char *numbered = g_strdup_printf("%.*s %u%s", (int)stem, name, count, name + stem);
        path = g_build_filename(folder, numbered, NULL);
        g_free(numbered);
    }
    return path;
}

static dialogRequest *requestOfDownload(WebKitDownload *download) {
    if (!waiting) return NULL;
    GHashTableIter iterator;
    gpointer value;
    g_hash_table_iter_init(&iterator, waiting);
    while (g_hash_table_iter_next(&iterator, NULL, &value)) {
        dialogRequest *request = value;
        if (request->download == download) return request;
    }
    return NULL;
}

// Ends the answer of the download: the request waits no more, and its answer receives error, NULL when the file was written.
static void downloadEnded(WebKitDownload *download, const char *error) {
    dialogRequest *request = requestOfDownload(download);
    if (!request || !request->answered) return;
    g_hash_table_remove(waiting, &request->number);
    request->answered(request->answeredContext, error);
    freeRequest(request);
}

static gboolean destinationDecided(WebKitDownload *download, const char *name, gpointer data) {
    (void)data;
    dialogHold *hold = holdOf(GTK_WIDGET(webkit_download_get_web_view(download)));
    if (hold) {
        dialogRequest *request = g_new0(dialogRequest, 1);
        request->download = g_object_ref(download);
        WebKitURIRequest *source = webkit_download_get_request(download);
        ask(hold, request, "download", name ? name : "", false, source ? webkit_uri_request_get_uri(source) : NULL);
        return TRUE;
    }
    // The handlers of the framework ran before this one and placed nothing, so the download goes into the download folder.
    const char *folder = downloadFolder ? downloadFolder : g_get_user_special_dir(G_USER_DIRECTORY_DOWNLOAD);
    if (!folder) {
        sp_log_error("download", "the user has no folder of downloads, so the download is cancelled");
        webkit_download_cancel(download);
        return TRUE;
    }
    char *path = freePath(folder, name && *name ? name : "Unknown");
    webkit_download_set_destination(download, path);
    g_free(path);
    return TRUE;
}

static void downloadFailed(WebKitDownload *download, GError *error, gpointer data) {
    (void)data;
    downloadEnded(download, error && error->message ? error->message : "the download failed");
}

// WebKitGTK emits finished also after failed, whose end took the request already.
static void downloadFinished(WebKitDownload *download, gpointer data) {
    (void)data;
    downloadEnded(download, NULL);
}

// Routes a download of a routed web view. The handlers that the framework connected to decide-destination in its own handler of
// download-started are connected before this handler, which runs after every handler of download-started.
static void downloadStarted(WebKitWebContext *context, WebKitDownload *download, gpointer data) {
    (void)context;
    (void)data;
    WebKitWebView *view = webkit_download_get_web_view(download);
    if (!view || !g_object_get_data(G_OBJECT(view), routedKey)) return;
    if (g_signal_has_handler_pending(download, g_signal_lookup("decide-destination", WEBKIT_TYPE_DOWNLOAD), 0, TRUE)) {
        sp_log_error("download", "the framework decides the destination of the download before the route, so a hold of the "
                                 "dialogs does not take it");
    }
    sp_observe_signal(downloadSource, SP_OBSERVE_RECORD, download, "decide-destination", G_CALLBACK(destinationDecided), NULL, 0);
    sp_observe_signal(downloadSource, SP_OBSERVE_RECORD, download, "failed", G_CALLBACK(downloadFailed), NULL, 0);
    sp_observe_signal(downloadSource, SP_OBSERVE_RECORD, download, "finished", G_CALLBACK(downloadFinished), NULL, 0);
}

void sp_webview_route_dialogs(WebKitWebView *view) {
    if (!WEBKIT_IS_WEB_VIEW(view) || g_object_get_data(G_OBJECT(view), routedKey)) return;
    g_object_set_data(G_OBJECT(view), routedKey, GINT_TO_POINTER(1));
    if (g_signal_has_handler_pending(view, g_signal_lookup("run-file-chooser", WEBKIT_TYPE_WEB_VIEW), 0, TRUE)) {
        sp_log_error("file chooser", "the framework takes the file chooser of the web view before the route, so a hold of the "
                                     "dialogs does not take it");
    }
    sp_observe_signal(chooserSource, SP_OBSERVE_RECORD, view, "run-file-chooser", G_CALLBACK(chooserRequested), NULL, 0);
    // The web views of a web context share its downloads, so the context is routed once.
    WebKitWebContext *context = webkit_web_view_get_context(view);
    if (context && !g_object_get_data(G_OBJECT(context), routedKey)) {
        g_object_set_data(G_OBJECT(context), routedKey, GINT_TO_POINTER(1));
        sp_observe_signal(downloadSource, SP_OBSERVE_RECORD, context, "download-started", G_CALLBACK(downloadStarted), NULL,
            G_CONNECT_AFTER);
    }
}

void *sp_window_hold_dialogs(GtkWindow *window, sp_dialog_requested requested, void *context) {
    if (!GTK_IS_WINDOW(window) || !requested || g_object_get_data(G_OBJECT(window), holdKey)) return NULL;
    // The host owns the new hold until sp_window_release_dialogs.
    dialogHold *hold = g_new0(dialogHold, 1);
    hold->window = g_object_ref(window);
    hold->requested = requested;
    hold->context = context;
    g_object_set_data(G_OBJECT(window), holdKey, hold);
    return hold;
}

void sp_window_release_dialogs(void *handle) {
    dialogHold *hold = handle;
    if (!hold) return;
    if (g_object_get_data(G_OBJECT(hold->window), holdKey) == hold) g_object_set_data(G_OBJECT(hold->window), holdKey, NULL);
    if (waiting) {
        GHashTableIter iterator;
        gpointer value;
        GPtrArray *ended = g_ptr_array_new();
        g_hash_table_iter_init(&iterator, waiting);
        while (g_hash_table_iter_next(&iterator, NULL, &value)) {
            dialogRequest *request = value;
            // A download that was answered goes on to its end.
            if (request->hold != hold || request->answered) continue;
            g_hash_table_iter_remove(&iterator);
            g_ptr_array_add(ended, request);
        }
        // The cancel of a download emits its signals at once, so the requests leave the table before they are cancelled.
        for (guint index = 0; index < ended->len; index++) {
            dialogRequest *request = g_ptr_array_index(ended, index);
            cancel(request);
            freeRequest(request);
        }
        g_ptr_array_free(ended, TRUE);
    }
    g_object_unref(hold->window);
    g_free(hold);
}

void sp_dialog_answer(uint64_t number, const char *const *paths, size_t count, bool cancelled, sp_dialog_answered answered,
    void *context) {
    dialogRequest *request = waiting ? g_hash_table_lookup(waiting, &number) : NULL;
    // A request that waits no more was cancelled or answered, so its cancel changes nothing.
    if (cancelled && !request) {
        answered(context, NULL);
        return;
    }
    if (!request || request->answered) {
        char *error = g_strdup_printf("no request %llu waits", (unsigned long long)number);
        answered(context, error);
        g_free(error);
        return;
    }
    if (cancelled) {
        g_hash_table_remove(waiting, &number);
        cancel(request);
        freeRequest(request);
        answered(context, NULL);
        return;
    }
    if (request->chooser) {
        g_hash_table_remove(waiting, &number);
        const char **files = g_new0(const char *, count + 1);
        for (size_t index = 0; index < count; index++) files[index] = paths[index];
        webkit_file_chooser_request_select_files(request->chooser, files);
        g_free(files);
        freeRequest(request);
        answered(context, NULL);
        return;
    }
    if (count != 1) {
        answered(context, "a download takes one path");
        return;
    }
    // The host checked that the answer replaces an existing file only when it was asked to, so the download may replace one.
    webkit_download_set_allow_overwrite(request->download, TRUE);
    request->answered = answered;
    request->answeredContext = context;
    webkit_download_set_destination(request->download, paths[0]);
}

void sp_dialogs_set_download_folder(const char *folder) {
    g_free(downloadFolder);
    downloadFolder = g_strdup(folder);
}
