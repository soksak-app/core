#include "clipboard.h"

#include <X11/Xlib.h>
#include <gdk-pixbuf/gdk-pixbuf.h>
#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "application_log.h"

// GTK owns each GtkClipboard for the life of its display, so a handle is the GtkClipboard itself and closing it releases nothing.
// A read first asks the X server for the owner of the selection: GTK reports a selection without an owner and an owner that
// answers no data both as NULL, and only the first one is absent. Each result is a copy from malloc of the text of json-glib,
// which the caller frees with free.
//
// An X selection ends with its owner, so a written text is marked storable (gtk_clipboard_set_can_store) and sp_clipboard_store
// hands it to the clipboard manager of the display at the quit (gtk_clipboard_store), which keeps it after the process ended.

// The clipboards that the library wrote a text to, which sp_clipboard_store stores. GTK keeps each GtkClipboard for the life of
// its display, so the list holds no reference.
static GSList *written;

static char *reply(JsonBuilder *builder) {
    json_builder_end_object(builder);
    JsonNode *root = json_builder_get_root(builder);
    char *json = json_to_string(root, FALSE);
    json_node_unref(root);
    g_object_unref(builder);
    char *text = strdup(json);
    g_free(json);
    if (!text) {
        fprintf(stderr, "error: clipboard: no memory for a result\n");
        abort();
    }
    return text;
}

static JsonBuilder *started(const char *status, const char *type) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "status");
    json_builder_add_string_value(builder, status);
    if (type) {
        json_builder_set_member_name(builder, "type");
        json_builder_add_string_value(builder, type);
    }
    return builder;
}

static char *errorResult(const char *reason) {
    sp_log_error("clipboard", reason);
    JsonBuilder *builder = started("error", NULL);
    json_builder_set_member_name(builder, "error");
    json_builder_add_string_value(builder, reason);
    return reply(builder);
}

void *sp_clipboard_open(const char *name) {
    GdkDisplay *display = gdk_display_get_default();
    if (!display) {
        sp_log_error("clipboard", "no GDK display is open");
        return NULL;
    }
    if (name && !*name) {
        sp_log_error("clipboard", "the clipboard name is empty");
        return NULL;
    }
    return gtk_clipboard_get_for_display(display, name ? gdk_atom_intern(name, FALSE) : GDK_SELECTION_CLIPBOARD);
}

void sp_clipboard_close(void *clipboard) { (void)clipboard; }

typedef enum { ownerAbsent, ownerTargets, ownerFailed } ownerAnswer;

// Reads the targets that the owner of the selection offers, which the caller frees with g_free.
static ownerAnswer readTargets(GtkClipboard *clipboard, GdkAtom **targets, gint *count) {
    GdkDisplay *display = gtk_clipboard_get_display(clipboard);
    Atom selection = gdk_x11_atom_to_xatom_for_display(display, gtk_clipboard_get_selection(clipboard));
    if (XGetSelectionOwner(gdk_x11_display_get_xdisplay(display), selection) == None) return ownerAbsent;
    return gtk_clipboard_wait_for_targets(clipboard, targets, count) ? ownerTargets : ownerFailed;
}

static bool hasTarget(const GdkAtom *targets, gint count, const char *name) {
    GdkAtom target = gdk_atom_intern_static_string(name);
    for (gint index = 0; index < count; index++) {
        if (targets[index] == target) return true;
    }
    return false;
}

char *sp_clipboard_read_text(void *handle) {
    GtkClipboard *clipboard = handle;
    if (!clipboard) return errorResult("invalid clipboard");
    GdkAtom *targets = NULL;
    gint count = 0;
    ownerAnswer answer = readTargets(clipboard, &targets, &count);
    if (answer == ownerFailed) return errorResult("the owner of the clipboard gave no targets");
    bool offered = answer == ownerTargets && gtk_targets_include_text(targets, count);
    g_free(targets);
    if (!offered) return reply(started("absent", "text"));
    char *text = gtk_clipboard_wait_for_text(clipboard);
    if (!text) return errorResult("the owner of the clipboard gave no text");
    JsonBuilder *builder = started("ok", "text");
    json_builder_set_member_name(builder, "text");
    json_builder_add_string_value(builder, text);
    g_free(text);
    return reply(builder);
}

// The owner side of a written text: GTK asks for the text in the target that a requestor names.
static void giveText(GtkClipboard *clipboard, GtkSelectionData *data, guint info, gpointer text) {
    (void)clipboard;
    (void)info;
    if (!gtk_selection_data_set_text(data, text, -1)) {
        char *target = gdk_atom_name(gtk_selection_data_get_target(data));
        char *reason = g_strdup_printf("the written text cannot be given as the target %s", target);
        sp_log_error("clipboard", reason);
        g_free(reason);
        g_free(target);
    }
}

static void releaseText(GtkClipboard *clipboard, gpointer text) {
    (void)clipboard;
    g_free(text);
}

char *sp_clipboard_write_text(void *handle, const char *value) {
    GtkClipboard *clipboard = handle;
    if (!clipboard || !value) return errorResult("invalid text");
    if (!g_utf8_validate(value, -1, NULL)) return errorResult("text is not valid UTF-8");
    GtkTargetList *list = gtk_target_list_new(NULL, 0);
    gtk_target_list_add_text_targets(list, 0);
    gint count = 0;
    GtkTargetEntry *entries = gtk_target_table_new_from_list(list, &count);
    gtk_target_list_unref(list);
    char *text = g_strdup(value);
    bool owned = gtk_clipboard_set_with_data(clipboard, entries, (guint)count, giveText, releaseText, text);
    gtk_target_table_free(entries, count);
    if (!owned) {
        g_free(text);
        return errorResult("text write failed: the clipboard cannot be owned");
    }
    // NULL stores every target that the text offers.
    gtk_clipboard_set_can_store(clipboard, NULL, 0);
    if (!g_slist_find(written, clipboard)) written = g_slist_prepend(written, clipboard);
    return reply(started("ok", NULL));
}

