// The file drop of a window on GTK (file_drop_linux.h, docs/spec/hosts.md#linux-state).
//
// WebKitGTK registers the web view as a drag destination of GTK and handles each drag in the default handlers of the drag signals of
// the widget. The handlers of this file run before them: a handler of `drag-motion` or `drag-drop` that returns true ends the
// emission, and a handler of `drag-data-received` or `drag-leave` stops it, so WebKitGTK never sees a drag that this file takes.
// GTK gives the data of a drag only on request, so the first motion of a drag that offers `text/uri-list` asks for the list, and
// the answer decides whether the drag holds files; WebKitGTK receives the motions after an answer that holds another URI.
#include "file_drop_linux.h"

#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <webkit2/webkit2.h>

#include "application_log.h"
#include "observe_glib.h"

// The receiver of a web view, which the web view keeps until it is disposed.
typedef struct {
    sp_file_drop_event event;
    sp_file_drop_release release;
    void *context;
} dropReceiver;

// The state of one drag over the web view, kept on its GdkDragContext.
typedef enum { dragUnknown = 0, dragProbing, dragFiles, dragOther, dragDropping } dragState;

typedef struct {
    dragState state;
    bool dropRequested;
    int x;
    int y;
} dragRecord;

static const char *const receiverKey = "soksak-file-drop";
static const char *const dragKey = "soksak-file-drop-drag";

static GdkAtom uriList(void) { return gdk_atom_intern_static_string("text/uri-list"); }

static bool offersUris(GdkDragContext *context) {
    for (GList *target = gdk_drag_context_list_targets(context); target; target = target->next) {
        if (GDK_POINTER_TO_ATOM(target->data) == uriList()) return true;
    }
    return false;
}

static dragRecord *dragOf(GdkDragContext *context) {
    dragRecord *record = g_object_get_data(G_OBJECT(context), dragKey);
    if (!record) {
        record = g_new0(dragRecord, 1);
        g_object_set_data_full(G_OBJECT(context), dragKey, record, g_free);
    }
    return record;
}

// The file URIs of the list in their canonical form (file:///path), or NULL when the list is empty or holds a URI that names no
// local file. The caller frees the result with g_strfreev.
static char **fileUris(GtkSelectionData *data) {
    char **uris = gtk_selection_data_get_uris(data);
    if (!uris || !uris[0]) {
        g_strfreev(uris);
        return NULL;
    }
    for (char **uri = uris; *uri; uri++) {
        char *path = g_filename_from_uri(*uri, NULL, NULL);
        char *canonical = path ? g_filename_to_uri(path, NULL, NULL) : NULL;
        g_free(path);
        if (!canonical) {
            g_strfreev(uris);
            return NULL;
        }
        g_free(*uri);
        *uri = canonical;
    }
    return uris;
}

static void deliver(GtkWidget *webview, char **uris, int x, int y) {
    dropReceiver *receiver = g_object_get_data(G_OBJECT(webview), receiverKey);
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "urls");
    json_builder_begin_array(builder);
    for (char **uri = uris; *uri; uri++) json_builder_add_string_value(builder, *uri);
    json_builder_end_array(builder);
    json_builder_set_member_name(builder, "x");
    json_builder_add_int_value(builder, x);
    json_builder_set_member_name(builder, "y");
    json_builder_add_int_value(builder, y);
    json_builder_end_object(builder);
    JsonNode *root = json_builder_get_root(builder);
    char *json = json_to_string(root, FALSE);
    receiver->event(receiver->context, json);
    g_free(json);
    json_node_unref(root);
    g_object_unref(builder);
}

static gboolean dragMotion(GtkWidget *webview, GdkDragContext *context, int x, int y, guint time, gpointer data) {
    (void)x;
    (void)y;
    (void)data;
    if (!offersUris(context)) return FALSE;
    dragRecord *record = dragOf(context);
    switch (record->state) {
        case dragOther:
            return FALSE;
        case dragFiles:
            gdk_drag_status(context, GDK_ACTION_COPY, time);
            return TRUE;
        case dragUnknown:
            record->state = dragProbing;
            gtk_drag_get_data(webview, context, uriList(), time);
            return TRUE;
        case dragProbing:
        case dragDropping:
            gdk_drag_status(context, 0, time);
            return TRUE;
    }
    return FALSE;
}

