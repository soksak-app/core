// The diagnostic input reference on Linux (input_reference.h): an ordinary GtkTextView, the top overlay child of the window
// composition (webview_geometry.h), whose document, selection, preedit and focus a reply reports.
#define _GNU_SOURCE
#include "input_reference.h"

#include <json-glib/json-glib.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#include "application_log.h"
#include "input_inject_linux.h"
#include "observe_glib.h"
#include "webview_geometry.h"

#define REFERENCE_KEY "sp-input-reference"

// The open reference of one window, which the window keeps under REFERENCE_KEY until close or the destruction of the text view.
typedef struct {
    GtkWindow *window;
    GtkWidget *overlay; // the window composition that holds the text view
    GtkWidget *view;    // the text view, which the reference holds a reference to
    gulong placeHandler;
    gulong destroyHandler;
    gulong changeHandlers[3];
    guint check; // the idle source of the check that a change scheduled, or 0
    char *preedit;     // the preedit of the input method context of the text view, "" without one
    int preeditCursor; // the cursor in the preedit, in characters
    char *expected;    // the document of the pending wait
    bool requiresUnmarked;
    sp_input_reference_done done; // the completion of the pending wait, or NULL without one
    void *context;
} reference;

// The input method context whose preedit-changed emission runs. GtkTextView gives its own signal preedit-changed only the preedit
// text, from the handler that it connects to the preedit-changed of its context, which runs inside that emission; the context of
// a text view has no public getter, so the emission hook of the class records the context for the handler of the text view.
static GtkIMContext *emittingContext;

static gboolean preeditEmitted(GSignalInvocationHint *hint, guint count, const GValue *values, gpointer data) {
    (void)hint;
    (void)data;
    if (count >= 1) emittingContext = g_value_get_object(&values[0]);
    return TRUE;
}

static reference *referenceOf(GtkWindow *window) { return g_object_get_data(G_OBJECT(window), REFERENCE_KEY); }

// The number of UTF-16 units of the first characters of text, or of all of it for -1.
static long utf16Units(const char *text, long characters) {
    long units = 0;
    for (const char *step = text; *step && characters != 0; step = g_utf8_next_char(step), characters--) {
        units += g_utf8_get_char(step) >= 0x10000 ? 2 : 1;
    }
    return units;
}

static void addRange(JsonBuilder *builder, const char *name, long location, long length) {
    json_builder_set_member_name(builder, name);
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "location");
    json_builder_add_int_value(builder, location);
    json_builder_set_member_name(builder, "length");
    json_builder_add_int_value(builder, length);
    json_builder_end_object(builder);
}

// The place of the text view in the composition overlay of the given size: inset 20 pixels from its top left, at most 360 by 160
// pixels and 20 pixels from its right and bottom edges.
static GdkRectangle placeIn(int width, int height) {
    GdkRectangle place = {20, 20, MIN(360, width - 40), MIN(160, height - 40)};
    if (place.width < 1) place.width = 1;
    if (place.height < 1) place.height = 1;
    return place;
}

static gboolean placeView(GtkOverlay *overlay, GtkWidget *widget, GdkRectangle *allocation, reference *open) {
    if (widget != open->view) return FALSE;
    *allocation = placeIn(gtk_widget_get_allocated_width(GTK_WIDGET(overlay)), gtk_widget_get_allocated_height(GTK_WIDGET(overlay)));
    return TRUE;
}

// The document of open: the text of the buffer with the preedit at the cursor. *before is set to the text before the cursor.
// The caller frees both with g_free.
static char *documentOf(reference *open, char **before) {
    GtkTextBuffer *buffer = gtk_text_view_get_buffer(GTK_TEXT_VIEW(open->view));
    GtkTextIter start, end, insert;
    gtk_text_buffer_get_bounds(buffer, &start, &end);
    gtk_text_buffer_get_iter_at_mark(buffer, &insert, gtk_text_buffer_get_insert(buffer));
    *before = gtk_text_buffer_get_text(buffer, &start, &insert, TRUE);
    char *after = gtk_text_buffer_get_text(buffer, &insert, &end, TRUE);
    char *document = g_strconcat(*before, open->preedit, after, NULL);
    g_free(after);
    return document;
}

