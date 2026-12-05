// The input reference on Linux (docs/spec/endpoint.md#diagnostic-builds, docs/spec/hosts.md#linux-state): an ordinary GtkTextView
// above the window composition that opens without a change of the focus, reports its document, its UTF-16 selection, its preedit
// as marked text, its focus and whether its input method context has the focus, and answers a wait when its document arrives.
// The check calls the host API, which answers through the diagnostic callback input_reference_reply. The input method is the
// simple context of GTK, whose hexadecimal entry (Control+Shift+U) composes a character from a preedit.
#include "host_api_input.h"
#include "host_api_input_reference.h"
#include "host_api_webview.h"
#include "host_callbacks.h"
#include "input_inject.h"
#include "input_inject_linux.h"
#include "input_reference.h"
#include "support/event_wait.h"
#include "webview_geometry.h"
#include "support/input_page.h"
#include "support/main_window.h"
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED)

static int failures;
static void check(bool passed, const char *name, const char *detail) {
    if (passed) fprintf(stdout, "PASS: %s\n", name);
    else fprintf(stderr, "FAIL: %s: %s\n", name, detail ? detail : "");
    if (!passed) failures++;
}

// The answers of one request: the number of replies and the last reply or failure.
typedef struct {
    int count;
    char *value;
    char *failure;
} reply;

static reply replies[64];
static uintptr_t nextRequest;

static void replied(uintptr_t context, char *value, char *failure) {
    reply *answer = &replies[context];
    answer->count++;
    g_free(answer->value);
    g_free(answer->failure);
    answer->value = g_strdup(value);
    answer->failure = g_strdup(failure);
    eventWake();
}

static reply *request(GtkWindow *window, const char *action, const char *document) {
    uintptr_t context = nextRequest++;
    if (context >= G_N_ELEMENTS(replies)) {
        fprintf(stderr, "FAIL: the check makes more requests than it keeps\n");
        exit(1);
    }
    inputReference((uintptr_t)window, action, document, context);
    return &replies[context];
}

static bool answered(void *context) { return ((reply *)context)->count > 0; }

// The reply of a request that answers at once, read as a JSON object, which the caller frees with json_object_unref.
static JsonObject *object(reply *answer) {
    if (answer->count != 1 || !answer->value) return NULL;
    JsonParser *parser = json_parser_new();
    JsonObject *result = NULL;
    if (json_parser_load_from_data(parser, answer->value, -1, NULL) && JSON_NODE_HOLDS_OBJECT(json_parser_get_root(parser))) {
        result = json_object_ref(json_node_get_object(json_parser_get_root(parser)));
    }
    g_object_unref(parser);
    return result;
}

static const char *stringOf(JsonObject *value, const char *member) {
    return value && json_object_has_member(value, member) ? json_object_get_string_member(value, member) : NULL;
}

static bool booleanOf(JsonObject *value, const char *member, bool expected) {
    if (!value || !json_object_has_member(value, member)) return false;
    JsonNode *node = json_object_get_member(value, member);
    return JSON_NODE_HOLDS_VALUE(node) && json_node_get_value_type(node) == G_TYPE_BOOLEAN && json_node_get_boolean(node) == expected;
}

static gint64 numberOf(JsonObject *value, const char *member, const char *field) {
    if (!value || !json_object_has_member(value, member)) return -1;
    JsonNode *node = json_object_get_member(value, member);
    if (!JSON_NODE_HOLDS_OBJECT(node)) return -1;
    return (gint64)json_object_get_double_member(json_node_get_object(node), field);
}

static bool markedNull(JsonObject *value) {
    return value && json_object_has_member(value, "marked") && JSON_NODE_HOLDS_NULL(json_object_get_member(value, "marked"));
}

static bool allocated(void *view) { return view && gtk_widget_get_allocated_width(view) == 360; }

static void type(GtkWindow *window, const char *key, unsigned modifiers) {
    const char *why = NULL;
    sp_input_result down = sp_input_key(window, key, NULL, modifiers, true, &why);
    sp_input_result up = sp_input_key(window, key, NULL, modifiers, false, &why);
    if (down != SP_INPUT_DELIVERED || up != SP_INPUT_DELIVERED) {
        fprintf(stderr, "FAIL: the key %s is delivered: %s\n", key, why);
        exit(1);
    }
}

// The preedit of the reference is text: the document of a read holds it.
typedef struct {
    GtkWindow *window;
    const char *document;
} documentRead;

static bool reads(void *context) {
    documentRead *read = context;
    JsonObject *value = object(request(read->window, "read", NULL));
    bool equal = g_strcmp0(stringOf(value, "document"), read->document) == 0;
    if (value) json_object_unref(value);
    return equal;
}

