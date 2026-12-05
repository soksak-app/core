// The input method context of the web views of the library (webview_input_method.h).
#include "webview_input_method.h"

#include <gtk/gtk.h>
#include <string.h>


// The context passes the requests of WebKitGTK to the GtkIMMulticontext system and its signals to WebKitGTK. A step of the library
// sets the marked text, which then is the preedit of the context until a commit or a reset ends it.
typedef struct {
    WebKitInputMethodContext parent;
    GtkIMContext *system;
    GtkWidget *view; // the web view, a weak pointer: the view holds the context
    char *marked;    // the marked text of the library, NULL without one
    long caret;      // the caret in marked in characters
} spInputMethod;

typedef struct {
    WebKitInputMethodContextClass parent;
} spInputMethodClass;

static GType sp_input_method_get_type(void);
G_DEFINE_TYPE(spInputMethod, sp_input_method, WEBKIT_TYPE_INPUT_METHOD_CONTEXT)

static spInputMethod *methodOf(WebKitInputMethodContext *context) {
    return G_TYPE_CHECK_INSTANCE_CAST(context, sp_input_method_get_type(), spInputMethod);
}

static void systemPreeditStart(GtkIMContext *system, spInputMethod *method) {
    (void)system;
    g_signal_emit_by_name(method, "preedit-started");
}

static void systemPreeditChanged(GtkIMContext *system, spInputMethod *method) {
    (void)system;
    g_signal_emit_by_name(method, "preedit-changed");
}

static void systemPreeditEnd(GtkIMContext *system, spInputMethod *method) {
    (void)system;
    g_signal_emit_by_name(method, "preedit-finished");
}

static void systemCommit(GtkIMContext *system, const char *text, spInputMethod *method) {
    (void)system;
    g_signal_emit_by_name(method, "committed", text);
}

static gboolean systemDeleteSurrounding(GtkIMContext *system, int offset, int count, spInputMethod *method) {
    (void)system;
    if (count < 0) return FALSE;
    g_signal_emit_by_name(method, "delete-surrounding", offset, (guint)count);
    return TRUE;
}

static void viewRealized(GtkWidget *view, spInputMethod *method) {
    gtk_im_context_set_client_window(method->system, gtk_widget_get_window(view));
}

static void viewUnrealized(GtkWidget *view, spInputMethod *method) {
    (void)view;
    gtk_im_context_set_client_window(method->system, NULL);
}

static void sp_input_method_init(spInputMethod *method) {
    method->system = gtk_im_multicontext_new();
    g_signal_connect(method->system, "preedit-start", G_CALLBACK(systemPreeditStart), method);
    g_signal_connect(method->system, "preedit-changed", G_CALLBACK(systemPreeditChanged), method);
    g_signal_connect(method->system, "preedit-end", G_CALLBACK(systemPreeditEnd), method);
    g_signal_connect(method->system, "commit", G_CALLBACK(systemCommit), method);
    g_signal_connect(method->system, "delete-surrounding", G_CALLBACK(systemDeleteSurrounding), method);
}

static void finalize(GObject *object) {
    spInputMethod *method = methodOf(WEBKIT_INPUT_METHOD_CONTEXT(object));
    if (method->view) {
        g_signal_handlers_disconnect_by_data(method->view, method);
        g_object_remove_weak_pointer(G_OBJECT(method->view), (gpointer *)&method->view);
    }
    g_signal_handlers_disconnect_by_data(method->system, method);
    gtk_im_context_set_client_window(method->system, NULL);
    g_object_unref(method->system);
    g_free(method->marked);
    G_OBJECT_CLASS(sp_input_method_parent_class)->finalize(object);
}

static void setEnablePreedit(WebKitInputMethodContext *context, gboolean enabled) {
    gtk_im_context_set_use_preedit(methodOf(context)->system, enabled);
}