// The state of a read as JSON, which the caller frees with g_free. The frame is the place of the text view in the current
// allocation of the composition, in the coordinates of the content of the window that the input takes.
static char *snapshot(reference *open) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "open");
    json_builder_add_boolean_value(builder, open != NULL);
    if (open) {
        char *before = NULL;
        char *document = documentOf(open, &before);
        long insertUnits = utf16Units(before, -1);
        long preeditUnits = utf16Units(open->preedit, -1);
        json_builder_set_member_name(builder, "document");
        json_builder_add_string_value(builder, document);
        if (*open->preedit) {
            // The caret of a composition is the cursor of the preedit, which the buffer does not hold.
            addRange(builder, "selected", insertUnits + utf16Units(open->preedit, open->preeditCursor), 0);
            addRange(builder, "marked", insertUnits, preeditUnits);
        } else {
            GtkTextBuffer *buffer = gtk_text_view_get_buffer(GTK_TEXT_VIEW(open->view));
            GtkTextIter start, end, selectionStart, selectionEnd;
            gtk_text_buffer_get_bounds(buffer, &start, &end);
            gtk_text_buffer_get_selection_bounds(buffer, &selectionStart, &selectionEnd);
            char *text = gtk_text_buffer_get_text(buffer, &start, &end, TRUE);
            long location = utf16Units(text, gtk_text_iter_get_offset(&selectionStart));
            addRange(builder, "selected", location, utf16Units(text, gtk_text_iter_get_offset(&selectionEnd)) - location);
            g_free(text);
            json_builder_set_member_name(builder, "marked");
            json_builder_add_null_value(builder);
        }
        g_free(before);
        g_free(document);
        json_builder_set_member_name(builder, "focused");
        json_builder_add_boolean_value(builder, gtk_window_get_focus(open->window) == open->view);
        json_builder_set_member_name(builder, "inputContextCurrent");
        json_builder_add_boolean_value(builder, gtk_widget_has_focus(open->view));
        int compositionX = 0, compositionY = 0, originX = 0, originY = 0;
        char *failure = NULL;
        if (!gtk_widget_translate_coordinates(open->overlay, GTK_WIDGET(open->window), 0, 0, &compositionX, &compositionY)) {
            sp_log_error("input reference", "the composition of the reference is not in its window");
        }
        if (!sp_input_content_origin(open->window, &originX, &originY, &failure)) {
            sp_log_error("input reference", failure);
            free(failure);
        }
        GdkRectangle place = placeIn(gtk_widget_get_allocated_width(open->overlay), gtk_widget_get_allocated_height(open->overlay));
        json_builder_set_member_name(builder, "frame");
        json_builder_begin_object(builder);
        json_builder_set_member_name(builder, "x");
        json_builder_add_int_value(builder, compositionX - originX + place.x);
        json_builder_set_member_name(builder, "y");
        json_builder_add_int_value(builder, compositionY - originY + place.y);
        json_builder_set_member_name(builder, "w");
        json_builder_add_int_value(builder, place.width);
        json_builder_set_member_name(builder, "h");
        json_builder_add_int_value(builder, place.height);
        json_builder_end_object(builder);
    }
    json_builder_end_object(builder);
    JsonNode *node = json_builder_get_root(builder);
    JsonGenerator *generator = json_generator_new();
    json_generator_set_root(generator, node);
    char *text = json_generator_to_data(generator, NULL);
    g_object_unref(generator);
    json_node_unref(node);
    g_object_unref(builder);
    return text;
}

static void reply(sp_input_reference_done done, void *context, reference *open, const char *failure) {
    if (failure) {
        done(context, NULL, failure);
        return;
    }
    char *state = snapshot(open);
    done(context, state, NULL);
    g_free(state);
}

// Completes the pending wait of open with its state, or with failure.
static void finish(reference *open, const char *failure) {
    if (!open->done) return;
    sp_input_reference_done done = open->done;
    void *context = open->context;
    open->done = NULL;
    open->context = NULL;
    g_clear_pointer(&open->expected, g_free);
    reply(done, context, open, failure);
}

static void checkDocument(reference *open) {
    if (!open->done) return;
    if (open->requiresUnmarked && *open->preedit) return;
    char *before = NULL;
    char *document = documentOf(open, &before);
    bool reached = strcmp(document, open->expected) == 0;
    g_free(before);
    g_free(document);
    if (reached) finish(open, NULL);
}

static gboolean checkLater(gpointer data) {
    reference *open = data;
    open->check = 0;
    checkDocument(open);
    return G_SOURCE_REMOVE;
}

