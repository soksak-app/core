// The application menu of the gpuikit host on Linux (menu_bar.h). GTK 3 gives an application no menu of its own, and GPUI shows no
// menu on Linux, so the library builds a GtkMenuBar for each attached window, as the menu libraries of the other frameworks of the
// Linux hosts put a GtkMenuBar into their windows (application_menu.c reads it as the menu of the window).
#include "menu_bar.h"
#include "host_callbacks.h"
#include "main_thread_linux.h"

#include <json-glib/json-glib.h>
#include <stdlib.h>
#include <string.h>
#include <webkit2/webkit2.h>

typedef enum { ITEM_SEPARATOR, ITEM_HOST, ITEM_EDIT, ITEM_ABOUT, ITEM_INERT } itemKind;

// The edit commands: the name in the menu, the editing command of WebKit, and the key that GTK translates into the command of
// another widget, or 0 for a command that GTK 3 does not have.
static const struct {
    const char *name;
    const char *webkit;
    guint key;
} editCommands[] = {
    {"undo", WEBKIT_EDITING_COMMAND_UNDO, 0},
    {"redo", WEBKIT_EDITING_COMMAND_REDO, 0},
    {"cut", WEBKIT_EDITING_COMMAND_CUT, GDK_KEY_x},
    {"copy", WEBKIT_EDITING_COMMAND_COPY, GDK_KEY_c},
    {"paste", WEBKIT_EDITING_COMMAND_PASTE, GDK_KEY_v},
    {"select-all", WEBKIT_EDITING_COMMAND_SELECT_ALL, GDK_KEY_a},
};

typedef struct {
    itemKind kind;
    char *title;
    char *id;
    guint edit;
    char *name;
    char *version;
    guint key;
    GdkModifierType mods;
} menuItem;

typedef struct {
    char *title;
    GPtrArray *items;
} menuModel;

// An attached window: the window, its box, its bar and the accelerator group of the bar, which the window holds.
typedef struct {
    GtkWindow *window;
    GtkBox *box;
    GtkWidget *bar;
    GtkAccelGroup *group;
} attachedWindow;

// The menu that the library holds, an array of menuModel, or NULL before the first set, and the attached windows.
static GPtrArray *model;
static GPtrArray *attached;

static void itemFree(gpointer data) {
    menuItem *item = data;
    g_free(item->title);
    g_free(item->id);
    g_free(item->name);
    g_free(item->version);
    g_free(item);
}

static void menuFree(gpointer data) {
    menuModel *menu = data;
    g_free(menu->title);
    g_ptr_array_unref(menu->items);
    g_free(menu);
}

// Sets *error to a copy of text, which the caller of the library frees with free, and frees text.
static bool refuse(char **error, char *text) {
    *error = strdup(text);
    g_free(text);
    return false;
}

// Reads the key text of an item into *key and *mods.
static bool readKey(const char *text, const char *where, guint *key, GdkModifierType *mods, char **error) {
    char **parts = g_strsplit(text, "+", -1);
    guint count = g_strv_length(parts);
    bool read = false;
    *mods = 0;
    const char *last = count ? parts[count - 1] : "";
    if (!*last) {
        refuse(error, g_strdup_printf("%s: the key \"%s\" has no key", where, text));
        goto done;
    }
    for (guint index = 0; index + 1 < count; index++) {
        const char *modifier = parts[index];
        if (strcmp(modifier, "cmd") == 0 || strcmp(modifier, "ctrl") == 0) *mods |= GDK_CONTROL_MASK;
        else if (strcmp(modifier, "shift") == 0) *mods |= GDK_SHIFT_MASK;
        else if (strcmp(modifier, "opt") == 0) *mods |= GDK_MOD1_MASK;
        else {
            refuse(error, g_strdup_printf("%s: the key \"%s\" has the unknown modifier \"%s\"", where, text, modifier));
            goto done;
        }
    }
    *key = g_utf8_strlen(last, -1) == 1 ? gdk_keyval_to_lower(gdk_unicode_to_keyval(g_utf8_get_char(last))) : gdk_keyval_from_name(last);
    if (*key == GDK_KEY_VoidSymbol || *key == 0 || !gtk_accelerator_valid(*key, *mods)) {
        refuse(error, g_strdup_printf("%s: the key \"%s\" names no key of GDK", where, text));
        goto done;
    }
    read = true;
done:
    g_strfreev(parts);
    return read;
}

