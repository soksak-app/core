// The image regions of the surface hosts on Linux (image_region_linux.h).
//
// The input of a region follows the contract of the macOS region (docs/spec/native-surfaces.md#image-regions): the region owns a
// marked buffer of the current composition only, which never holds committed text; each outer input scope, a key, a callback of
// the input method outside a key, a focus change or a step of sp_input_text, takes one correlation identifier and publishes at
// most one input transaction with its ordered actions, its final preedit snapshot and its errors. The first error of a scope
// latches it: a later callback of the scope changes nothing and adds no action. The input method of the region is a
// GtkIMMulticontext, which runs the input method module of the session, or the simple context of GTK without one.
#define _GNU_SOURCE
#include "image_region_linux.h"

#include <json-glib/json-glib.h>
#include <limits.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "application_log.h"
#include "event_ring.h"
#include "image_frame_linux.h"
#include "webview_geometry.h"
#include "window_keyboard.h"

// The blur of the frame while a dialog is open: the radius of the blur of a document (docs/spec/native-surfaces.md#image-regions),
// as the standard deviation in logical pixels.
#define BACKGROUND_BLUR 3

typedef struct {
    GtkWidget *widget;
    GtkWidget *surface; // the surface host, which outlives the region
    char *name;
    sp_region_event event;
    void *context;
    sp_region_released released; // set in the lease mode; reports each held frame that the region stops holding
    void *releasedContext;
    double left, top, right, bottom; // the insets of the place in logical pixels
    int x, y, width, height;         // the rectangle in the native plane that the insets give, in logical pixels
    bool wanted, placed, closed;
    bool reportedFocus;
    bool presented;
    uint64_t generation, raster;
    int sequence;
    char *error;
    GtkIMContext *im;
    char *marked;                 // the marked buffer, UTF-8
    long selectionStart, selectionLength; // the selection in the marked buffer in UTF-16 code units
    bool resetting;               // a reset of the input method runs, whose preedit change the region already applied
    char *cid;                    // the correlation identifier of the open input scope, NULL outside one
    JsonArray *actions;
    JsonArray *errors;
    JsonObject *preedit;          // the final preedit snapshot of the open scope, NULL while it did not change
    char *failure;                // the first error of the open scope
    JsonObject *lastPreedit;      // the last valid preedit snapshot
    GdkFrameClock *frameClock;    // the frame clock of a requested frame, NULL without a request
    gulong frameHandler;
} imageRegion;

static const char *const regionKey = "soksak-image-region";

// The regions that are not closed, so a call with the handle of a closed region is refused instead of reading freed memory.
static GHashTable *regions;

bool sp_region_is(GtkWidget *widget) { return regions && widget && g_hash_table_contains(regions, widget); }

static imageRegion *regionOf(void *handle, const char *operation) {
    imageRegion *region = sp_region_is(handle) ? g_object_get_data(G_OBJECT(handle), regionKey) : NULL;
    if (!region) {
        char text[160];
        snprintf(text, sizeof text, "%s names no image region", operation);
        sp_log_error("image region", text);
    }
    return region;
}

static char *nodeText(JsonNode *node) {
    JsonGenerator *generator = json_generator_new();
    json_generator_set_root(generator, node);
    char *text = json_generator_to_data(generator, NULL);
    g_object_unref(generator);
    return text;
}

static char *objectText(JsonObject *object) {
    JsonNode *node = json_node_init_object(json_node_alloc(), object);
    char *text = nodeText(node);
    json_node_unref(node);
    return text;
}

// The number of UTF-16 code units of text.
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

static JsonObject *rangeObject(long location, long length) {
    JsonObject *range = json_object_new();
    json_object_set_int_member(range, "location", location);
    json_object_set_int_member(range, "length", length);
    return range;
}

// The preedit snapshot of the marked buffer: its text, its marked range, null when it is empty, and its selection.
static JsonObject *preeditSnapshot(imageRegion *region) {
    JsonObject *snapshot = json_object_new();
    json_object_set_string_member(snapshot, "text", region->marked);
    long length = utf16Length(region->marked);
    if (length) json_object_set_object_member(snapshot, "markedRange", rangeObject(0, length));
    else json_object_set_null_member(snapshot, "markedRange");
    json_object_set_object_member(snapshot, "selectedRange", rangeObject(region->selectionStart, region->selectionLength));
    json_object_set_null_member(snapshot, "replacementRange");
    json_object_set_boolean_member(snapshot, "attributed", false);
    return snapshot;
}

// The state of the input of the region that a record of an input callback carries before and after the call.
static JsonObject *inputState(imageRegion *region) {
    JsonObject *state = json_object_new();
    json_object_set_object_member(state, "preedit", preeditSnapshot(region));
    GtkWidget *top = gtk_widget_get_toplevel(region->widget);
    bool key = GTK_IS_WINDOW(top) && gtk_window_is_active(GTK_WINDOW(top));
    bool active = false;
    GList *windows = gtk_window_list_toplevels();
    for (GList *item = windows; item && !active; item = item->next) active = gtk_window_is_active(item->data);
    g_list_free(windows);
    json_object_set_boolean_member(state, "active", active);
    json_object_set_boolean_member(state, "keyWindow", key);
    json_object_set_boolean_member(state, "focused", gtk_widget_has_focus(region->widget));
    return state;
}