int main(int argc, char **argv) {
    // The simple input method of GTK composes through its hexadecimal entry without an input method server.
    g_setenv("GTK_IM_MODULE", "gtk-im-context-simple", TRUE);
    inputPageStart(&argc, &argv);
    inputCallbacksInstall(NULL, NULL, NULL);
    sp_host_diagnostic_callbacks diagnostics = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_DIAGNOSTIC_CALLBACKS(UNUSED_ENTRY)
#undef UNUSED_ENTRY
    };
    diagnostics.input_reference_reply = replied;
    const char *installFailure = sp_host_diagnostic_callbacks_install(&diagnostics);
    check(installFailure == NULL, "the diagnostic callback table installs", installFailure);

    inputPage *page = inputPageOpen(0, 0);
    char *failure = nativeWindowSetMainWebview((uintptr_t)page->window);
    check(failure == NULL, "the main web view of the window is set", failure);
    free(failure);
    GtkWindow *window = page->window;

    JsonObject *closed = object(request(window, "read", NULL));
    check(booleanOf(closed, "open", false) && json_object_get_size(closed) == 1, "an unopened reference reads {open: false}", NULL);
    json_object_unref(closed);

    GtkWidget *before = gtk_window_get_focus(window);
    reply *openReply = request(window, "open", NULL);
    JsonObject *opened = object(openReply);
    check(opened && booleanOf(opened, "open", true), "open creates the reference and replies once", openReply->failure);
    check(g_strcmp0(stringOf(opened, "document"), "") == 0 && markedNull(opened),
          "the reference starts with an empty document without marked text", openReply->value);
    check(booleanOf(opened, "focused", false) && booleanOf(opened, "inputContextCurrent", false),
          "the reply reports focus and the input context as JSON booleans", openReply->value);
    check(gtk_window_get_focus(window) == before && !gtk_window_is_active(window), "open neither focuses nor activates", NULL);
    check(numberOf(opened, "frame", "x") == 20 && numberOf(opened, "frame", "y") == 20 && numberOf(opened, "frame", "w") == 360
              && numberOf(opened, "frame", "h") == 160,
          "the reference occupies 360 by 160 pixels inset 20 pixels from the content", openReply->value);
    json_object_unref(opened);

    // The text view is the top overlay child of the composition, so the input at its frame goes to it once GTK placed it.
    GtkWidget *placed = NULL;
    GList *children = gtk_container_get_children(GTK_CONTAINER(sp_window_composition(window)));
    for (GList *item = children; item; item = item->next) {
        if (GTK_IS_TEXT_VIEW(item->data)) placed = item->data;
    }
    g_list_free(children);
    eventWait("the allocation of the text view", allocated, placed);
    double localX, localY;
    GdkWindow *at = sp_input_window_at(gtk_widget_get_window(GTK_WIDGET(window)), 200, 100, &localX, &localY);
    gpointer owner = NULL;
    gdk_window_get_user_data(at, &owner);
    check(placed && owner == placed, "the input at the frame of the reference goes to its text view above the composition", NULL);

    reply *focusReply = request(window, "focus", NULL);
    JsonObject *focused = object(focusReply);
    GtkWidget *view = gtk_window_get_focus(window);
    check(focused && booleanOf(focused, "focused", true) && GTK_IS_TEXT_VIEW(view) && !gtk_window_is_active(window),
          "focus makes the text view the focus widget without activation", focusReply->value);
    check(booleanOf(focused, "inputContextCurrent", false),
          "the input context of a focused reference in an inactive window has no focus", focusReply->value);
    check(sp_input_reference_holds(window, view) && !sp_input_reference_holds(window, GTK_WIDGET(page->view)),
          "the reference holds its text view and no other widget", NULL);
    json_object_unref(focused);

    GtkTextBuffer *buffer = gtk_text_view_get_buffer(GTK_TEXT_VIEW(view));
    gtk_text_buffer_set_text(buffer, "a😀", -1);
    JsonObject *read = object(request(window, "read", NULL));
    check(g_strcmp0(stringOf(read, "document"), "a😀") == 0 && numberOf(read, "selected", "location") == 3
              && numberOf(read, "selected", "length") == 0,
          "read reports the document and the selection in UTF-16 units", NULL);
    json_object_unref(read);
    JsonObject *again = object(request(window, "open", NULL));
    check(g_strcmp0(stringOf(again, "document"), "a😀") == 0 && gtk_window_get_focus(window) == view,
          "a repeated open preserves the control and its document", NULL);
    json_object_unref(again);

    reply *emptyWait = request(window, "wait", "");
    check(emptyWait->count == 0, "an empty expected document remains distinct from a missing document", NULL);
    reply *concurrent = request(window, "wait", "another");
    check(concurrent->count == 1 && concurrent->failure && strstr(concurrent->failure, "pending"),
          "a second wait fails explicitly", concurrent->failure);
    gtk_text_buffer_set_text(buffer, "", -1);
    eventWait("the wait for the empty document", answered, emptyWait);
    check(emptyWait->count == 1 && emptyWait->failure == NULL, "a change to the expected empty document completes the wait",
          emptyWait->failure);
    reply *missing = request(window, "wait", NULL);
    check(missing->failure && strstr(missing->failure, "wait-document and wait"), "wait requires a document", missing->failure);
    missing = request(window, "wait-document", NULL);
    check(missing->failure && strstr(missing->failure, "wait-document and wait"), "wait-document requires a document",
          missing->failure);
    reply *extra = request(window, "read", "unexpected");
    check(extra->failure && strstr(extra->failure, "document"), "read refuses a document", extra->failure);
    reply *unknown = request(window, "invalid", NULL);
    check(unknown->failure && strstr(unknown->failure, "action"), "an unknown action fails explicitly", unknown->failure);
    reply *noWindow = request(NULL, "open", NULL);
    check(noWindow->failure && strstr(noWindow->failure, "window"), "a missing window fails explicitly", noWindow->failure);

    reply *waiting = request(window, "wait", "done");
    check(waiting->count == 0, "a wait stays pending before the expected document", NULL);
    gtk_text_buffer_set_text(buffer, "done", -1);
    eventWait("the wait for the document done", answered, waiting);
    JsonObject *done = object(waiting);
    check(done && g_strcmp0(stringOf(done, "document"), "done") == 0, "a change of the buffer completes the pending wait once",
          waiting->failure);
    if (done) json_object_unref(done);
    gtk_text_buffer_set_text(buffer, "", -1);

    // Control+Shift+U opens the hexadecimal entry of the simple input method, whose preedit is marked text of the document; the
    // entry takes its digits and the Space that commits them while Control and Shift are held. The keys make the window the
    // virtual key window, so the input method context of the focused reference has the focus.
    reply *documentOnly = request(window, "wait-document", "u41");
    reply *unmarked = request(window, "wait", "A");
    check(unmarked->failure && strstr(unmarked->failure, "pending"), "a window has one pending wait", unmarked->failure);
    type(window, "u", 3);
    type(window, "4", 3);
    type(window, "1", 3);
    eventWait("the preedit u41", answered, documentOnly);
    JsonObject *composing = object(documentOnly);
    check(composing && g_strcmp0(stringOf(composing, "document"), "u41") == 0 && numberOf(composing, "marked", "location") == 0
              && numberOf(composing, "marked", "length") == 3,
          "wait-document completes at the expected document while marked text remains", documentOnly->value);
    check(booleanOf(composing, "focused", true) && booleanOf(composing, "inputContextCurrent", true),
          "the input context of the focused reference in the virtual key window has the focus", documentOnly->value);
    if (composing) json_object_unref(composing);
    documentRead preedit = {window, "u41"};
    check(reads(&preedit) && gtk_text_buffer_get_char_count(buffer) == 0, "the preedit is no text of the buffer", NULL);
    unmarked = request(window, "wait", "A");
    check(unmarked->count == 0, "an equal document with marked text does not complete wait", NULL);
    type(window, "Space", 3);
    eventWait("the commit of A", answered, unmarked);
    JsonObject *committed = object(unmarked);
    check(committed && g_strcmp0(stringOf(committed, "document"), "A") == 0 && markedNull(committed),
          "the commit of the preedit completes wait without marked text", unmarked->value);
    if (committed) json_object_unref(committed);

    reply *cancelled = request(window, "wait", "never");
    JsonObject *closing = object(request(window, "close", NULL));
    check(booleanOf(closing, "open", false), "close removes the reference", NULL);
    json_object_unref(closing);
    check(gtk_window_get_focus(window) != view && !sp_input_reference_holds(window, view),
          "close removes the text view and its focus", NULL);
    check(cancelled->count == 1 && cancelled->failure && strstr(cancelled->failure, "closed"),
          "close cancels the pending wait exactly once", cancelled->failure);
    JsonObject *closedAgain = object(request(window, "close", NULL));
    check(booleanOf(closedAgain, "open", false), "close is idempotent", NULL);
    json_object_unref(closedAgain);

    JsonObject *reopened = object(request(window, "open", NULL));
    check(g_strcmp0(stringOf(reopened, "document"), "") == 0, "a new open starts a new document", NULL);
    json_object_unref(reopened);
    reply *ended = request(window, "wait", "never");
    check(ended->count == 0, "an unmet document keeps its wait without a limit", NULL);
    endInputReferenceWait((uintptr_t)window, "the end of the page");
    check(ended->count == 1 && ended->failure
              && g_str_has_prefix(ended->failure,
                  "input reference did not reach the expected document before the end of the page: {\"open\":true,\"document\":\"\""),
          "the end of the request fails the unmet wait with its end and the state", ended->failure);
    endInputReferenceWait((uintptr_t)window, "the end of the page");
    check(ended->count == 1, "a second end finds no wait", NULL);

    reply *windowClosed = request(window, "wait", "never");
    inputPageClose(page);
    check(windowClosed->count == 1 && windowClosed->failure && strstr(windowClosed->failure, "window closed"),
          "the close of the window cancels the wait", windowClosed->failure);

    mainWindowEnd();
    return failures ? 1 : 0;
}