// The text member name of object in *text, or NULL when object has none. Returns false when the member is no text.
static bool textMember(JsonObject *object, const char *name, const char *where, const char **text, char **error) {
    *text = NULL;
    JsonNode *node = json_object_get_member(object, name);
    if (!node) return true;
    if (!JSON_NODE_HOLDS_VALUE(node) || json_node_get_value_type(node) != G_TYPE_STRING) {
        return refuse(error, g_strdup_printf("%s: the member \"%s\" is no text", where, name));
    }
    *text = json_node_get_string(node);
    return true;
}

static const char *const itemMembers[] = {"separator", "title", "id", "key", "edit", "about"};
static const char *const actionMembers[] = {"separator", "id", "edit", "about"};

static menuItem *readItem(JsonNode *node, guint itemIndex, guint menuIndex, char **error) {
    char *where = g_strdup_printf("item %u of menu %u", itemIndex, menuIndex);
    menuItem *item = g_new0(menuItem, 1);
    JsonObject *object = JSON_NODE_HOLDS_OBJECT(node) ? json_node_get_object(node) : NULL;
    if (!object) {
        refuse(error, g_strdup_printf("%s is no object", where));
        goto refused;
    }
    GList *names = json_object_get_members(object);
    for (GList *each = names; each; each = each->next) {
        bool known = false;
        for (gsize index = 0; index < G_N_ELEMENTS(itemMembers); index++) known |= strcmp(each->data, itemMembers[index]) == 0;
        if (!known) {
            refuse(error, g_strdup_printf("%s has the unknown member \"%s\"", where, (const char *)each->data));
            g_list_free(names);
            goto refused;
        }
    }
    g_list_free(names);
    const char *action = NULL;
    for (gsize index = 0; index < G_N_ELEMENTS(actionMembers); index++) {
        if (!json_object_has_member(object, actionMembers[index])) continue;
        if (action) {
            refuse(error, g_strdup_printf("%s has both %s and %s", where, action, actionMembers[index]));
            goto refused;
        }
        action = actionMembers[index];
    }
    if (action && strcmp(action, "separator") == 0) {
        JsonNode *separator = json_object_get_member(object, "separator");
        if (json_object_get_size(object) != 1 || !JSON_NODE_HOLDS_VALUE(separator) ||
            json_node_get_value_type(separator) != G_TYPE_BOOLEAN || !json_node_get_boolean(separator)) {
            refuse(error, g_strdup_printf("%s is a separator with other members than \"separator\": true", where));
            goto refused;
        }
        item->kind = ITEM_SEPARATOR;
        g_free(where);
        return item;
    }
    const char *title = NULL, *key = NULL, *id = NULL, *edit = NULL;
    if (!textMember(object, "title", where, &title, error) || !textMember(object, "key", where, &key, error) ||
        !textMember(object, "id", where, &id, error) || !textMember(object, "edit", where, &edit, error)) {
        goto refused;
    }
    if (!title) {
        refuse(error, g_strdup_printf("%s has no title", where));
        goto refused;
    }
    item->title = g_strdup(title);
    if (key && !readKey(key, where, &item->key, &item->mods, error)) goto refused;
    if (id) {
        item->kind = ITEM_HOST;
        item->id = g_strdup(id);
    } else if (edit) {
        item->kind = ITEM_EDIT;
        item->edit = G_N_ELEMENTS(editCommands);
        for (guint index = 0; index < G_N_ELEMENTS(editCommands); index++) {
            if (strcmp(edit, editCommands[index].name) == 0) item->edit = index;
        }
        if (item->edit == G_N_ELEMENTS(editCommands)) {
            refuse(error, g_strdup_printf("%s has the unknown edit command \"%s\"", where, edit));
            goto refused;
        }
    } else if (action) {
        item->kind = ITEM_ABOUT;
        JsonNode *about = json_object_get_member(object, "about");
        JsonObject *facts = JSON_NODE_HOLDS_OBJECT(about) ? json_node_get_object(about) : NULL;
        const char *name = NULL, *version = NULL;
        if (!facts || !textMember(facts, "name", where, &name, error) || !textMember(facts, "version", where, &version, error)) {
            if (!*error) refuse(error, g_strdup_printf("%s has an about member that is no object", where));
            goto refused;
        }
        if (!name || !version) {
            refuse(error, g_strdup_printf("%s has an about member without its name or version", where));
            goto refused;
        }
        item->name = g_strdup(name);
        item->version = g_strdup(version);
    } else {
        item->kind = ITEM_INERT;
    }
    g_free(where);
    return item;
refused:
    g_free(where);
    itemFree(item);
    return NULL;
}