// The correlation identifier of the open scope, or a new one outside a scope; NULL when the run has no boot identifier, which
// is written to the application log, because the record that follows then has no identifier.
static char *currentCid(imageRegion *region) {
    if (region->cid) return g_strdup(region->cid);
    char buffer[96];
    if (!sp_cid_new(buffer, sizeof buffer)) {
        sp_log_error("input method", "no correlation identifier can be assigned: the boot identifier of the run is not set");
        return NULL;
    }
    return g_strdup(buffer);
}

// Records the report text to the page as the event native.input.report and sends it, unless the region closed.
static void deliver(imageRegion *region, JsonObject *report, const char *cid) {
    if (cid && !json_object_has_member(report, "cids")) {
        JsonArray *cids = json_array_new();
        json_array_add_string_element(cids, cid);
        json_object_set_array_member(report, "cids", cids);
    }
    char *text = objectText(report);
    bool dropped = region->closed || !region->event;
    JsonObject *record = json_object_new();
    json_object_set_string_member(record, "report", text);
    json_object_set_boolean_member(record, "dropped", dropped);
    char *fields = objectText(record);
    // events: native.input.report
    sp_event_cids(SP_CLASS_INPUT, SP_EVENT_INFO, "native.input.report", cid ? cid : "", fields);
    g_free(fields);
    json_object_unref(record);
    if (!dropped) region->event(region->context, text);
    g_free(text);
}

// Opens one input scope for the callbacks that follow and returns true when this call opened it; a call inside an open scope
// joins it. The caller closes a scope that it opened with leaveInput.
static bool enterInput(imageRegion *region) {
    if (region->cid) return false;
    region->cid = currentCid(region);
    if (!region->cid) return false;
    region->actions = json_array_new();
    region->errors = json_array_new();
    region->preedit = NULL;
    region->failure = NULL;
    return true;
}

// Publishes the transaction of the scope when it holds an action, an error or a changed preedit, and closes the scope.
static void leaveInput(imageRegion *region, bool opened) {
    if (!opened) return;
    if (json_array_get_length(region->actions) || json_array_get_length(region->errors) || region->preedit) {
        JsonObject *transaction = json_object_new();
        json_object_set_string_member(transaction, "type", "input");
        json_object_set_array_member(transaction, "actions", json_array_ref(region->actions));
        json_object_set_object_member(transaction, "preedit",
            json_object_ref(region->preedit ? region->preedit : region->lastPreedit));
        json_object_set_array_member(transaction, "errors", json_array_ref(region->errors));
        deliver(region, transaction, region->cid);
        json_object_unref(transaction);
    }
    json_array_unref(region->actions);
    json_array_unref(region->errors);
    if (region->preedit) json_object_unref(region->preedit);
    g_free(region->failure);
    g_free(region->cid);
    region->actions = region->errors = NULL;
    region->preedit = NULL;
    region->failure = NULL;
    region->cid = NULL;
}

// Adds an action of the open scope, or reports it alone outside a scope, which happens only when the run has no boot identifier.
static void addAction(imageRegion *region, JsonObject *action) {
    if (region->actions) json_array_add_object_element(region->actions, action);
    else {
        deliver(region, action, NULL);
        json_object_unref(action);
    }
}

// The marked buffer changed: its snapshot is the final preedit of the scope and the last valid preedit.
static void preeditChanged(imageRegion *region) {
    if (region->lastPreedit) json_object_unref(region->lastPreedit);
    region->lastPreedit = preeditSnapshot(region);
    if (region->preedit) json_object_unref(region->preedit);
    region->preedit = json_object_ref(region->lastPreedit);
}

static void recordCallback(imageRegion *region, const char *call, JsonObject *arguments, JsonObject *before) {
    JsonObject *fields = arguments ? arguments : json_object_new();
    json_object_set_string_member(fields, "call", call);
    json_object_set_object_member(fields, "before", before);
    json_object_set_object_member(fields, "after", inputState(region));
    char *text = objectText(fields);
    char *cid = currentCid(region);
    // events: native.input.callback
    sp_event_cids(SP_CLASS_INPUT, SP_EVENT_INFO, "native.input.callback", cid ? cid : "", text);
    g_free(cid);
    g_free(text);
    json_object_unref(fields);
}

// Records a failure of the input as native.record.error with the identifier of the input and reports its reason: as an error of
// the open scope, which latches the scope, or as an error event outside a scope.
static void failInput(imageRegion *region, const char *reason, const char *where, const char *text) {
    char *cid = currentCid(region);
    JsonObject *record = json_object_new();
    json_object_set_string_member(record, "where", where);
    json_object_set_string_member(record, "text", text);
    char *fields = objectText(record);
    // events: native.record.error
    sp_event_cids(SP_CLASS_LIFECYCLE, SP_EVENT_ERROR, "native.record.error", cid ? cid : "", fields);
    g_free(fields);
    json_object_unref(record);
    if (region->errors) {
        JsonObject *error = json_object_new();
        json_object_set_string_member(error, "reason", reason);
        json_array_add_object_element(region->errors, error);
        if (!region->failure) region->failure = g_strdup(reason);
    } else {
        JsonObject *error = json_object_new();
        json_object_set_string_member(error, "type", "error");
        json_object_set_string_member(error, "reason", reason);
        deliver(region, error, cid);
        json_object_unref(error);
    }
    g_free(cid);
}

