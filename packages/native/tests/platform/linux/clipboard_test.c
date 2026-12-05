// The clipboard of Linux through the host API: the library reads and writes the X selection of a clipboard through GtkClipboard.
// The owner of the check is a GtkClipboard of a second connection to the X server, so each transfer between the owner and the
// library crosses the X server as a transfer between two clients does. A clipboard without an owner reads as absent, a read of a
// type that the owner does not offer reads as absent, a written text reaches another client, the PNG of the owner is read and
// decoded, the file URLs of text/uri-list are read, and an owner that gives no data, an undecodable PNG and a URL that is not a
// file URL fail with their reason.
#define _GNU_SOURCE
#include <gdk-pixbuf/gdk-pixbuf.h>
#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "host_api_clipboard.h"
#include "host_api_ui_queue.h"
#include "main_thread_linux.h"
#include "support/event_wait.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void directly(sp_main_thread_task task, void *context) { task(context); }

// The JSON reply of the library, which the check frees with free.
static JsonObject *parsed(char *reply, JsonParser **parser) {
    *parser = json_parser_new();
    GError *error = NULL;
    if (!reply || !json_parser_load_from_data(*parser, reply, -1, &error)) {
        fprintf(stderr, "FAIL: the reply %s is not JSON: %s\n", reply ? reply : "(null)", error ? error->message : "no reply");
        exit(1);
    }
    JsonNode *root = json_parser_get_root(*parser);
    if (!JSON_NODE_HOLDS_OBJECT(root)) {
        fprintf(stderr, "FAIL: the reply %s is not an object\n", reply);
        exit(1);
    }
    return json_node_get_object(root);
}

// Whether the reply has status, and, when member is not NULL, the string value of member; the reply is printed when it differs.
static bool replyIs(char *reply, const char *status, const char *member, const char *value) {
    JsonParser *parser = NULL;
    JsonObject *object = parsed(reply, &parser);
    bool same = g_strcmp0(json_object_get_string_member_with_default(object, "status", NULL), status) == 0
                && (!member || g_strcmp0(json_object_get_string_member_with_default(object, member, NULL), value) == 0);
    if (!same) fprintf(stderr, "the reply is %s\n", reply);
    g_object_unref(parser);
    free(reply);
    return same;
}

// The data that the owner of the check offers for each of its targets, and whether a request of a target gives no data.
typedef struct {
    const char *target;
    const guchar *bytes;
    gsize length;
} offer;

static offer offers[4];
static int offerCount;
static bool giveNoData;

static void ownerGet(GtkClipboard *clipboard, GtkSelectionData *data, guint index, gpointer unused) {
    (void)clipboard;
    (void)unused;
    if (giveNoData) return;
    gtk_selection_data_set(data, gdk_atom_intern(offers[index].target, FALSE), 8, offers[index].bytes, (gint)offers[index].length);
}

static void ownerClear(GtkClipboard *clipboard, gpointer unused) {
    (void)clipboard;
    (void)unused;
}

// The owner changes of the clipboard of the person that the display of the library received.
static int ownerChanges;
static int ownerChangesBefore;

static void ownerChanged(GtkClipboard *clipboard, GdkEvent *event, gpointer unused) {
    (void)clipboard;
    (void)event;
    (void)unused;
    ownerChanges++;
}

static bool ownerChangeArrived(void *unused) {
    (void)unused;
    return ownerChanges > ownerChangesBefore;
}

// Makes the clipboard of the owner display offer the targets of offers, and waits until the display of the library received the
// change of the owner. A paste of a person comes after that event, because the X server sends the change of the owner before the
// input that asks for the paste.
static void ownerOffer(GtkClipboard *owner) {
    ownerChangesBefore = ownerChanges;
    GtkTargetEntry entries[4];
    for (int index = 0; index < offerCount; index++) {
        entries[index] = (GtkTargetEntry){(gchar *)offers[index].target, 0, (guint)index};
    }
    if (!gtk_clipboard_set_with_data(owner, entries, (guint)offerCount, ownerGet, ownerClear, NULL)) {
        fprintf(stderr, "FAIL: the owner of the check cannot own its clipboard\n");
        exit(1);
    }
    eventWait("the display of the library receives the change of the owner of the clipboard", ownerChangeArrived, NULL);
}