// Reads menus into a new model, or NULL with *error set.
static GPtrArray *readModel(const char *menus, char **error) {
    JsonParser *parser = json_parser_new();
    GError *failure = NULL;
    GPtrArray *read = NULL;
    if (!menus || !json_parser_load_from_data(parser, menus, -1, &failure)) {
        refuse(error, g_strdup_printf("the menu is no JSON document: %s", failure ? failure->message : "the text is missing"));
        g_clear_error(&failure);
        goto done;
    }
    JsonNode *root = json_parser_get_root(parser);
    if (!root || !JSON_NODE_HOLDS_ARRAY(root)) {
        refuse(error, g_strdup("the menu is no array"));
        goto done;
    }
    JsonArray *array = json_node_get_array(root);
    read = g_ptr_array_new_with_free_func(menuFree);
    for (guint menuIndex = 0; menuIndex < json_array_get_length(array); menuIndex++) {
        JsonNode *node = json_array_get_element(array, menuIndex);
        JsonObject *object = JSON_NODE_HOLDS_OBJECT(node) ? json_node_get_object(node) : NULL;
        char *where = g_strdup_printf("menu %u", menuIndex);
        const char *title = NULL;
        JsonNode *items = object ? json_object_get_member(object, "items") : NULL;
        bool valid = false;
        GList *names = object ? json_object_get_members(object) : NULL;
        const char *unknown = NULL;
        for (GList *each = names; each && !unknown; each = each->next) {
            if (strcmp(each->data, "title") != 0 && strcmp(each->data, "items") != 0) unknown = each->data;
        }
        if (!object) refuse(error, g_strdup_printf("%s is no object", where));
        else if (unknown) refuse(error, g_strdup_printf("%s has the unknown member \"%s\"", where, unknown));
        // textMember sets the error of a title that is no text.
        else if (textMember(object, "title", where, &title, error)) {
            if (!title) refuse(error, g_strdup_printf("%s has no title", where));
            else if (!items || !JSON_NODE_HOLDS_ARRAY(items)) refuse(error, g_strdup_printf("%s has no items", where));
            else valid = true;
        }
        g_list_free(names);
        g_free(where);
        if (!valid) goto refused;
        menuModel *menu = g_new0(menuModel, 1);
        menu->title = g_strdup(title);
        menu->items = g_ptr_array_new_with_free_func(itemFree);
        g_ptr_array_add(read, menu);
        JsonArray *list = json_node_get_array(items);
        for (guint itemIndex = 0; itemIndex < json_array_get_length(list); itemIndex++) {
            menuItem *item = readItem(json_array_get_element(list, itemIndex), itemIndex, menuIndex, error);
            if (!item) goto refused;
            g_ptr_array_add(menu->items, item);
        }
    }
    goto done;
refused:
    g_ptr_array_unref(read);
    read = NULL;
done:
    g_object_unref(parser);
    return read;
}