// Whether the open scope already failed; the callback is then recorded as dropped and changes nothing.
static bool scopeFailed(imageRegion *region, const char *call, JsonObject *arguments) {
    if (!region->failure) {
        if (arguments) json_object_unref(arguments);
        return false;
    }
    JsonObject *fields = arguments ? arguments : json_object_new();
    json_object_set_string_member(fields, "dropped", "input scope already failed");
    json_object_set_string_member(fields, "failure", region->failure);
    recordCallback(region, call, fields, inputState(region));
    return true;
}

static void setMarked(imageRegion *region, const char *text, long selectionStart, long selectionLength) {
    g_free(region->marked);
    region->marked = g_strdup(text);
    region->selectionStart = selectionStart;
    region->selectionLength = selectionLength;
}

static JsonObject *insertAction(const char *text, long replacementStart, long replacementLength) {
    JsonObject *action = json_object_new();
    json_object_set_string_member(action, "type", "insert");
    json_object_set_string_member(action, "text", text);
    if (replacementStart >= 0) json_object_set_object_member(action, "replacementRange", rangeObject(replacementStart, replacementLength));
    else json_object_set_null_member(action, "replacementRange");
    json_object_set_boolean_member(action, "attributed", false);
    return action;
}

// Clears the marked buffer and asks the input method to forget its composition, whose preedit change the region then ignores.
static void clearComposition(imageRegion *region) {
    setMarked(region, "", 0, 0);
    preeditChanged(region);
    region->resetting = true;
    gtk_im_context_reset(region->im);
    region->resetting = false;
}

// Commits the text that replaces the marked buffer, or the range of it that replacementStart and replacementLength name, as one
// insert action, and clears the marked buffer.
static void commitText(imageRegion *region, const char *call, const char *text, long replacementStart, long replacementLength) {
    JsonObject *before = inputState(region);
    char *committed = g_strdup(text);
    if (replacementStart >= 0) {
        long start = byteOffset(region->marked, replacementStart);
        long end = byteOffset(region->marked, replacementStart + replacementLength);
        g_free(committed);
        committed = g_strdup_printf("%.*s%s%s", (int)start, region->marked, text, region->marked + end);
    }
    addAction(region, insertAction(committed, replacementStart, replacementLength));
    clearComposition(region);
    JsonObject *arguments = json_object_new();
    json_object_set_string_member(arguments, "text", committed);
    recordCallback(region, call, arguments, before);
    g_free(committed);
}

// Commits the marked buffer once, at a boundary of the composition: a key that is no composition, a focus loss and the close.
static void commitPending(imageRegion *region) {
    if (!region->marked[0]) return;
    char *text = g_strdup(region->marked);
    commitText(region, "commitPending", text, -1, 0);
    g_free(text);
}

// The input method committed text: the text replaces the marked buffer.
static void imCommitted(GtkIMContext *context, const char *text, gpointer data) {
    (void)context;
    imageRegion *region = data;
    // An input method may commit its composition at a reset, which the region committed before it asked for the reset.
    if (region->closed || region->resetting) return;
    bool opened = enterInput(region);
    JsonObject *arguments = json_object_new();
    json_object_set_string_member(arguments, "text", text);
    if (!scopeFailed(region, "commit", arguments)) commitText(region, "commit", text, -1, 0);
    leaveInput(region, opened);
}

// The input method changed its preedit: the marked buffer becomes its text, with the selection at its cursor.
static void imPreeditChanged(GtkIMContext *context, gpointer data) {
    imageRegion *region = data;
    if (region->closed || region->resetting) return;
    bool opened = enterInput(region);
    char *text = NULL;
    int cursor = 0;
    gtk_im_context_get_preedit_string(context, &text, NULL, &cursor);
    JsonObject *arguments = json_object_new();
    json_object_set_string_member(arguments, "text", text);
    if (!scopeFailed(region, "preeditChanged", arguments)) {
        JsonObject *before = inputState(region);
        const char *end = g_utf8_offset_to_pointer(text, MIN(cursor, (int)g_utf8_strlen(text, -1)));
        char *head = g_strndup(text, end - text);
        setMarked(region, text, utf16Length(head), 0);
        g_free(head);
        preeditChanged(region);
        JsonObject *fields = json_object_new();
        json_object_set_string_member(fields, "text", text);
        recordCallback(region, "preeditChanged", fields, before);
    }
    g_free(text);
    leaveInput(region, opened);
}

// The region holds no text around the composition: the input method receives an empty surrounding text, and a request to delete
// surrounding text is an error of the input.
static gboolean imRetrieveSurrounding(GtkIMContext *context, gpointer data) {
    (void)data;
    gtk_im_context_set_surrounding(context, "", 0, 0);
    return TRUE;
}

static gboolean imDeleteSurrounding(GtkIMContext *context, int offset, int count, gpointer data) {
    (void)context;
    imageRegion *region = data;
    if (region->closed) return FALSE;
    bool opened = enterInput(region);
    char text[160];
    snprintf(text, sizeof text, "the input method deletes %d characters at %d of a surrounding text, which the region does not hold",
        count, offset);
    failInput(region, "the region holds no surrounding text", "input method", text);
    leaveInput(region, opened);
    return FALSE;
}

