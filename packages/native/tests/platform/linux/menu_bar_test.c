// The menu bar of the gpuikit host on Linux (menu_bar.h): a menu set before a window is attached shows in that window at the top
// of its box, above the content, which GTK lays out below the bar; an item of the host delivers its id through the callback
// menu_selected when it is chosen and when the window receives its key; the keys of cut, copy, paste and select-all show in the
// items without accelerators of the window, so GTK gives the key to the focus widget, and the items send the key sequence of their
// command to the focus widget; undo and redo hold accelerators; the about item shows the about dialog of GTK with the name and
// version of the menu; an item without an action is insensitive. A later menu replaces the bar and its accelerators in every
// attached window without a warning of GTK, a menu that the library does not read is refused with an error that names the fault
// and keeps the menu that it held, and a destroyed window leaves the windows of the menu bar.
#include "host_callbacks.h"
#include "menu_bar.h"
#include "support/event_wait.h"
#include "support/main_window.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define UNUSED_V(result, name, parameters) static result unused_##name parameters {}
#define UNUSED_R(result, name, parameters) static result unused_##name parameters { return 0; }
#define UNUSED(mode, result, name, parameters, arguments) UNUSED_##mode(result, name, parameters)
SP_HOST_CALLBACKS(UNUSED)

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

// The ids that the callback menu_selected delivered, joined with a space. The library lends each id for the call.
static GString *selected;
static void menuSelected(char *id) {
    if (selected->len) g_string_append_c(selected, ' ');
    g_string_append(selected, id);
}

static bool selectedAre(const char *expected) {
    bool same = strcmp(selected->str, expected) == 0;
    if (!same) fprintf(stderr, "the selected items are \"%s\", expected \"%s\"\n", selected->str, expected);
    g_string_truncate(selected, 0);
    return same;
}

static const char menus[] =
    "[{\"title\":\"Soksak\",\"items\":["
    "{\"title\":\"Soksak About\",\"about\":{\"name\":\"Soksak\",\"version\":\"1.2.3\"}},"
    "{\"separator\":true},"
    "{\"title\":\"Settings…\",\"id\":\"core.settings.open\",\"key\":\"cmd+,\"},"
    "{\"title\":\"Hide Others\",\"key\":\"opt+cmd+h\"},"
    "{\"title\":\"Quit\",\"id\":\"quit\",\"key\":\"cmd+q\"}]},"
    "{\"title\":\"Edit\",\"items\":["
    "{\"title\":\"Undo\",\"edit\":\"undo\",\"key\":\"cmd+z\"},"
    "{\"title\":\"Redo\",\"edit\":\"redo\",\"key\":\"shift+cmd+z\"},"
    "{\"title\":\"Cut\",\"edit\":\"cut\",\"key\":\"cmd+x\"},"
    "{\"title\":\"Copy\",\"edit\":\"copy\",\"key\":\"cmd+c\"},"
    "{\"title\":\"Paste\",\"edit\":\"paste\",\"key\":\"cmd+v\"},"
    "{\"title\":\"Select All\",\"edit\":\"select-all\",\"key\":\"cmd+a\"}]},"
    "{\"title\":\"Window\",\"items\":[{\"title\":\"New Window\",\"id\":\"new-window\",\"key\":\"shift+cmd+n\"},"
    "{\"title\":\"Full Screen\",\"key\":\"F11\"}]}]";

// A shown window with a vertical box that holds an entry, as a composition window holds its native view, and the entry.
static GtkWindow *window(GtkWidget **entry) {
    GtkWindow *made = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_set_default_size(made, 400, 300);
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_container_add(GTK_CONTAINER(made), box);
    *entry = gtk_entry_new();
    gtk_box_pack_start(GTK_BOX(box), *entry, TRUE, TRUE, 0);
    sp_menu_bar_attach(made, GTK_BOX(box));
    gtk_widget_show_all(GTK_WIDGET(made));
    return made;
}

static GtkWidget *boxOf(GtkWindow *window) { return gtk_bin_get_child(GTK_BIN(window)); }

// The menu bars of the box of window.
static guint barCount(GtkWindow *window) {
    GList *children = gtk_container_get_children(GTK_CONTAINER(boxOf(window)));
    guint count = 0;
    for (GList *each = children; each; each = each->next) count += GTK_IS_MENU_BAR(each->data);
    g_list_free(children);
    return count;
}