// A change of the buffer, of a mark or of the preedit. A change runs inside the edit of GTK, before the edit has moved every mark,
// so the check runs once the main context is idle.
static void changed(reference *open) {
    if (!open->check) open->check = g_idle_add(checkLater, open);
}

static void bufferChanged(GtkTextBuffer *buffer, reference *open) {
    (void)buffer;
    changed(open);
}

static void markSet(GtkTextBuffer *buffer, GtkTextIter *location, GtkTextMark *mark, reference *open) {
    (void)buffer;
    (void)location;
    (void)mark;
    changed(open);
}

static void preeditChanged(GtkTextView *view, const char *preedit, reference *open) {
    (void)view;
    char *text = NULL;
    int cursor = 0;
    if (emittingContext) gtk_im_context_get_preedit_string(emittingContext, &text, NULL, &cursor);
    if (!text || strcmp(text, preedit) != 0) {
        char *message = g_strdup_printf("the input method context of the preedit-changed emission holds %s, not the preedit %s",
            text ? text : "no context", preedit);
        sp_log_error("input reference", message);
        g_free(message);
        cursor = g_utf8_strlen(preedit, -1);
    }
    g_free(text);
    emittingContext = NULL;
    g_free(open->preedit);
    open->preedit = g_strdup(preedit);
    open->preeditCursor = cursor;
    changed(open);
}

// Removes open from its window and frees it. The caller has completed its wait.
static void release(reference *open) {
    if (open->check) g_source_remove(open->check);
    g_signal_handler_disconnect(open->overlay, open->placeHandler);
    g_signal_handler_disconnect(open->view, open->destroyHandler);
    GtkTextBuffer *buffer = gtk_text_view_get_buffer(GTK_TEXT_VIEW(open->view));
    g_signal_handler_disconnect(buffer, open->changeHandlers[0]);
    g_signal_handler_disconnect(buffer, open->changeHandlers[1]);
    g_signal_handler_disconnect(open->view, open->changeHandlers[2]);
    g_object_set_data(G_OBJECT(open->window), REFERENCE_KEY, NULL);
    gtk_widget_destroy(open->view);
    g_object_unref(open->view);
    g_object_unref(open->overlay);
    g_free(open->preedit);
    g_free(open);
}

// The text view is destroyed by the destruction of its window or of the composition.
static void viewDestroyed(GtkWidget *view, reference *open) {
    (void)view;
    finish(open, gtk_widget_in_destruction(GTK_WIDGET(open->window))
            ? "input reference window closed before the expected document"
            : "input reference composition was destroyed before the expected document");
    release(open);
}

static reference *openReference(GtkWindow *window, const char **failure) {
    GtkWidget *overlay = sp_window_composition(window);
    if (!overlay || !GTK_IS_OVERLAY(overlay)) {
        *failure = "input reference requires a window with a composition";
        return NULL;
    }
    if (gtk_widget_get_allocated_width(overlay) < 80 || gtk_widget_get_allocated_height(overlay) < 80) {
        *failure = "input reference requires a content area of at least 80 by 80 pixels";
        return NULL;
    }
    static bool hooked;
    if (!hooked) {
        if (!sp_observe_emission_hook("input.reference.preedit", SP_OBSERVE_RECORD, GTK_TYPE_IM_CONTEXT, "preedit-changed",
                preeditEmitted, NULL)) {
            *failure = "input reference observation could not be registered";
            return NULL;
        }
        hooked = true;
    }
    reference *open = g_new0(reference, 1);
    open->window = window;
    open->overlay = g_object_ref(overlay);
    open->view = g_object_ref(gtk_text_view_new());
    open->preedit = g_strdup("");
    GtkTextBuffer *buffer = gtk_text_view_get_buffer(GTK_TEXT_VIEW(open->view));
    open->changeHandlers[0] = sp_observe_signal("input.reference.change", SP_OBSERVE_RECORD, buffer, "changed",
        G_CALLBACK(bufferChanged), open, 0);
    open->changeHandlers[1] = sp_observe_signal("input.reference.change", SP_OBSERVE_RECORD, buffer, "mark-set",
        G_CALLBACK(markSet), open, 0);
    open->changeHandlers[2] = sp_observe_signal("input.reference.change", SP_OBSERVE_RECORD, open->view, "preedit-changed",
        G_CALLBACK(preeditChanged), open, 0);
    open->destroyHandler = sp_observe_signal("input.reference.close", SP_OBSERVE_RECORD, open->view, "destroy",
        G_CALLBACK(viewDestroyed), open, 0);
    open->placeHandler = g_signal_connect(overlay, "get-child-position", G_CALLBACK(placeView), open);
    if (!open->changeHandlers[0] || !open->changeHandlers[1] || !open->changeHandlers[2] || !open->destroyHandler) {
        for (int index = 0; index < 3; index++) {
            if (open->changeHandlers[index]) g_signal_handler_disconnect(index == 2 ? (gpointer)open->view : buffer,
                open->changeHandlers[index]);
        }
        if (open->destroyHandler) g_signal_handler_disconnect(open->view, open->destroyHandler);
        g_signal_handler_disconnect(overlay, open->placeHandler);
        gtk_widget_destroy(open->view);
        g_object_unref(open->view);
        g_object_unref(open->overlay);
        g_free(open->preedit);
        g_free(open);
        *failure = "input reference observation could not be registered";
        return NULL;
    }
    gtk_overlay_add_overlay(GTK_OVERLAY(overlay), open->view);
    gtk_overlay_reorder_overlay(GTK_OVERLAY(overlay), open->view, -1);
    gtk_widget_show(open->view);
    g_object_set_data(G_OBJECT(window), REFERENCE_KEY, open);
    return open;
}