// Reports the keyboard focus when it changes: the region has it while it is the focus widget of an active window.
static void reportFocusState(imageRegion *region) {
    bool focused = !region->closed && gtk_widget_has_focus(region->widget);
    if (focused == region->reportedFocus) return;
    region->reportedFocus = focused;
    bool opened = enterInput(region);
    JsonObject *action = json_object_new();
    json_object_set_string_member(action, "type", "focus");
    json_object_set_boolean_member(action, "focused", focused);
    addAction(region, action);
    leaveInput(region, opened);
}

static gboolean regionFocusIn(GtkWidget *widget, GdkEventFocus *event, gpointer data) {
    (void)widget, (void)event;
    imageRegion *region = data;
    gtk_im_context_focus_in(region->im);
    reportFocusState(region);
    return FALSE;
}

static gboolean regionFocusOut(GtkWidget *widget, GdkEventFocus *event, gpointer data) {
    (void)widget, (void)event;
    imageRegion *region = data;
    bool opened = enterInput(region);
    commitPending(region);
    gtk_im_context_focus_out(region->im);
    reportFocusState(region);
    leaveInput(region, opened);
    return FALSE;
}

// The name of a key that the region reports as a key action, or NULL for a key that types text.
static const char *keyName(guint keyval) {
    switch (keyval) {
    case GDK_KEY_Up: return "Up";
    case GDK_KEY_Down: return "Down";
    case GDK_KEY_Left: return "Left";
    case GDK_KEY_Right: return "Right";
    case GDK_KEY_Home: return "Home";
    case GDK_KEY_End: return "End";
    case GDK_KEY_Page_Up: return "PageUp";
    case GDK_KEY_Page_Down: return "PageDown";
    case GDK_KEY_Delete: return "Delete";
    case GDK_KEY_Insert: return "Insert";
    case GDK_KEY_Return: return "Enter";
    case GDK_KEY_Tab: case GDK_KEY_ISO_Left_Tab: return "Tab";
    case GDK_KEY_BackSpace: return "Backspace";
    case GDK_KEY_Escape: return "Escape";
    case GDK_KEY_KP_0: return "Keypad0";
    case GDK_KEY_KP_1: return "Keypad1";
    case GDK_KEY_KP_2: return "Keypad2";
    case GDK_KEY_KP_3: return "Keypad3";
    case GDK_KEY_KP_4: return "Keypad4";
    case GDK_KEY_KP_5: return "Keypad5";
    case GDK_KEY_KP_6: return "Keypad6";
    case GDK_KEY_KP_7: return "Keypad7";
    case GDK_KEY_KP_8: return "Keypad8";
    case GDK_KEY_KP_9: return "Keypad9";
    case GDK_KEY_KP_Decimal: return "KeypadDecimal";
    case GDK_KEY_KP_Multiply: return "KeypadMultiply";
    case GDK_KEY_KP_Add: return "KeypadPlus";
    case GDK_KEY_KP_Divide: return "KeypadDivide";
    case GDK_KEY_KP_Enter: return "KeypadEnter";
    case GDK_KEY_KP_Subtract: return "KeypadMinus";
    case GDK_KEY_KP_Equal: return "KeypadEquals";
    default: break;
    }
    static const char *const functions[] = {"F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"};
    if (keyval >= GDK_KEY_F1 && keyval <= GDK_KEY_F12) return functions[keyval - GDK_KEY_F1];
    return NULL;
}

static JsonObject *keyAction(const char *name, const char *text, bool shift, bool alt, bool ctrl) {
    JsonObject *action = json_object_new();
    json_object_set_string_member(action, "type", "key");
    json_object_set_string_member(action, "key", name);
    if (text) json_object_set_string_member(action, "text", text);
    json_object_set_boolean_member(action, "shift", shift);
    json_object_set_boolean_member(action, "alt", alt);
    json_object_set_boolean_member(action, "ctrl", ctrl);
    return action;
}

// Gives a key to the input method and reports a key that it does not answer.
static void passToInputMethod(imageRegion *region, GdkEventKey *event) {
    if (gtk_im_context_filter_keypress(region->im, event)) return;
    const char *name = gdk_keyval_name(event->keyval);
    char text[160];
    snprintf(text, sizeof text, "the input method did not answer the key %s (keyval 0x%x)", name ? name : "without a name",
        event->keyval);
    failInput(region, text, "input method", text);
}

// A key of the region: a key of the composition goes to the input method, a named key and a key with Control or Alt are key
// actions after the commit of the composition, and any other key goes to the input method, which types its text.
static void handleKey(imageRegion *region, GdkEventKey *event) {
    JsonObject *arguments = json_object_new();
    json_object_set_int_member(arguments, "keyval", event->keyval);
    json_object_set_int_member(arguments, "state", event->state);
    if (scopeFailed(region, "key", arguments)) return;
    if (region->marked[0]) {
        passToInputMethod(region, event);
        return;
    }
    bool shift = (event->state & GDK_SHIFT_MASK) != 0 || event->keyval == GDK_KEY_ISO_Left_Tab;
    bool alt = (event->state & GDK_MOD1_MASK) != 0;
    bool ctrl = (event->state & GDK_CONTROL_MASK) != 0;
    const char *name = keyName(event->keyval);
    if (name) {
        addAction(region, keyAction(name, NULL, shift, alt, ctrl));
        return;
    }
    if (ctrl || alt) {
        // A Control key reports the character of its key without Shift, as the key code of the key names it.
        gunichar character = gdk_keyval_to_unicode(ctrl ? gdk_keyval_to_lower(event->keyval) : event->keyval);
        if (!character || g_unichar_iscntrl(character)) {
            char text[160];
            snprintf(text, sizeof text, "unsupported %s character: keyval 0x%x", ctrl ? "Ctrl" : "Alt", event->keyval);
            failInput(region, text, "image region", text);
            return;
        }
        char utf8[8] = {0};
        g_unichar_to_utf8(character, utf8);
        addAction(region, keyAction("Char", utf8, shift, alt, ctrl));
        return;
    }
    passToInputMethod(region, event);
}