static gboolean dragDrop(GtkWidget *webview, GdkDragContext *context, int x, int y, guint time, gpointer data) {
    (void)data;
    dragRecord *record = g_object_get_data(G_OBJECT(context), dragKey);
    if (!record || (record->state != dragFiles && record->state != dragProbing)) return FALSE;
    record->x = x;
    record->y = y;
    if (record->state == dragProbing) {
        // The answer of the first motion has not come yet; it decides the drop.
        record->dropRequested = true;
        return TRUE;
    }
    record->state = dragDropping;
    gtk_drag_get_data(webview, context, uriList(), time);
    return TRUE;
}

static void dragDataReceived(GtkWidget *webview, GdkDragContext *context, int x, int y, GtkSelectionData *selection, guint info,
    guint time, gpointer data) {
    (void)x;
    (void)y;
    (void)info;
    (void)data;
    dragRecord *record = g_object_get_data(G_OBJECT(context), dragKey);
    if (!record || (record->state != dragProbing && record->state != dragDropping)) return;
    g_signal_stop_emission_by_name(webview, "drag-data-received");
    char **uris = fileUris(selection);
    if (record->state == dragProbing && !record->dropRequested) {
        record->state = uris ? dragFiles : dragOther;
        gdk_drag_status(context, uris ? GDK_ACTION_COPY : 0, time);
        g_strfreev(uris);
        return;
    }
    if (!uris) {
        sp_log_error("file drop", "the drop was refused: the dragged list holds no file URI or a URI that names no local file");
        gtk_drag_finish(context, FALSE, FALSE, time);
        return;
    }
    record->state = dragFiles;
    deliver(webview, uris, record->x, record->y);
    g_strfreev(uris);
    gtk_drag_finish(context, TRUE, FALSE, time);
}

static void dragLeave(GtkWidget *webview, GdkDragContext *context, guint time, gpointer data) {
    (void)time;
    (void)data;
    dragRecord *record = g_object_get_data(G_OBJECT(context), dragKey);
    if (record && record->state != dragOther && record->state != dragUnknown)
        g_signal_stop_emission_by_name(webview, "drag-leave");
}

// The disposal of the web view ends its receiver; GObject destroys the handlers of the drag signals at the same disposal.
static void webviewDisposed(gpointer data, GObject *webview) {
    (void)webview;
    dropReceiver *receiver = data;
    if (receiver->release) receiver->release(receiver->context);
    g_free(receiver);
}

bool sp_window_file_drop(void *mainWebview, sp_file_drop_event event, sp_file_drop_release release, void *context) {
    if (!WEBKIT_IS_WEB_VIEW(mainWebview) || !event) {
        sp_log_error("file drop", "the main web view or the receiver is missing");
        return false;
    }
    GObject *webview = G_OBJECT(mainWebview);
    dropReceiver *receiver = g_object_get_data(webview, receiverKey);
    if (receiver) {
        sp_file_drop_release previous = receiver->release;
        void *previousContext = receiver->context;
        *receiver = (dropReceiver){event, release, context};
        if (previous) previous(previousContext);
        return true;
    }
    gulong motion = sp_observe_signal("file_drop.motion", SP_OBSERVE_COUNT, webview, "drag-motion", G_CALLBACK(dragMotion), NULL, 0);
    gulong drop = motion ? sp_observe_signal("file_drop.drop", SP_OBSERVE_RECORD, webview, "drag-drop", G_CALLBACK(dragDrop), NULL, 0)
                         : 0;
    gulong received = drop ? sp_observe_signal("file_drop.data", SP_OBSERVE_RECORD, webview, "drag-data-received",
                                 G_CALLBACK(dragDataReceived), NULL, 0)
                           : 0;
    gulong leave = received ? sp_observe_signal("file_drop.leave", SP_OBSERVE_RECORD, webview, "drag-leave", G_CALLBACK(dragLeave),
                                  NULL, 0)
                            : 0;
    if (!leave) {
        gulong handlers[] = {motion, drop, received};
        for (size_t index = 0; index < G_N_ELEMENTS(handlers); index++) {
            if (handlers[index]) g_signal_handler_disconnect(webview, handlers[index]);
        }
        return false;
    }
    receiver = g_new(dropReceiver, 1);
    *receiver = (dropReceiver){event, release, context};
    g_object_set_data(webview, receiverKey, receiver);
    g_object_weak_ref(webview, webviewDisposed, receiver);
    return true;
}
