// The application menu and the main window on Linux (window_facts.h: sp_menu_items, sp_menu_select, sp_app_main_window). GTK 3 has
// no menu of the application: each framework of the Linux hosts puts the application menu into the window as a GtkMenuBar (muda for
// Tauri and gpuikit, the menu of Wails), so the menu of a window is the first GtkMenuBar in its widget tree, and the menu that
// host.menu reports is the menu of the main window.
#include "window_facts.h"
#include "application_log.h"
#include "window_order.h"

#include <gdk/gdkx.h>
#include <gtk/gtk.h>
#include <json-glib/json-glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void findMenuBar(GtkWidget *widget, gpointer data) {
    GtkWidget **found = data;
    if (*found) return;
    if (GTK_IS_MENU_BAR(widget)) {
        *found = widget;
        return;
    }
    if (GTK_IS_CONTAINER(widget)) gtk_container_forall(GTK_CONTAINER(widget), findMenuBar, data);
}

// The first GtkMenuBar of the widget tree of window, depth first, or NULL.
static GtkWidget *menuBarOf(GtkWidget *window) {
    GtkWidget *found = NULL;
    if (GTK_IS_WINDOW(window)) gtk_container_forall(GTK_CONTAINER(window), findMenuBar, &found);
    return found;
}

static void findLabel(GtkWidget *widget, gpointer data) {
    GtkWidget **found = data;
    if (*found) return;
    if (GTK_IS_LABEL(widget)) {
        *found = widget;
        return;
    }
    if (GTK_IS_CONTAINER(widget)) gtk_container_forall(GTK_CONTAINER(widget), findLabel, data);
}

// The title of a menu item: the text of its label without the mnemonic marks, as the person reads it, or "" for an item without a
// label. A framework may put the label in a box beside an icon, so the first label of the item is its title.
static const char *itemTitle(GtkWidget *item) {
    GtkWidget *label = NULL;
    findLabel(item, &label);
    return label ? gtk_label_get_text(GTK_LABEL(label)) : "";
}

static gboolean sameClosure(GtkAccelKey *key, GClosure *closure, gpointer data) {
    (void)key;
    return closure == data;
}

// The modifier keys that host.menu names, in the order of its format. The command key of the contract is the primary shortcut
// modifier of the platform, the control key on Linux.
static const struct {
    GdkModifierType mask;
    const char *name;
} modifiers[] = {{GDK_MOD1_MASK, "opt"}, {GDK_SHIFT_MASK, "shift"}, {GDK_CONTROL_MASK, "cmd"}};

// The key of a menu item in the host.menu format, which the caller frees with g_free: the modifiers joined by + before the
// character of the key, or the GDK name of a key without a character (F11, Delete). "" for an item without an accelerator. A
// framework attaches the accelerator of an item to its activate signal through an accelerator group of the window
// (gtk_widget_add_accelerator), and the group finds the key of that closure. A modifier that the format does not name (Super, Hyper,
// Meta) gives no key: the item is reported without its key, and the reason goes to the application log.
static char *itemKey(GtkWidget *item, const char *title) {
    GList *closures = gtk_widget_list_accel_closures(item);
    GtkAccelKey *key = NULL;
    for (GList *each = closures; each && !key; each = each->next) {
        GtkAccelGroup *group = gtk_accel_group_from_accel_closure(each->data);
        if (group) key = gtk_accel_group_find(group, sameClosure, each->data);
    }
    g_list_free(closures);
    if (!key || key->accel_key == 0) return g_strdup("");
    GdkModifierType named = GDK_MOD1_MASK | GDK_SHIFT_MASK | GDK_CONTROL_MASK;
    GdkModifierType mods = key->accel_mods & gtk_accelerator_get_default_mod_mask();
    if (mods & ~named) {
        char *label = gtk_accelerator_name(key->accel_key, key->accel_mods);
        char *text = g_strdup_printf("the key %s of the menu item %s holds a modifier that host.menu does not name", label, title);
        sp_log_error("application menu", text);
        g_free(text);
        g_free(label);
        return g_strdup("");
    }
    GString *text = g_string_new(NULL);
    for (size_t index = 0; index < G_N_ELEMENTS(modifiers); index++) {
        if (mods & modifiers[index].mask) g_string_append_printf(text, "%s+", modifiers[index].name);
    }
    gunichar character = gdk_keyval_to_unicode(gdk_keyval_to_lower(key->accel_key));
    if (character && g_unichar_isgraph(character)) g_string_append_unichar(text, character);
    else g_string_append(text, gdk_keyval_name(key->accel_key));
    return g_string_free(text, FALSE);
}

static GList *menuItems(GtkWidget *shell) {
    return GTK_IS_MENU_SHELL(shell) ? gtk_container_get_children(GTK_CONTAINER(shell)) : NULL;
}