static gboolean regionKeyPressed(GtkWidget *widget, GdkEventKey *event, gpointer data) {
    (void)widget;
    imageRegion *region = data;
    // A modifier alone types nothing and is no key action.
    if (event->is_modifier || region->closed) return TRUE;
    bool opened = enterInput(region);
    handleKey(region, event);
    leaveInput(region, opened);
    return TRUE;
}

// An input method may read the release of a key; the region reports no release.
static gboolean regionKeyReleased(GtkWidget *widget, GdkEventKey *event, gpointer data) {
    (void)widget;
    imageRegion *region = data;
    if (!region->closed) gtk_im_context_filter_keypress(region->im, event);
    return TRUE;
}

// The region takes no pointer, and its input method composes in its window.
static void regionRealized(GtkWidget *widget, gpointer data) {
    imageRegion *region = data;
    cairo_region_t *none = cairo_region_create();
    sp_widget_set_input(widget, gtk_widget_get_window(widget), none);
    cairo_region_destroy(none);
    gtk_im_context_set_client_window(region->im, gtk_widget_get_window(widget));
}

static void regionUnrealized(GtkWidget *widget, gpointer data) {
    (void)widget;
    gtk_im_context_set_client_window(((imageRegion *)data)->im, NULL);
}

static void regionMapped(GtkWidget *widget, gpointer data) {
    (void)data;
    sp_surface_region_shown(widget);
}

static void endFrameRequest(imageRegion *region) {
    if (!region->frameClock) return;
    g_signal_handler_disconnect(region->frameClock, region->frameHandler);
    g_object_unref(region->frameClock);
    region->frameClock = NULL;
    region->frameHandler = 0;
}

// The region leaves its surface: its destroy, by its close or by the close of its host. GTK removes a widget from its parent
// before it emits its destroy, so the region names its host itself.
static void regionDestroyed(GtkWidget *widget, gpointer data) {
    imageRegion *region = data;
    region->closed = true;
    region->event = NULL;
    endFrameRequest(region);
    // The destroy ends the hold of the presented file in the lease mode before the region leaves its surface.
    if (region->released && sp_image_frame_drop(widget)) {
        region->released(region->releasedContext, region->generation, region->raster, region->sequence);
    }
    region->released = NULL;
    sp_surface_region_removing(region->surface, widget);
    g_hash_table_remove(regions, widget);
}

static void endRegion(gpointer data) {
    imageRegion *region = data;
    gtk_im_context_set_client_window(region->im, NULL);
    g_object_unref(region->im);
    if (region->lastPreedit) json_object_unref(region->lastPreedit);
    g_free(region->marked);
    g_free(region->error);
    g_free(region->name);
    g_free(region);
}

GtkWidget *sp_region_create(void *surface, const char *name, sp_region_event event, void *context) {
    if (!name || !event) {
        sp_log_error("image region", "an image region needs a name and an event receiver");
        return NULL;
    }
    GtkWidget *widget = sp_image_frame_view_new();
    g_object_ref_sink(widget);
    if (!sp_surface_add_region(surface, widget)) {
        g_object_unref(widget);
        return NULL;
    }
    g_object_unref(widget);
    imageRegion *region = g_new0(imageRegion, 1);
    region->widget = widget;
    region->surface = surface;
    region->name = g_strdup(name);
    region->event = event;
    region->context = context;
    region->marked = g_strdup("");
    region->lastPreedit = preeditSnapshot(region);
    region->im = gtk_im_multicontext_new();
    g_object_set_data_full(G_OBJECT(widget), regionKey, region, endRegion);
    gtk_widget_set_can_focus(widget, TRUE);
    gtk_widget_add_events(widget, GDK_KEY_PRESS_MASK | GDK_KEY_RELEASE_MASK | GDK_FOCUS_CHANGE_MASK);
    g_signal_connect(region->im, "commit", G_CALLBACK(imCommitted), region);
    g_signal_connect(region->im, "preedit-changed", G_CALLBACK(imPreeditChanged), region);
    g_signal_connect(region->im, "retrieve-surrounding", G_CALLBACK(imRetrieveSurrounding), region);
    g_signal_connect(region->im, "delete-surrounding", G_CALLBACK(imDeleteSurrounding), region);
    g_signal_connect(widget, "key-press-event", G_CALLBACK(regionKeyPressed), region);
    g_signal_connect(widget, "key-release-event", G_CALLBACK(regionKeyReleased), region);
    g_signal_connect(widget, "focus-in-event", G_CALLBACK(regionFocusIn), region);
    g_signal_connect(widget, "focus-out-event", G_CALLBACK(regionFocusOut), region);
    g_signal_connect_after(widget, "realize", G_CALLBACK(regionRealized), region);
    g_signal_connect(widget, "unrealize", G_CALLBACK(regionUnrealized), region);
    g_signal_connect_after(widget, "map", G_CALLBACK(regionMapped), region);
    g_signal_connect(widget, "destroy", G_CALLBACK(regionDestroyed), region);
    // sp_surface_add_region put the widget into a plane that GTK may have realized already, which realizes the widget at once,
    // before the realize handler was connected.
    if (gtk_widget_get_realized(widget)) regionRealized(widget, region);
    if (!regions) regions = g_hash_table_new(NULL, NULL);
    g_hash_table_add(regions, widget);
    return widget;
}