// A PNG of 2 × 2 pixels that GdkPixbuf encodes.
static gchar *pngBytes(gsize *length) {
    GdkPixbuf *pixbuf = gdk_pixbuf_new(GDK_COLORSPACE_RGB, FALSE, 8, 2, 2);
    gdk_pixbuf_fill(pixbuf, 0x3366ccff);
    gchar *buffer = NULL;
    GError *error = NULL;
    if (!gdk_pixbuf_save_to_buffer(pixbuf, &buffer, length, "png", &error, NULL)) {
        fprintf(stderr, "FAIL: the check cannot encode its PNG: %s\n", error->message);
        exit(1);
    }
    g_object_unref(pixbuf);
    return buffer;
}

int main(int argc, char **argv) {
    gdk_set_allowed_backends("x11");
    if (!gtk_init_check(&argc, &argv)) {
        fprintf(stderr, "FAIL: GTK opens no X11 display; the Linux checks run under xvfb-run, which sets DISPLAY\n");
        return 1;
    }
    installMainThread((uintptr_t)directly, (uintptr_t)directly);
    GdkDisplay *ownerDisplay = gdk_display_open(gdk_display_get_name(gdk_display_get_default()));
    if (!ownerDisplay) {
        fprintf(stderr, "FAIL: the check opens no second connection to the X server\n");
        return 1;
    }
    GtkClipboard *owner = gtk_clipboard_get_for_display(ownerDisplay, GDK_SELECTION_CLIPBOARD);
    g_signal_connect(gtk_clipboard_get(GDK_SELECTION_CLIPBOARD), "owner-change", G_CALLBACK(ownerChanged), NULL);

    void *clipboard = main_sp_clipboard_open(NULL);
    check(clipboard != NULL, "the clipboard of the person opens");
    check(replyIs(main_sp_clipboard_read_text(clipboard), "absent", "type", "text"), "a clipboard without an owner has no text");
    check(replyIs(main_sp_clipboard_read_png(clipboard), "absent", "type", "png"), "a clipboard without an owner has no PNG");
    check(replyIs(main_sp_clipboard_read_file_urls(clipboard), "absent", "type", "fileURLs"),
        "a clipboard without an owner has no file URLs");

    const char text[] = "클립보드 text";
    check(replyIs(main_sp_clipboard_write_text(clipboard, text), "ok", NULL, NULL), "a text is written");
    gchar *received = gtk_clipboard_wait_for_text(owner);
    check(g_strcmp0(received, text) == 0, "another client of the X server reads the written text");
    g_free(received);
    check(replyIs(main_sp_clipboard_read_text(clipboard), "ok", "text", text), "the written text is read back");
    check(replyIs(main_sp_clipboard_read_png(clipboard), "absent", "type", "png"), "a clipboard of a text has no PNG");
    check(replyIs(main_sp_clipboard_write_text(clipboard, "\xff\xfe"), "error", "error", "text is not valid UTF-8"),
        "a text that is not UTF-8 is refused");
    check(replyIs(main_sp_clipboard_write_text(clipboard, NULL), "error", "error", "invalid text"), "a missing text is refused");

    gsize pngLength = 0;
    gchar *png = pngBytes(&pngLength);
    offers[0] = (offer){"image/png", (const guchar *)png, pngLength};
    offerCount = 1;
    ownerOffer(owner);
    char *pngReply = main_sp_clipboard_read_png(clipboard);
    JsonParser *parser = NULL;
    JsonObject *object = parsed(pngReply, &parser);
    gchar *encoded = g_base64_encode((const guchar *)png, pngLength);
    check(g_strcmp0(json_object_get_string_member_with_default(object, "status", NULL), "ok") == 0
              && g_strcmp0(json_object_get_string_member_with_default(object, "type", NULL), "png") == 0
              && g_strcmp0(json_object_get_string_member_with_default(object, "base64", NULL), encoded) == 0,
        "the PNG of another client is read unchanged");
    g_free(encoded);
    g_object_unref(parser);
    free(pngReply);
    check(replyIs(main_sp_clipboard_read_text(clipboard), "absent", "type", "text"), "a clipboard of a PNG has no text");
    check(replyIs(main_sp_clipboard_read_file_urls(clipboard), "absent", "type", "fileURLs"), "a clipboard of a PNG has no file URLs");

    static const char notPng[] = "not a PNG";
    offers[0] = (offer){"image/png", (const guchar *)notPng, sizeof notPng - 1};
    ownerOffer(owner);
    char *badPng = main_sp_clipboard_read_png(clipboard);
    check(badPng && strstr(badPng, "\"status\":\"error\"") && strstr(badPng, "PNG decode failed"), "a PNG that does not decode is refused");
    if (badPng && !strstr(badPng, "PNG decode failed")) fprintf(stderr, "the reply is %s\n", badPng);
    free(badPng);

    static const char uriList[] = "file:///tmp/a%20b.txt\r\nfile:///tmp/c.png\r\n";
    offers[0] = (offer){"text/uri-list", (const guchar *)uriList, sizeof uriList - 1};
    ownerOffer(owner);
    char *urlsReply = main_sp_clipboard_read_file_urls(clipboard);
    object = parsed(urlsReply, &parser);
    JsonArray *urls = json_object_has_member(object, "urls") ? json_object_get_array_member(object, "urls") : NULL;
    check(g_strcmp0(json_object_get_string_member_with_default(object, "status", NULL), "ok") == 0 && urls
              && json_array_get_length(urls) == 2 && g_strcmp0(json_array_get_string_element(urls, 0), "file:///tmp/a%20b.txt") == 0
              && g_strcmp0(json_array_get_string_element(urls, 1), "file:///tmp/c.png") == 0,
        "the file URLs of text/uri-list are read in their order");
    if (!urls || json_array_get_length(urls) != 2) fprintf(stderr, "the reply is %s\n", urlsReply);
    g_object_unref(parser);
    free(urlsReply);

    static const char webList[] = "file:///tmp/a.txt\r\nhttps://example.com/\r\n";
    offers[0] = (offer){"text/uri-list", (const guchar *)webList, sizeof webList - 1};
    ownerOffer(owner);
    check(replyIs(main_sp_clipboard_read_file_urls(clipboard), "error", "error", "https://example.com/ is not a file URL"),
        "a URL of text/uri-list that is not a file URL is refused");

    static const char ownerText[] = "owner";
    offers[0] = (offer){"UTF8_STRING", (const guchar *)ownerText, sizeof ownerText - 1};
    ownerOffer(owner);
    giveNoData = true;
    check(replyIs(main_sp_clipboard_read_text(clipboard), "error", "error", "the owner of the clipboard gave no text"),
        "an owner that gives no text fails the read");
    giveNoData = false;
    check(replyIs(main_sp_clipboard_read_text(clipboard), "ok", "text", ownerText), "the text of another client is read");

    void *named = main_sp_clipboard_open("SOKSAK_CHECK_SELECTION");
    check(named != NULL && named != clipboard, "a named clipboard opens as its own selection");
    check(replyIs(main_sp_clipboard_write_text(named, "named"), "ok", NULL, NULL), "a text is written to the named clipboard");
    GtkClipboard *namedOwner = gtk_clipboard_get_for_display(ownerDisplay, gdk_atom_intern("SOKSAK_CHECK_SELECTION", FALSE));
    received = gtk_clipboard_wait_for_text(namedOwner);
    check(g_strcmp0(received, "named") == 0, "another client reads the text of the named selection");
    g_free(received);
    check(replyIs(main_sp_clipboard_read_text(clipboard), "ok", "text", ownerText), "a write to a named clipboard keeps the clipboard");
    main_sp_clipboard_close(named);
    check(main_sp_clipboard_open("") == NULL, "a clipboard with an empty name does not open");
    check(replyIs(main_sp_clipboard_read_text(NULL), "error", "error", "invalid clipboard"), "a missing clipboard is refused");

    main_sp_clipboard_close(clipboard);
    gtk_clipboard_clear(owner);
    g_free(png);
    gdk_display_close(ownerDisplay);
    return failures ? 1 : 0;
}