void sp_clipboard_store(void) {
    for (GSList *item = written; item; item = item->next) {
        GtkClipboard *clipboard = item->data;
        GdkDisplay *display = gtk_clipboard_get_display(clipboard);
        char *selection = gdk_atom_name(gtk_clipboard_get_selection(clipboard));
        if (!gdk_display_supports_clipboard_persistence(display)) {
            char *text =
                g_strdup_printf("no clipboard manager runs on the display, so the text of %s ends with the process", selection);
            sp_log_info("clipboard", text);
            g_free(text);
        } else {
            // GTK asks the manager to convert the selection to SAVE_TARGETS and runs the main context until the manager answers;
            // a selection that another client owns now is not stored.
            gtk_clipboard_store(clipboard);
            char *text = g_strdup_printf("the text of %s is handed to the clipboard manager", selection);
            sp_log_info("clipboard", text);
            g_free(text);
        }
        g_free(selection);
    }
    g_slist_free(written);
    written = NULL;
}

char *sp_clipboard_read_png(void *handle) {
    GtkClipboard *clipboard = handle;
    if (!clipboard) return errorResult("invalid clipboard");
    GdkAtom *targets = NULL;
    gint count = 0;
    ownerAnswer answer = readTargets(clipboard, &targets, &count);
    if (answer == ownerFailed) return errorResult("the owner of the clipboard gave no targets");
    bool offered = answer == ownerTargets && hasTarget(targets, count, "image/png");
    g_free(targets);
    if (!offered) return reply(started("absent", "png"));
    GtkSelectionData *data = gtk_clipboard_wait_for_contents(clipboard, gdk_atom_intern_static_string("image/png"));
    gint length = data ? gtk_selection_data_get_length(data) : -1;
    if (length < 0) {
        if (data) gtk_selection_data_free(data);
        return errorResult("the owner of the clipboard gave no PNG");
    }
    if ((guint)length > SP_CLIPBOARD_MAX_BYTES) {
        gtk_selection_data_free(data);
        return errorResult("PNG exceeds the size limit");
    }
    const guchar *bytes = gtk_selection_data_get_data(data);
    GError *error = NULL;
    GdkPixbufLoader *loader = gdk_pixbuf_loader_new_with_type("png", &error);
    bool decoded = false;
    if (loader) {
        bool written = gdk_pixbuf_loader_write(loader, bytes, (gsize)length, &error);
        // A loader is closed also after a failed write, whose error is the reason; its close then reports the same failure again.
        bool closed = gdk_pixbuf_loader_close(loader, written ? &error : NULL);
        decoded = written && closed && gdk_pixbuf_loader_get_pixbuf(loader);
        g_object_unref(loader);
    }
    if (!decoded) {
        gtk_selection_data_free(data);
        char *reason = g_strdup_printf("PNG decode failed: %s", error ? error->message : "the loader made no image");
        g_clear_error(&error);
        char *result = errorResult(reason);
        g_free(reason);
        return result;
    }
    char *encoded = g_base64_encode(bytes, (gsize)length);
    gtk_selection_data_free(data);
    JsonBuilder *builder = started("ok", "png");
    json_builder_set_member_name(builder, "base64");
    json_builder_add_string_value(builder, encoded);
    g_free(encoded);
    return reply(builder);
}

char *sp_clipboard_read_file_urls(void *handle) {
    GtkClipboard *clipboard = handle;
    if (!clipboard) return errorResult("invalid clipboard");
    GdkAtom *targets = NULL;
    gint count = 0;
    ownerAnswer answer = readTargets(clipboard, &targets, &count);
    if (answer == ownerFailed) return errorResult("the owner of the clipboard gave no targets");
    bool offered = answer == ownerTargets && gtk_targets_include_uri(targets, count);
    g_free(targets);
    if (!offered) return reply(started("absent", "fileURLs"));
    char **uris = gtk_clipboard_wait_for_uris(clipboard);
    if (!uris) return errorResult("the owner of the clipboard gave no URL list");
    JsonBuilder *builder = started("ok", "fileURLs");
    json_builder_set_member_name(builder, "urls");
    json_builder_begin_array(builder);
    for (char **uri = uris; *uri; uri++) {
        GError *error = NULL;
        GUri *parsed = g_uri_parse(*uri, G_URI_FLAGS_NONE, &error);
        bool file = parsed && strcmp(g_uri_get_scheme(parsed), "file") == 0;
        if (parsed) g_uri_unref(parsed);
        if (!file) {
            char *reason = error ? g_strdup_printf("file URL could not be decoded: %s", error->message)
                                 : g_strdup_printf("%s is not a file URL", *uri);
            g_clear_error(&error);
            g_strfreev(uris);
            g_object_unref(builder);
            char *result = errorResult(reason);
            g_free(reason);
            return result;
        }
        json_builder_add_string_value(builder, *uri);
    }
    g_strfreev(uris);
    json_builder_end_array(builder);
    return reply(builder);
}