// Sets the region at its insets in the plane of its host and shows it when it is wanted and has a pixel on each side. The region
// takes its allocation at once, so its raster and the check of a frame read the new size before the next layout of the window.
static void applyPlace(imageRegion *region) {
    double frame[4] = {0};
    webviewGetFrame(region->surface, frame);
    long left = lround(region->left), top = lround(region->top);
    region->x = (int)left;
    region->y = (int)top;
    region->width = (int)MAX(lround(frame[2] - region->right) - left, 0);
    region->height = (int)MAX(lround(frame[3] - region->bottom) - top, 0);
    gtk_fixed_move(GTK_FIXED(gtk_widget_get_parent(region->widget)), region->widget, region->x, region->y);
    gtk_widget_set_size_request(region->widget, region->width, region->height);
    bool shows = region->wanted && region->width >= 1 && region->height >= 1;
    if (!shows) {
        // GTK unsets the focus of a window whose focus widget hides, and the keyboard then goes on inside the surface, to another
        // shown region or to the page, by the rule of sp_surface_give_keyboard, after the release of an open left press.
        GtkWidget *top = gtk_widget_get_toplevel(region->widget);
        bool held = GTK_IS_WINDOW(top) && gtk_window_get_focus(GTK_WINDOW(top)) == region->widget;
        gtk_widget_hide(region->widget);
        if (held) sp_window_focus_surface_after_close(region->surface);
        return;
    }
    // The region takes its allocation at once, so that its raster and a frame of that raster hold before the next layout of the
    // window; GTK allocates only a visible widget, and in the coordinates of the GdkWindow of its parent.
    gtk_widget_show(region->widget);
    GtkWidget *plane = gtk_widget_get_parent(region->widget);
    GtkAllocation origin = {0};
    if (!gtk_widget_get_has_window(plane)) gtk_widget_get_allocation(plane, &origin);
    GtkRequisition minimum;
    gtk_widget_get_preferred_size(region->widget, &minimum, NULL);
    GtkAllocation allocation = {origin.x + region->x, origin.y + region->y, region->width, region->height};
    gtk_widget_size_allocate(region->widget, &allocation);
}

void sp_region_place(void *handle, double left, double top, double right, double bottom, bool visible) {
    imageRegion *region = regionOf(handle, "the place");
    if (!region) return;
    if (!(isfinite(left) && isfinite(top) && isfinite(right) && isfinite(bottom))) {
        sp_log_error("image region", "the insets of an image region are not finite");
        return;
    }
    region->left = left, region->top = top, region->right = right, region->bottom = bottom;
    region->wanted = visible;
    region->placed = true;
    applyPlace(region);
}

void sp_region_surface_resized(GtkWidget *widget) {
    imageRegion *region = sp_region_is(widget) ? g_object_get_data(G_OBJECT(widget), regionKey) : NULL;
    if (region && region->placed) applyPlace(region);
}

bool sp_region_raster(void *handle, double *out) {
    imageRegion *region = regionOf(handle, "the raster");
    if (!region || !region->placed || region->width < 1 || region->height < 1) return false;
    if (!GTK_IS_WINDOW(gtk_widget_get_toplevel(region->widget))) return false;
    int scale = gtk_widget_get_scale_factor(region->widget);
    out[0] = (double)region->width * scale;
    out[1] = (double)region->height * scale;
    out[2] = scale;
    return true;
}

bool sp_region_surface_placed(void *handle) {
    imageRegion *region = regionOf(handle, "the surface place");
    if (!region) return false;
    double frame[4] = {0};
    webviewGetFrame(region->surface, frame);
    return frame[2] >= 1 && frame[3] >= 1;
}

// Keeps reason as the last error of the region and reports the refusal of a frame.
static void reject(imageRegion *region, const char *reason, const char *detail) {
    g_free(region->error);
    region->error = g_strdup(reason);
    char *text = g_strdup_printf("%s: %s", reason, detail);
    failInput(region, reason, "image region", text);
    g_free(text);
}