// The first child of the box of window when it is a menu bar, or NULL.
static GtkWidget *barOf(GtkWindow *window) {
    GList *children = gtk_container_get_children(GTK_CONTAINER(boxOf(window)));
    GtkWidget *first = children && GTK_IS_MENU_BAR(children->data) ? children->data : NULL;
    g_list_free(children);
    return first;
}

// The label of a menu item.
static const char *labelOf(GtkWidget *item) { return gtk_menu_item_get_label(GTK_MENU_ITEM(item)); }

// The item titled title in the menu titled menu of the bar of window, or NULL.
static GtkWidget *itemOf(GtkWindow *window, const char *menu, const char *title) {
    GtkWidget *bar = barOf(window);
    if (!bar) return NULL;
    GtkWidget *found = NULL;
    GList *tops = gtk_container_get_children(GTK_CONTAINER(bar));
    for (GList *top = tops; top && !found; top = top->next) {
        if (strcmp(labelOf(top->data), menu) != 0) continue;
        GtkWidget *submenu = gtk_menu_item_get_submenu(GTK_MENU_ITEM(top->data));
        GList *items = submenu ? gtk_container_get_children(GTK_CONTAINER(submenu)) : NULL;
        for (GList *item = items; item && !found; item = item->next) {
            if (!GTK_IS_SEPARATOR_MENU_ITEM(item->data) && strcmp(labelOf(item->data), title) == 0) found = item->data;
        }
        g_list_free(items);
    }
    g_list_free(tops);
    return found;
}

static gboolean sameClosure(GtkAccelKey *key, GClosure *closure, gpointer data) {
    (void)key;
    return closure == data;
}

// Whether item shows key with mods: as the accelerator that the item holds in a group of its window, or, for an item without one,
// in its accelerator label.
static bool showsKey(GtkWidget *item, guint key, GdkModifierType mods) {
    if (!item) return false;
    guint shownKey = 0;
    GdkModifierType shownMods = 0;
    GList *closures = gtk_widget_list_accel_closures(item);
    for (GList *each = closures; each && !shownKey; each = each->next) {
        GtkAccelGroup *group = gtk_accel_group_from_accel_closure(each->data);
        GtkAccelKey *found = group ? gtk_accel_group_find(group, sameClosure, each->data) : NULL;
        if (found) {
            shownKey = found->accel_key;
            shownMods = found->accel_mods;
        }
    }
    g_list_free(closures);
    GtkWidget *label = gtk_bin_get_child(GTK_BIN(item));
    if (!shownKey && GTK_IS_ACCEL_LABEL(label)) gtk_accel_label_get_accel(GTK_ACCEL_LABEL(label), &shownKey, &shownMods);
    return shownKey == key && shownMods == mods;
}

// Runs the accelerator of window for key with mods, as GTK runs it for a key that the window receives.
static bool accelerate(GtkWindow *window, guint key, GdkModifierType mods) {
    return gtk_accel_groups_activate(G_OBJECT(window), key, mods);
}

static bool barLaidOut(void *window) {
    GtkWidget *bar = barOf(window);
    return bar && gtk_widget_get_allocated_height(bar) > 1;
}

// Whether GTK lays out the content of window below its bar.
static bool contentBelowBar(GtkWindow *window, GtkWidget *content) {
    eventWait("the layout of the menu bar", barLaidOut, window);
    GtkAllocation bar, below;
    gtk_widget_get_allocation(barOf(window), &bar);
    gtk_widget_get_allocation(content, &below);
    bool placed = bar.y == 0 && below.y == bar.y + bar.height;
    if (!placed) fprintf(stderr, "the bar lies at y %d with height %d and the content at y %d\n", bar.y, bar.height, below.y);
    return placed;
}

// The about dialog that the about item shows, or NULL.
static GtkAboutDialog *aboutDialog(void) {
    GList *tops = gtk_window_list_toplevels();
    GtkAboutDialog *found = NULL;
    for (GList *each = tops; each && !found; each = each->next) {
        if (GTK_IS_ABOUT_DIALOG(each->data) && gtk_widget_get_visible(each->data)) found = each->data;
    }
    g_list_free(tops);
    return found;
}