static void selectedOnWorker(void *id) { sp_host_callback_menu_selected(id); }

static void hostItemActivated(GtkMenuItem *item, gpointer id) {
    (void)item;
    hostRunOnWorker(selectedOnWorker, id);
}

// The edit command of an item and the window of its bar.
typedef struct {
    guint edit;
    GtkWindow *window;
} editTarget;

// Gives GTK a press and a release of key with the control key in the GdkWindow of window, as the X server gives a key that a person
// types, so GTK gives the key to the focus widget after the accelerators of the window.
static void sendKeySequence(GtkWindow *window, guint key) {
    GdkWindow *surface = gtk_widget_get_window(GTK_WIDGET(window));
    GdkDisplay *display = gdk_window_get_display(surface);
    GdkKeymapKey *entries = NULL;
    gint count = 0;
    gdk_keymap_get_entries_for_keyval(gdk_keymap_get_for_display(display), key, &entries, &count);
    GdkSeat *seat = gdk_display_get_default_seat(display);
    GdkDevice *keyboard = seat ? gdk_seat_get_keyboard(seat) : NULL;
    const GdkEventType types[] = {GDK_KEY_PRESS, GDK_KEY_RELEASE};
    for (gsize index = 0; index < G_N_ELEMENTS(types); index++) {
        GdkEvent *event = gdk_event_new(types[index]);
        event->key.window = g_object_ref(surface);
        event->key.send_event = TRUE;
        event->key.time = GDK_CURRENT_TIME;
        event->key.state = GDK_CONTROL_MASK;
        event->key.keyval = key;
        event->key.hardware_keycode = count ? entries[0].keycode : 0;
        event->key.group = count ? entries[0].group : 0;
        gdk_event_set_device(event, keyboard);
        gtk_main_do_event(event);
        gdk_event_free(event);
    }
    g_free(entries);
}

static void editActivated(GtkMenuItem *item, gpointer data) {
    (void)item;
    const editTarget *target = data;
    for (GtkWidget *widget = gtk_window_get_focus(target->window); widget; widget = gtk_widget_get_parent(widget)) {
        if (WEBKIT_IS_WEB_VIEW(widget)) {
            webkit_web_view_execute_editing_command(WEBKIT_WEB_VIEW(widget), editCommands[target->edit].webkit);
            return;
        }
    }
    // silent: GTK 3 has no undo and no redo outside a web view, so these commands have nothing to run.
    if (!editCommands[target->edit].key) return;
    sendKeySequence(target->window, editCommands[target->edit].key);
}

static void aboutClosed(GtkDialog *dialog, gint response, gpointer data) {
    (void)response;
    (void)data;
    gtk_widget_destroy(GTK_WIDGET(dialog));
}

// Shows the about dialog of GTK without a nested main loop, so the event loop of the framework keeps running while it shows.
static void aboutActivated(GtkMenuItem *widget, gpointer data) {
    (void)widget;
    const menuItem *item = data;
    GtkWidget *dialog = gtk_about_dialog_new();
    gtk_about_dialog_set_program_name(GTK_ABOUT_DIALOG(dialog), item->name);
    gtk_about_dialog_set_version(GTK_ABOUT_DIALOG(dialog), item->version);
    g_signal_connect(dialog, "response", G_CALLBACK(aboutClosed), NULL);
    gtk_widget_show(dialog);
}

static void aboutFree(gpointer data, GClosure *closure) {
    (void)closure;
    itemFree(data);
}

static void dataFree(gpointer data, GClosure *closure) {
    (void)closure;
    g_free(data);
}