bool sp_region_present(void *handle, int descriptor, const unsigned char *nonce, double width, double height, double scale,
    uint64_t generation, uint64_t raster, int sequence) {
    imageRegion *region = regionOf(handle, "the presentation");
    if (!region) return false;
    if (nonce) {
        reject(region, "unsupported", "a memfd token has no nonce");
        return false;
    }
    if (!(width == floor(width) && height == floor(height) && width >= 0 && height >= 0 && width <= INT_MAX && height <= INT_MAX)) {
        char *detail = g_strdup_printf("a frame of %g × %g pixels has no whole number of pixels on each side", width, height);
        reject(region, "size", detail);
        g_free(detail);
        return false;
    }
    char *detail = NULL;
    bool ended = false;
    const char *reason = region->released
        ? sp_image_frame_hold(region->widget, descriptor, (int)width, (int)height, scale, &ended, &detail)
        : sp_image_frame_present(region->widget, descriptor, (int)width, (int)height, scale, &detail);
    if (reason) {
        reject(region, reason, detail);
        g_free(detail);
        return false;
    }
    uint64_t endedGeneration = region->generation, endedRaster = region->raster;
    int endedSequence = region->sequence;
    region->presented = true;
    region->generation = generation;
    region->raster = raster;
    region->sequence = sequence;
    g_free(region->error);
    region->error = NULL;
    // The hold of the replaced file ends once the view shows the new frame; a file sent again while held is not released.
    if (ended) region->released(region->releasedContext, endedGeneration, endedRaster, endedSequence);
    return true;
}

void sp_region_lease(void *handle, sp_region_released released, void *context) {
    imageRegion *region = regionOf(handle, "the lease");
    if (!region) return;
    region->released = released;
    region->releasedContext = context;
}

char *sp_region_last_error(void *handle) {
    imageRegion *region = regionOf(handle, "the last error");
    return region && region->error ? strdup(region->error) : NULL;
}

void sp_region_focus(void *handle) {
    if (regionOf(handle, "the focus")) sp_window_focus_region(handle);
}

void sp_region_caret(void *handle, double x, double y, double w, double h) {
    imageRegion *region = regionOf(handle, "the caret");
    if (!region) return;
    if (!(isfinite(x) && isfinite(y) && isfinite(w) && isfinite(h))) {
        sp_log_error("image region", "the caret of an image region is no rectangle");
        return;
    }
    GdkRectangle caret = {(int)lround(x), (int)lround(y), (int)lround(w), (int)lround(h)};
    gtk_im_context_set_cursor_location(region->im, &caret);
}

void sp_region_text(void *handle, const char *utf8) {
    imageRegion *region = regionOf(handle, "the text");
    if (!region) return;
    atk_object_set_description(gtk_widget_get_accessible(region->widget), utf8 ? utf8 : "");
}

void sp_region_background(void *handle, bool enabled) {
    imageRegion *region = regionOf(handle, "the background");
    if (region) sp_image_frame_set_blur(region->widget, enabled ? BACKGROUND_BLUR : 0);
}

char *sp_region_facts(void *handle) {
    imageRegion *region = regionOf(handle, "the facts");
    if (!region) return NULL;
    double frame[4] = {0};
    webviewGetFrame(region->surface, frame);
    int scale = gtk_widget_get_scale_factor(region->widget);
    double shown[3] = {0};
    bool presented = sp_image_frame_presented(region->widget, shown);
    GString *json = g_string_new("{");
    g_string_append_printf(json, "\"frame\":{\"x\":%.1f,\"y\":%.1f,\"width\":%.1f,\"height\":%.1f},", frame[0] + region->x,
        frame[1] + region->y, (double)region->width, (double)region->height);
    g_string_append_printf(json, "\"visible\":%s,", gtk_widget_is_visible(region->widget) ? "true" : "false");
    g_string_append_printf(json, "\"placed\":%s,\"surfaceScale\":%.2f,", region->placed ? "true" : "false", (double)scale);
    g_string_append_printf(json, "\"focused\":%s,", gtk_widget_has_focus(region->widget) ? "true" : "false");
    g_string_append_printf(json, "\"blurred\":%s,", sp_image_frame_blur(region->widget) > 0 ? "true" : "false");
    g_string_append_printf(json, "\"layer\":{\"bounds\":{\"x\":0,\"y\":0,\"width\":%.1f,\"height\":%.1f},\"contentsScale\":%.2f},",
        (double)region->width, (double)region->height, presented ? shown[2] : (double)scale);
    if (presented && region->presented) {
        g_string_append_printf(json,
            "\"presented\":{\"width\":%d,\"height\":%d,\"scale\":%.1f,\"generation\":%llu,\"raster\":%llu,\"sequence\":%d},",
            (int)shown[0], (int)shown[1], shown[2], (unsigned long long)region->generation, (unsigned long long)region->raster,
            region->sequence);
    }
    if (region->error) {
        JsonNode *error = json_node_init_string(json_node_alloc(), region->error);
        char *text = nodeText(error);
        json_node_unref(error);
        g_string_append_printf(json, "\"error\":%s}", text);
        g_free(text);
    } else {
        g_string_append(json, "\"error\":null}");
    }
    char *facts = strdup(json->str);
    g_string_free(json, TRUE);
    return facts;
}

void sp_region_close(void *handle) {
    imageRegion *region = regionOf(handle, "the close");
    if (!region) return;
    bool opened = enterInput(region);
    commitPending(region);
    leaveInput(region, opened);
    // The region leaves its host while it is still in the plane, so a keyboard that it holds goes on within the surface and the
    // region reports the loss of its focus; it reports nothing after its destroy.
    sp_surface_region_removing(region->surface, region->widget);
    gtk_widget_destroy(region->widget);
}