// The underlines of the preedit of the system are the ranges of its underline attributes, in characters, as WebKitGTK takes them.
static GList *systemUnderlines(const char *text, PangoAttrList *attributes) {
    GList *underlines = NULL;
    if (!attributes) return NULL;
    PangoAttrIterator *iterator = pango_attr_list_get_iterator(attributes);
    do {
        PangoAttribute *underline = pango_attr_iterator_get(iterator, PANGO_ATTR_UNDERLINE);
        if (!underline || ((PangoAttrInt *)underline)->value == PANGO_UNDERLINE_NONE) continue;
        int start, end;
        pango_attr_iterator_range(iterator, &start, &end);
        long length = (long)strlen(text);
        if (end > length) end = (int)length;
        if (start >= end) continue;
        underlines = g_list_append(underlines,
            webkit_input_method_underline_new((guint)g_utf8_pointer_to_offset(text, text + start),
                (guint)g_utf8_pointer_to_offset(text, text + end)));
    } while (pango_attr_iterator_next(iterator));
    pango_attr_iterator_destroy(iterator);
    return underlines;
}

static void getPreedit(WebKitInputMethodContext *context, gchar **text, GList **underlines, guint *caret) {
    spInputMethod *method = methodOf(context);
    if (method->marked) {
        if (text) *text = g_strdup(method->marked);
        long length = g_utf8_strlen(method->marked, -1);
        if (underlines) *underlines = length ? g_list_append(NULL, webkit_input_method_underline_new(0, (guint)length)) : NULL;
        if (caret) *caret = (guint)method->caret;
        return;
    }
    char *preedit = NULL;
    PangoAttrList *attributes = NULL;
    int position = 0;
    gtk_im_context_get_preedit_string(method->system, &preedit, &attributes, &position);
    if (underlines) *underlines = systemUnderlines(preedit, attributes);
    if (caret) *caret = (guint)position;
    if (text) *text = preedit;
    else g_free(preedit);
    if (attributes) pango_attr_list_unref(attributes);
}

static gboolean filterKeyEvent(WebKitInputMethodContext *context, GdkEventKey *event) {
    return gtk_im_context_filter_keypress(methodOf(context)->system, event);
}

static void notifyFocusIn(WebKitInputMethodContext *context) { gtk_im_context_focus_in(methodOf(context)->system); }

static void notifyFocusOut(WebKitInputMethodContext *context) { gtk_im_context_focus_out(methodOf(context)->system); }

static void notifyCursorArea(WebKitInputMethodContext *context, int x, int y, int width, int height) {
    GdkRectangle area = {x, y, width, height};
    gtk_im_context_set_cursor_location(methodOf(context)->system, &area);
}

static void notifySurrounding(WebKitInputMethodContext *context, const gchar *text, guint length, guint cursor, guint selection) {
    (void)selection;
    gtk_im_context_set_surrounding(methodOf(context)->system, text, (int)length, (int)cursor);
}

// WebKitGTK resets the context when the composition of the document ends, such as at a click or a change of the focused
// element: the marked text of the library ends with it, as the composition of the system does.
static void reset(WebKitInputMethodContext *context) {
    spInputMethod *method = methodOf(context);
    g_clear_pointer(&method->marked, g_free);
    gtk_im_context_reset(method->system);
}

static void sp_input_method_class_init(spInputMethodClass *class) {
    G_OBJECT_CLASS(class)->finalize = finalize;
    WebKitInputMethodContextClass *context = WEBKIT_INPUT_METHOD_CONTEXT_CLASS(class);
    context->set_enable_preedit = setEnablePreedit;
    context->get_preedit = getPreedit;
    context->filter_key_event = filterKeyEvent;
    context->notify_focus_in = notifyFocusIn;
    context->notify_focus_out = notifyFocusOut;
    context->notify_cursor_area = notifyCursorArea;
    context->notify_surrounding = notifySurrounding;
    context->reset = reset;
}

// The context of the library of view, installed at the first call.
static spInputMethod *installedMethod(WebKitWebView *view) {
    WebKitInputMethodContext *current = webkit_web_view_get_input_method_context(view);
    if (current && G_TYPE_CHECK_INSTANCE_TYPE(current, sp_input_method_get_type())) return methodOf(current);
    spInputMethod *method = g_object_new(sp_input_method_get_type(), NULL);
    method->view = GTK_WIDGET(view);
    g_object_add_weak_pointer(G_OBJECT(view), (gpointer *)&method->view);
    g_signal_connect(view, "realize", G_CALLBACK(viewRealized), method);
    g_signal_connect(view, "unrealize", G_CALLBACK(viewUnrealized), method);
    if (gtk_widget_get_realized(GTK_WIDGET(view))) viewRealized(GTK_WIDGET(view), method);
    webkit_web_view_set_input_method_context(view, WEBKIT_INPUT_METHOD_CONTEXT(method));
    g_object_unref(method);
    // A view that has the focus told the context it replaced; the new context hears it, as the system context of a focused view.
    if (gtk_widget_has_focus(GTK_WIDGET(view))) gtk_im_context_focus_in(method->system);
    return method;
}