static GtkWidget *buildItem(const menuItem *item, GtkAccelGroup *group, GtkWindow *window) {
    if (item->kind == ITEM_SEPARATOR) return gtk_separator_menu_item_new();
    GtkWidget *widget = gtk_menu_item_new_with_label(item->title);
    // The keys of cut, copy, paste and select-all are the keys that GTK gives the focus widget, so an accelerator of the window would
    // take them from the widget, and the key sequence that the item sends would run the item again.
    bool shownOnly = item->kind == ITEM_INERT || (item->kind == ITEM_EDIT && editCommands[item->edit].key);
    if (item->key && shownOnly) {
        gtk_accel_label_set_accel(GTK_ACCEL_LABEL(gtk_bin_get_child(GTK_BIN(widget))), item->key, item->mods);
    } else if (item->key) {
        gtk_widget_add_accelerator(widget, "activate", group, item->key, item->mods, GTK_ACCEL_VISIBLE);
    }
    switch (item->kind) {
    case ITEM_HOST:
        g_signal_connect_data(widget, "activate", G_CALLBACK(hostItemActivated), g_strdup(item->id), dataFree, 0);
        break;
    case ITEM_EDIT: {
        editTarget *target = g_new(editTarget, 1);
        *target = (editTarget){item->edit, window};
        g_signal_connect_data(widget, "activate", G_CALLBACK(editActivated), target, dataFree, 0);
        break;
    }
    case ITEM_ABOUT: {
        menuItem *copy = g_new0(menuItem, 1);
        *copy = (menuItem){.kind = ITEM_ABOUT, .name = g_strdup(item->name), .version = g_strdup(item->version)};
        g_signal_connect_data(widget, "activate", G_CALLBACK(aboutActivated), copy, aboutFree, 0);
        break;
    }
    default:
        gtk_widget_set_sensitive(widget, FALSE);
        break;
    }
    return widget;
}

// Replaces the bar of record with a bar of the model and a new accelerator group, which the window holds while the bar lives.
static void rebuild(attachedWindow *record) {
    if (record->bar) {
        gtk_window_remove_accel_group(record->window, record->group);
        gtk_widget_destroy(record->bar);
        g_object_unref(record->group);
        record->bar = NULL;
        record->group = NULL;
    }
    if (!model) return;
    record->group = gtk_accel_group_new();
    gtk_window_add_accel_group(record->window, record->group);
    record->bar = gtk_menu_bar_new();
    for (guint menuIndex = 0; menuIndex < model->len; menuIndex++) {
        const menuModel *menu = g_ptr_array_index(model, menuIndex);
        GtkWidget *top = gtk_menu_item_new_with_label(menu->title);
        GtkWidget *submenu = gtk_menu_new();
        gtk_menu_item_set_submenu(GTK_MENU_ITEM(top), submenu);
        for (guint itemIndex = 0; itemIndex < menu->items->len; itemIndex++) {
            gtk_menu_shell_append(GTK_MENU_SHELL(submenu), buildItem(g_ptr_array_index(menu->items, itemIndex), record->group, record->window));
        }
        gtk_menu_shell_append(GTK_MENU_SHELL(record->bar), top);
    }
    gtk_box_pack_start(record->box, record->bar, FALSE, FALSE, 0);
    gtk_box_reorder_child(record->box, record->bar, 0);
    gtk_widget_show_all(record->bar);
}

bool sp_menu_bar_set(const char *menus, char **error) {
    *error = NULL;
    GPtrArray *read = readModel(menus, error);
    if (!read) return false;
    if (model) g_ptr_array_unref(model);
    model = read;
    for (guint index = 0; attached && index < attached->len; index++) rebuild(g_ptr_array_index(attached, index));
    return true;
}

static void windowDestroyed(GtkWidget *widget, gpointer data) {
    (void)widget;
    attachedWindow *record = data;
    g_ptr_array_remove(attached, record);
    if (record->group) g_object_unref(record->group);
    g_free(record);
}

void sp_menu_bar_attach(GtkWindow *window, GtkBox *box) {
    if (!attached) attached = g_ptr_array_new();
    attachedWindow *record = g_new0(attachedWindow, 1);
    *record = (attachedWindow){window, box, NULL, NULL};
    g_ptr_array_add(attached, record);
    g_signal_connect(window, "destroy", G_CALLBACK(windowDestroyed), record);
    rebuild(record);
}