// The frame of a request: the region reports the refresh rate of the monitor of its window at that frame.
static void reportFrame(imageRegion *region) {
    if (region->closed || !region->event) return;
    GtkWidget *top = gtk_widget_get_toplevel(region->widget);
    GdkWindow *window = GTK_IS_WINDOW(top) ? gtk_widget_get_window(top) : NULL;
    GdkMonitor *monitor = window ? gdk_display_get_monitor_at_window(gdk_window_get_display(window), window) : NULL;
    // GDK gives the refresh rate of a monitor in millihertz and 0 when the X server does not report it, as Xvfb does not.
    int millihertz = monitor ? gdk_monitor_get_refresh_rate(monitor) : 0;
    char report[80];
    if (millihertz > 0) snprintf(report, sizeof report, "{\"type\":\"frame\",\"refreshRate\":%ld}", lround(millihertz / 1000.0));
    else snprintf(report, sizeof report, "{\"type\":\"frame\",\"refreshRate\":null}");
    region->event(region->context, report);
}

static void frameUpdate(GdkFrameClock *clock, gpointer data) {
    (void)clock;
    imageRegion *region = data;
    endFrameRequest(region);
    reportFrame(region);
}

void sp_region_want_frame(void *handle) {
    imageRegion *region = regionOf(handle, "the frame request");
    if (!region || region->frameClock) return;
    GtkWidget *top = gtk_widget_get_toplevel(region->widget);
    GdkWindow *window = GTK_IS_WINDOW(top) ? gtk_widget_get_window(top) : NULL;
    // The frame clock of a window that is not mapped runs no frame, so such a window reports at once.
    if (!window || !gdk_window_is_visible(window)) {
        reportFrame(region);
        return;
    }
    region->frameClock = g_object_ref(gdk_window_get_frame_clock(window));
    region->frameHandler = g_signal_connect(region->frameClock, "update", G_CALLBACK(frameUpdate), region);
    gdk_frame_clock_request_phase(region->frameClock, GDK_FRAME_CLOCK_PHASE_UPDATE);
}

sp_input_result sp_region_input_text(GtkWidget *widget, sp_input_text_phase phase, const char *text, long selectionStart,
    long selectionLength, long replacementStart, long replacementLength, const char **why) {
    imageRegion *region = regionOf(widget, "the composition step");
    if (!region) {
        *why = "the region of the composition step is closed";
        return SP_INPUT_REJECTED;
    }
    if (phase != SP_INPUT_TEXT_UNMARK && (!text || !g_utf8_validate(text, -1, NULL))) {
        *why = "a step of a composition needs a text in UTF-8";
        return SP_INPUT_REJECTED;
    }
    if (phase == SP_INPUT_TEXT_MARK) {
        long length = utf16Length(text);
        if (selectionStart < 0 || selectionLength < 0 || selectionStart > length || selectionLength > length - selectionStart ||
            byteOffset(text, selectionStart) < 0 || byteOffset(text, selectionStart + selectionLength) < 0) {
            *why = "the selection is outside the marked text";
            return SP_INPUT_REJECTED;
        }
    } else if (phase != SP_INPUT_TEXT_INSERT && phase != SP_INPUT_TEXT_UNMARK) {
        *why = "unknown phase of a composition step";
        return SP_INPUT_REJECTED;
    }
    if (replacementStart >= 0) {
        long marked = utf16Length(region->marked);
        if (phase == SP_INPUT_TEXT_UNMARK || replacementLength < 0 || replacementStart > marked ||
            replacementLength > marked - replacementStart || byteOffset(region->marked, replacementStart) < 0 ||
            byteOffset(region->marked, replacementStart + replacementLength) < 0) {
            *why = "the replacement range is outside the marked text";
            return SP_INPUT_REJECTED;
        }
    } else if (replacementStart != -1) {
        *why = "a replacement start is -1 or an offset in the marked text";
        return SP_INPUT_REJECTED;
    }
    bool opened = enterInput(region);
    JsonObject *arguments = json_object_new();
    if (text) json_object_set_string_member(arguments, "text", text);
    const char *call = phase == SP_INPUT_TEXT_MARK ? "setMarkedText" : phase == SP_INPUT_TEXT_INSERT ? "insertText" : "unmarkText";
    if (!scopeFailed(region, call, arguments)) {
        if (phase == SP_INPUT_TEXT_INSERT) {
            commitText(region, call, text, replacementStart, replacementLength);
        } else if (phase == SP_INPUT_TEXT_UNMARK) {
            commitPending(region);
        } else {
            JsonObject *before = inputState(region);
            long offset = 0;
            char *marked = g_strdup(text);
            if (replacementStart >= 0) {
                long start = byteOffset(region->marked, replacementStart);
                long end = byteOffset(region->marked, replacementStart + replacementLength);
                g_free(marked);
                marked = g_strdup_printf("%.*s%s%s", (int)start, region->marked, text, region->marked + end);
                offset = replacementStart;
            }
            setMarked(region, marked, offset + selectionStart, selectionLength);
            g_free(marked);
            preeditChanged(region);
            JsonObject *fields = json_object_new();
            json_object_set_string_member(fields, "text", text);
            recordCallback(region, call, fields, before);
        }
    }
    leaveInput(region, opened);
    *why = "";
    return SP_INPUT_DELIVERED;
}