static long utf16Length(const char *text) {
    long units = 0;
    for (const char *at = text; *at; at = g_utf8_next_char(at)) units += g_utf8_get_char(at) >= 0x10000 ? 2 : 1;
    return units;
}

// The byte offset of the UTF-16 offset units in text, or -1 when units is past its end or inside a surrogate pair.
static long byteOffset(const char *text, long units) {
    const char *at = text;
    for (long counted = 0; counted < units; at = g_utf8_next_char(at)) {
        if (!*at) return -1;
        counted += g_utf8_get_char(at) >= 0x10000 ? 2 : 1;
        if (counted > units) return -1;
    }
    return at - text;
}

// Ends the marked text of the library with the commit of text, as the input method of the system ends a composition.
static void commit(spInputMethod *method, const char *text) {
    bool composing = method->marked != NULL;
    g_clear_pointer(&method->marked, g_free);
    g_signal_emit_by_name(method, "committed", text);
    if (!composing) return;
    g_signal_emit_by_name(method, "preedit-changed");
    g_signal_emit_by_name(method, "preedit-finished");
}

static sp_input_result refuse(const char **why, const char *reason) {
    *why = reason;
    return SP_INPUT_REJECTED;
}

sp_input_result sp_webview_input_text(WebKitWebView *view, sp_input_text_phase phase, const char *text, long selectionStart,
    long selectionLength, long replacementStart, long replacementLength, const char **why) {
    *why = "";
    spInputMethod *method = installedMethod(view);
    if (phase == SP_INPUT_TEXT_UNMARK) {
        if (method->marked) {
            char *marked = g_strdup(method->marked);
            commit(method, marked);
            g_free(marked);
        }
        return SP_INPUT_DELIVERED;
    }
    const char *current = method->marked ? method->marked : "";
    long start = 0, end = 0;
    if (replacementStart != -1) {
        long length = utf16Length(current);
        if (!method->marked || replacementStart < 0 || replacementLength < 0 || replacementStart > length ||
            replacementLength > length - replacementStart) {
            return refuse(why, "a web view on linux replaces a range only inside its marked text");
        }
        start = byteOffset(current, replacementStart);
        end = byteOffset(current, replacementStart + replacementLength);
        if (start < 0 || end < 0) return refuse(why, "the replacement range divides a surrogate pair of the marked text");
    } else if (method->marked) {
        end = (long)strlen(current);
    }
    // The text that the step replaces is the marked text, the given range of it, or, without a marked text, the selection of the
    // document, which WebKitGTK replaces at the composition.
    GString *result = g_string_new_len(current, start);
    g_string_append(result, text);
    long caretUnits = utf16Length(result->str) - utf16Length(text) + selectionStart;
    g_string_append(result, current + end);
    if (phase == SP_INPUT_TEXT_INSERT) {
        commit(method, result->str);
        g_string_free(result, TRUE);
        return SP_INPUT_DELIVERED;
    }
    if (selectionLength != 0) {
        g_string_free(result, TRUE);
        return refuse(why, "a web view on linux takes the caret of a marked text and no selected length");
    }
    long caretBytes = byteOffset(result->str, caretUnits);
    if (caretBytes < 0) {
        g_string_free(result, TRUE);
        return refuse(why, "the caret of the marked text divides a surrogate pair");
    }
    // An empty marked text ends the composition without a commit, as the input method of the system cancels it.
    if (!result->len) {
        g_string_free(result, TRUE);
        if (!method->marked) return SP_INPUT_DELIVERED;
        g_clear_pointer(&method->marked, g_free);
        g_signal_emit_by_name(method, "preedit-changed");
        g_signal_emit_by_name(method, "preedit-finished");
        return SP_INPUT_DELIVERED;
    }
    bool starts = method->marked == NULL;
    g_free(method->marked);
    method->caret = g_utf8_pointer_to_offset(result->str, result->str + caretBytes);
    method->marked = g_string_free(result, FALSE);
    if (starts) g_signal_emit_by_name(method, "preedit-started");
    g_signal_emit_by_name(method, "preedit-changed");
    return SP_INPUT_DELIVERED;
}