// Whether set refuses menu with an error that contains fault and keeps the bar of window.
static bool refused(GtkWindow *window, const char *menu, const char *fault) {
    GtkWidget *bar = barOf(window);
    char *error = NULL;
    bool done = sp_menu_bar_set(menu, &error);
    bool named = error && strstr(error, fault);
    if (!named) fprintf(stderr, "the menu %s gave the error \"%s\", expected one with \"%s\"\n", menu, error ? error : "", fault);
    free(error);
    return !done && named && barOf(window) == bar;
}

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    // A warning of GTK, such as one about an accelerator that a replaced menu leaves, ends the check.
    g_log_set_always_fatal(G_LOG_FATAL_MASK | G_LOG_LEVEL_CRITICAL | G_LOG_LEVEL_WARNING);
    sp_host_callbacks callbacks = {
#define UNUSED_ENTRY(mode, result, name, parameters, arguments) .name = unused_##name,
        SP_HOST_CALLBACKS(UNUSED_ENTRY)
    };
    callbacks.menu_selected = menuSelected;
    selected = g_string_new(NULL);
    check(sp_host_callbacks_install(&callbacks) == NULL, "the callback table installs");

    char *error = NULL;
    check(sp_menu_bar_set(menus, &error) && !error, "a menu is set before a window is attached");
    GtkWidget *entry = NULL;
    GtkWindow *first = window(&entry);
    check(barCount(first) == 1 && barOf(first), "the attached window holds one menu bar at the top of its box");
    check(contentBelowBar(first, entry), "GTK lays out the content of the window below the bar");
    GtkWidget *settings = itemOf(first, "Soksak", "Settings…");
    check(settings && showsKey(settings, GDK_KEY_comma, GDK_CONTROL_MASK), "an item of the host shows its key, cmd as control");

    gtk_menu_item_activate(GTK_MENU_ITEM(settings));
    check(selectedAre("core.settings.open"), "a chosen item of the host delivers its id");
    check(accelerate(first, GDK_KEY_comma, GDK_CONTROL_MASK) && selectedAre("core.settings.open"),
        "the key of an item of the host delivers its id");
    check(accelerate(first, GDK_KEY_n, GDK_CONTROL_MASK | GDK_SHIFT_MASK) && selectedAre("new-window"),
        "a key with shift delivers the id of its item");

    GtkWidget *hideOthers = itemOf(first, "Soksak", "Hide Others");
    check(hideOthers && !gtk_widget_get_sensitive(hideOthers) && showsKey(hideOthers, GDK_KEY_h, GDK_CONTROL_MASK | GDK_MOD1_MASK),
        "an item without an action is insensitive and shows its key");
    GtkWidget *fullScreen = itemOf(first, "Window", "Full Screen");
    check(fullScreen && showsKey(fullScreen, GDK_KEY_F11, 0), "a key without a character is a key name of GDK");
    check(!accelerate(first, GDK_KEY_h, GDK_CONTROL_MASK | GDK_MOD1_MASK) && selectedAre(""), "the key of an item without an action runs nothing");

    GtkWidget *copy = itemOf(first, "Edit", "Copy"), *selectAll = itemOf(first, "Edit", "Select All"), *undo = itemOf(first, "Edit", "Undo");
    check(copy && showsKey(copy, GDK_KEY_c, GDK_CONTROL_MASK) && !accelerate(first, GDK_KEY_c, GDK_CONTROL_MASK),
        "copy shows its key without an accelerator of the window");
    check(undo && showsKey(undo, GDK_KEY_z, GDK_CONTROL_MASK) && accelerate(first, GDK_KEY_z, GDK_CONTROL_MASK) && selectedAre(""),
        "undo holds the accelerator of its key and delivers no id");
    gtk_entry_set_text(GTK_ENTRY(entry), "menu bar");
    gtk_widget_grab_focus(entry);
    gtk_editable_select_region(GTK_EDITABLE(entry), 0, 0);
    gtk_menu_item_activate(GTK_MENU_ITEM(selectAll));
    int start = -1, end = -1;
    check(gtk_editable_get_selection_bounds(GTK_EDITABLE(entry), &start, &end) && start == 0 && end == 8,
        "select all sends its key sequence to the focus widget of the window");

    gtk_menu_item_activate(GTK_MENU_ITEM(itemOf(first, "Soksak", "Soksak About")));
    GtkAboutDialog *about = aboutDialog();
    check(about && strcmp(gtk_about_dialog_get_program_name(about), "Soksak") == 0 &&
              strcmp(gtk_about_dialog_get_version(about), "1.2.3") == 0,
        "the about item shows the about dialog with the name and version of the menu");
    if (about) gtk_widget_destroy(GTK_WIDGET(about));

    GtkWidget *secondEntry = NULL;
    GtkWindow *second = window(&secondEntry);
    check(barCount(second) == 1 && itemOf(second, "Window", "New Window"), "a second window shows the menu as well");
    const char *later = "[{\"title\":\"File\",\"items\":[{\"title\":\"Open\",\"id\":\"open\",\"key\":\"cmd+o\"}]}]";
    check(sp_menu_bar_set(later, &error) && !error, "a later menu is set");
    check(barCount(first) == 1 && barCount(second) == 1 && itemOf(first, "File", "Open") && itemOf(second, "File", "Open") &&
              !itemOf(first, "Soksak", "Settings…"),
        "the later menu replaces the bar of each window");
    check(!accelerate(first, GDK_KEY_comma, GDK_CONTROL_MASK) && accelerate(second, GDK_KEY_o, GDK_CONTROL_MASK) && selectedAre("open"),
        "the keys of the replaced menu leave the window, and the keys of the later menu run");
    check(contentBelowBar(first, entry), "GTK lays out the content below the replaced bar");

    check(refused(first, "{", "the menu is no JSON document"), "a text that is no JSON document is refused");
    check(refused(first, "{}", "the menu is no array"), "a menu that is no array is refused");
    check(refused(first, "[{\"items\":[]}]", "menu 0 has no title"), "a menu without a title is refused");
    check(refused(first, "[{\"title\":\"File\",\"items\":[{\"title\":\"Open\",\"id\":\"open\",\"key\":\"cmd+\"}]}]",
              "the key \"cmd+\" has no key"),
        "a key without its key is refused");
    check(refused(first, "[{\"title\":\"File\",\"items\":[{\"title\":\"Open\",\"id\":\"open\",\"key\":\"super+o\"}]}]",
              "the key \"super+o\" has the unknown modifier \"super\""),
        "a key with an unknown modifier is refused");
    check(refused(first, "[{\"title\":\"File\",\"items\":[{\"title\":\"Open\",\"id\":\"open\",\"key\":\"cmd+Nothing\"}]}]",
              "the key \"cmd+Nothing\" names no key of GDK"),
        "a key that GDK does not know is refused");
    check(refused(first, "[{\"title\":\"Edit\",\"items\":[{\"title\":\"Find\",\"edit\":\"find\"}]}]", "the unknown edit command \"find\""),
        "an unknown edit command is refused");
    check(refused(first, "[{\"title\":\"Edit\",\"items\":[{\"title\":\"Find\",\"id\":\"find\",\"edit\":\"copy\"}]}]",
              "item 0 of menu 0 has both id and edit"),
        "an item of two actions is refused");
    check(refused(first, "[{\"title\":\"Edit\",\"items\":[{\"title\":\"Find\",\"link\":\"find\"}]}]", "item 0 of menu 0 has the unknown member \"link\""),
        "an unknown member of an item is refused");
    check(itemOf(first, "File", "Open") && accelerate(first, GDK_KEY_o, GDK_CONTROL_MASK) && selectedAre("open"),
        "a refused menu keeps the menu that the library held");

    gtk_widget_destroy(GTK_WIDGET(first));
    check(sp_menu_bar_set(menus, &error) && !error && barCount(second) == 1 && itemOf(second, "Soksak", "Settings…"),
        "a menu set after the destroy of a window shows in the windows that remain");
    check(main_sp_menu_bar_set(later, &error) && !error && itemOf(second, "File", "Open"), "main_sp_menu_bar_set sets the menu");
    gtk_widget_destroy(GTK_WIDGET(second));
    g_string_free(selected, TRUE);
    mainWindowEnd();
    return failures ? 1 : 0;
}