void sp_input_reference(void *handle, const char *action, const char *expected, sp_input_reference_done done, void *context) {
    if (!done) {
        sp_log_error("input reference", "completion callback is required");
        return;
    }
    if (gettid() != getpid()) {
        done(context, NULL, "input reference requires the main thread");
        return;
    }
    const char *actions[] = {"open", "read", "focus", "wait-document", "wait", "close"};
    bool known = false;
    for (size_t index = 0; action && index < G_N_ELEMENTS(actions); index++) known = known || strcmp(action, actions[index]) == 0;
    if (!known) {
        done(context, NULL, "input reference action must be open, read, focus, wait-document, wait or close");
        return;
    }
    bool waits = strcmp(action, "wait") == 0 || strcmp(action, "wait-document") == 0;
    if ((waits && (!expected || !g_utf8_validate(expected, -1, NULL))) || (!waits && expected)) {
        done(context, NULL, "input reference document is required only for wait-document and wait and must be valid UTF-8");
        return;
    }
    if (!handle || !GTK_IS_WINDOW(handle)) {
        done(context, NULL, "input reference requires a window");
        return;
    }
    GtkWindow *window = GTK_WINDOW(handle);
    reference *open = referenceOf(window);
    if (strcmp(action, "close") == 0) {
        if (open) {
            // GTK leaves the window without a focus widget when the focus widget leaves it.
            if (gtk_window_get_focus(window) == open->view) gtk_window_set_focus(window, NULL);
            finish(open, "input reference closed before the expected document");
            release(open);
        }
        reply(done, context, NULL, NULL);
        return;
    }
    if (strcmp(action, "open") == 0 && !open) {
        const char *failure = NULL;
        open = openReference(window, &failure);
        if (!open) {
            done(context, NULL, failure);
            return;
        }
    }
    if (strcmp(action, "focus") == 0) {
        if (!open) {
            done(context, NULL, "input reference is closed");
            return;
        }
        gtk_widget_grab_focus(open->view);
        if (gtk_window_get_focus(window) != open->view) {
            done(context, NULL, "input reference refused the focus");
            return;
        }
    }
    if (!waits) {
        reply(done, context, open, NULL);
        return;
    }
    if (!open) {
        done(context, NULL, "input reference is closed");
        return;
    }
    if (open->done) {
        done(context, NULL, "input reference already has a pending wait");
        return;
    }
    open->expected = g_strdup(expected);
    open->requiresUnmarked = strcmp(action, "wait") == 0;
    open->done = done;
    open->context = context;
    checkDocument(open);
}

bool sp_input_reference_holds(GtkWindow *window, GtkWidget *widget) {
    reference *open = window ? referenceOf(window) : NULL;
    return open && widget && (widget == open->view || gtk_widget_is_ancestor(widget, open->view));
}

void sp_input_reference_end(void *handle, const char *reason) {
    if (!handle || !GTK_IS_WINDOW(handle)) return;
    reference *open = referenceOf(GTK_WINDOW(handle));
    if (!open || !open->done) return;
    char *state = snapshot(open);
    char *failure = g_strdup_printf("input reference did not reach the expected document before %s: %s",
        reason ? reason : "its wait ended", state);
    finish(open, failure);
    g_free(failure);
    g_free(state);
}