char *sp_menu_items(void) {
    GtkWidget *bar = menuBarOf(sp_app_main_window());
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_array(builder);
    GList *tops = menuItems(bar);
    for (GList *top = tops; top; top = top->next) {
        if (!GTK_IS_MENU_ITEM(top->data) || GTK_IS_SEPARATOR_MENU_ITEM(top->data)) continue;
        json_builder_begin_object(builder);
        json_builder_set_member_name(builder, "title");
        json_builder_add_string_value(builder, itemTitle(top->data));
        json_builder_set_member_name(builder, "items");
        json_builder_begin_array(builder);
        GList *items = menuItems(gtk_menu_item_get_submenu(top->data));
        for (GList *item = items; item; item = item->next) {
            if (!GTK_IS_MENU_ITEM(item->data) || GTK_IS_SEPARATOR_MENU_ITEM(item->data)) continue;
            const char *title = itemTitle(item->data);
            char *key = itemKey(item->data, title);
            json_builder_begin_object(builder);
            json_builder_set_member_name(builder, "title");
            json_builder_add_string_value(builder, title);
            json_builder_set_member_name(builder, "key");
            json_builder_add_string_value(builder, key);
            json_builder_end_object(builder);
            g_free(key);
        }
        g_list_free(items);
        json_builder_end_array(builder);
        json_builder_end_object(builder);
    }
    g_list_free(tops);
    json_builder_end_array(builder);
    JsonNode *root = json_builder_get_root(builder);
    g_object_unref(builder);
    gchar *json = json_to_string(root, FALSE);
    json_node_unref(root);
    // The caller frees the text with sp_facts_free, which is free.
    char *text = strdup(json);
    g_free(json);
    if (!text) {
        fprintf(stderr, "error: application menu: no memory for the menu text\n");
        abort();
    }
    return text;
}

// Finds the item title in the submenu with the title menu of the menu bar of window and gives it its activate signal, as a choice
// of the person does. The handlers of the framework run on the window of the menu bar, so the item acts in the requested window
// without a change of the active window or of the keyboard focus of the X server.
const char *sp_menu_select(void *handle, const char *menu, const char *title) {
    if (!GTK_IS_WINDOW(handle)) return "menu action window is missing";
    if (!menu || !title) return "menu or item title is missing";
    if (!g_utf8_validate(menu, -1, NULL) || !g_utf8_validate(title, -1, NULL)) return "menu or item title is not UTF-8";
    GtkWidget *bar = menuBarOf(handle);
    if (!bar) return "the window has no menu bar";
    GList *tops = menuItems(bar);
    GtkWidget *submenu = NULL;
    bool menuFound = false;
    for (GList *top = tops; top && !menuFound; top = top->next) {
        if (!GTK_IS_MENU_ITEM(top->data) || strcmp(itemTitle(top->data), menu) != 0) continue;
        menuFound = true;
        submenu = gtk_menu_item_get_submenu(top->data);
    }
    g_list_free(tops);
    if (!menuFound) return "menu is missing";
    GList *items = menuItems(submenu);
    GtkWidget *found = NULL;
    for (GList *item = items; item && !found; item = item->next) {
        if (GTK_IS_MENU_ITEM(item->data) && !GTK_IS_SEPARATOR_MENU_ITEM(item->data) && strcmp(itemTitle(item->data), title) == 0)
            found = item->data;
    }
    g_list_free(items);
    if (!found) return "menu item is missing";
    // A check item acts through the activate handler of its class, which toggles it; any other item acts only through a handler
    // that its framework connected.
    if (!GTK_IS_CHECK_MENU_ITEM(found) &&
        !g_signal_has_handler_pending(found, g_signal_lookup("activate", GTK_TYPE_MENU_ITEM), 0, FALSE))
        return "menu item has no action";
    gtk_menu_item_activate(GTK_MENU_ITEM(found));
    return NULL;
}

// A window that can be the main window: a shown toplevel of the normal kind, not a popup, a menu, a tooltip or a dialog.
static bool mainCandidate(GtkWindow *window) {
    return gtk_window_get_window_type(window) == GTK_WINDOW_TOPLEVEL && gtk_widget_get_mapped(GTK_WIDGET(window)) &&
        gtk_window_get_type_hint(window) == GDK_WINDOW_TYPE_HINT_NORMAL;
}

// The main window is the active window of the application, which is the toplevel that the X server focuses or the virtual key
// window. An application without an active window has as its main window the frontmost of its windows in the stacking order of
// the X server, which the library reads through XCB.
void *sp_app_main_window(void) {
    GList *toplevels = gtk_window_list_toplevels();
    GPtrArray *candidates = g_ptr_array_new();
    GtkWindow *active = NULL;
    for (GList *item = toplevels; item; item = item->next) {
        if (!mainCandidate(item->data)) continue;
        if (gtk_window_is_active(item->data)) active = item->data;
        g_ptr_array_add(candidates, item->data);
    }
    g_list_free(toplevels);
    if (active || candidates->len == 0) {
        g_ptr_array_free(candidates, TRUE);
        return active;
    }
    char *failure = NULL;
    xcb_connection_t *connection = sp_window_server(&failure);
    sp_window_row *rows = NULL;
    size_t count = 0;
    uint32_t root = (uint32_t)gdk_x11_window_get_xid(gdk_get_default_root_window());
    if (connection && !sp_window_rows(connection, root, false, &rows, &count, &failure)) connection = NULL;
    uint32_t *tops = g_new0(uint32_t, candidates->len);
    for (guint index = 0; connection && index < candidates->len; index++) {
        GdkWindow *native = gtk_widget_get_window(g_ptr_array_index(candidates, index));
        if (!native || !GDK_IS_X11_WINDOW(native)) continue;
        if (!sp_window_top(connection, (uint32_t)gdk_x11_window_get_xid(native), &tops[index], &failure)) connection = NULL;
    }
    GtkWindow *front = NULL;
    for (size_t row = 0; connection && row < count && !front; row++) {
        for (guint index = 0; index < candidates->len && !front; index++) {
            if (tops[index] != 0 && tops[index] == rows[row].window) front = g_ptr_array_index(candidates, index);
        }
    }
    if (failure) {
        sp_log_error("main window", failure);
        free(failure);
    }
    free(rows);
    g_free(tops);
    g_ptr_array_free(candidates, TRUE);
    return front;
}
