// Checks the application menu and the main window on Linux (window_facts.h): the menu is the GtkMenuBar of the main window, reported
// with the titles and the keys of its items in the host.menu format; an item is performed by its menu and its title in the menu bar
// of the requested window; and the main window is the active window, or without one the frontmost window of the application in the
// stacking order of the X server. The host API answers the same as the functions.
#include <stdio.h>
#include <string.h>
#include "host_api_dock.h"
#include "input_virtual.h"
#include "support/event_wait.h"
#include "support/main_window.h"
#include "window_facts.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static int activations;
static void activated(GtkMenuItem *item, gpointer data) {
    (void)item;
    (void)data;
    activations++;
}

// Adds an item to menu with the mnemonic label, the accelerator key with mods (0 for none), and the activate handler when acts.
static GtkWidget *addItem(GtkWidget *menu, GtkAccelGroup *group, const char *label, guint key, GdkModifierType mods, bool acts) {
    GtkWidget *item = gtk_menu_item_new_with_mnemonic(label);
    if (key) gtk_widget_add_accelerator(item, "activate", group, key, mods, GTK_ACCEL_VISIBLE);
    if (acts) g_signal_connect(item, "activate", G_CALLBACK(activated), NULL);
    gtk_menu_shell_append(GTK_MENU_SHELL(menu), item);
    return item;
}

static GtkWidget *addMenu(GtkWidget *bar, const char *label) {
    GtkWidget *top = gtk_menu_item_new_with_mnemonic(label);
    GtkWidget *menu = gtk_menu_new();
    gtk_menu_item_set_submenu(GTK_MENU_ITEM(top), menu);
    gtk_menu_shell_append(GTK_MENU_SHELL(bar), top);
    return menu;
}

// GTK sets the mapped state of a widget when it asks the X server to map it, and emits map-event when the server reports the map,
// after which the stacking order of the server holds the window.
static gboolean mapEvent(GtkWidget *widget, GdkEvent *event, gpointer data) {
    (void)widget;
    (void)event;
    *(bool *)data = true;
    return FALSE;
}

static bool mapped(void *flag) { return *(bool *)flag; }

// A shown window of the application at x, y; with a menu bar above its content when bar is true, as a framework builds it.
static GtkWindow *window(int x, int y, bool bar) {
    GtkWindow *made = GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    gtk_window_move(made, x, y);
    gtk_window_set_default_size(made, 300, 200);
    GtkWidget *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_container_add(GTK_CONTAINER(made), box);
    if (bar) {
        GtkAccelGroup *group = gtk_accel_group_new();
        gtk_window_add_accel_group(made, group);
        GtkWidget *menuBar = gtk_menu_bar_new();
        GtkWidget *file = addMenu(menuBar, "_File");
        addItem(file, group, "_New Window", GDK_KEY_n, GDK_CONTROL_MASK, true);
        gtk_menu_shell_append(GTK_MENU_SHELL(file), gtk_separator_menu_item_new());
        addItem(file, group, "Close", 0, 0, false);
        GtkWidget *view = addMenu(menuBar, "_View");
        addItem(view, group, "Zoom In", GDK_KEY_plus, GDK_CONTROL_MASK, true);
        addItem(view, group, "Toggle Full Screen", GDK_KEY_F11, 0, true);
        addItem(view, group, "Mixed", GDK_KEY_k, GDK_CONTROL_MASK | GDK_SHIFT_MASK | GDK_MOD1_MASK, true);
        addItem(view, group, "Super", GDK_KEY_s, GDK_SUPER_MASK, true);
        GtkWidget *toggle = gtk_check_menu_item_new_with_label("Status Bar");
        gtk_menu_shell_append(GTK_MENU_SHELL(view), toggle);
        g_object_unref(group);
        gtk_box_pack_start(GTK_BOX(box), menuBar, FALSE, FALSE, 0);
    }
    bool *shown = g_new0(bool, 1);
    g_object_set_data_full(G_OBJECT(made), "mapped", shown, g_free);
    g_signal_connect(made, "map-event", G_CALLBACK(mapEvent), shown);
    gtk_widget_show_all(GTK_WIDGET(made));
    eventWait("the map of the window by the X server", mapped, shown);
    return made;
}

static bool mainWindowIs(void *expected) { return sp_app_main_window() == expected; }

int main(int argc, char **argv) {
    mainWindowStart(&argc, &argv);
    check(sp_app_main_window() == NULL, "an application without a shown window has no main window");
    char *none = sp_menu_items();
    check(none && strcmp(none, "[]") == 0, "an application without a main window has an empty menu");
    sp_facts_free(none);

    GtkWindow *menus = window(40, 40, true);
    GtkWindow *plain = window(80, 80, false);
    check(!gtk_window_is_active(menus) && !gtk_window_is_active(plain), "no window of the check is active");
    check(sp_app_main_window() == plain, "without an active window the frontmost window is the main window");
    gdk_window_raise(gtk_widget_get_window(GTK_WIDGET(menus)));
    // The X server applies the raise in the order of the requests of GDK, which the reads of the library see after the flush.
    gdk_display_sync(gdk_display_get_default());
    eventWait("the raised window as the main window", mainWindowIs, menus);
    check(sp_app_main_window() == menus, "the raised window is the main window");
    check(main_sp_app_main_window() == (uintptr_t)menus, "main_sp_app_main_window answers the main window");

    char *items = sp_menu_items();
    const char *expected = "[{\"title\":\"File\",\"items\":[{\"title\":\"New Window\",\"key\":\"cmd+n\"},{\"title\":\"Close\",\"key\":\"\"}]},"
                           "{\"title\":\"View\",\"items\":[{\"title\":\"Zoom In\",\"key\":\"cmd++\"},"
                           "{\"title\":\"Toggle Full Screen\",\"key\":\"F11\"},{\"title\":\"Mixed\",\"key\":\"opt+shift+cmd+k\"},"
                           "{\"title\":\"Super\",\"key\":\"\"},{\"title\":\"Status Bar\",\"key\":\"\"}]}]";
    bool same = items && strcmp(items, expected) == 0;
    if (!same) fprintf(stderr, "the menu is %s\n", items ? items : "(none)");
    check(same, "the menu of the main window is reported with the titles and keys of its items, without separators");
    sp_facts_free(items);
    char *hostItems = main_sp_menu_items();
    check(hostItems && strcmp(hostItems, expected) == 0, "main_sp_menu_items answers the menu of the main window");
    sp_facts_free(hostItems);

    // The virtual key window is the active window, so it is the main window although another window stands in front of it.
    check(sp_input_virtual_enter(plain), "the window without a menu bar becomes the virtual key window");
    check(sp_app_main_window() == plain, "the active window is the main window");
    char *plainItems = sp_menu_items();
    check(plainItems && strcmp(plainItems, "[]") == 0, "a main window without a menu bar has an empty menu");
    sp_facts_free(plainItems);
    sp_input_virtual_end("application_menu_test");

    check(sp_menu_select(menus, "View", "Zoom In") == NULL && activations == 1, "a menu item is performed by its menu and title");
    check(main_sp_menu_select((uintptr_t)menus, "File", "New Window") == NULL && activations == 2,
        "main_sp_menu_select performs a menu item");
    check(sp_menu_select(menus, "View", "Status Bar") == NULL, "a check item is performed by the handler of its class");
    const char *missingItem = sp_menu_select(menus, "View", "Missing");
    const char *missingMenu = sp_menu_select(menus, "Missing", "Zoom In");
    const char *noAction = sp_menu_select(menus, "File", "Close");
    check(missingItem && strcmp(missingItem, "menu item is missing") == 0, "an unknown item is rejected");
    check(missingMenu && strcmp(missingMenu, "menu is missing") == 0, "an unknown menu is rejected");
    check(noAction && strcmp(noAction, "menu item has no action") == 0 && activations == 2, "an item without a handler is rejected");
    const char *noBar = sp_menu_select(plain, "View", "Zoom In");
    check(noBar && strcmp(noBar, "the window has no menu bar") == 0, "a window without a menu bar performs no item");
    const char *noWindow = sp_menu_select(NULL, "View", "Zoom In");
    check(noWindow && strcmp(noWindow, "menu action window is missing") == 0, "a selection without a window is rejected");
    check(!gtk_window_is_active(menus) && !gtk_window_is_active(plain), "a selection activates no window");

    gtk_widget_destroy(GTK_WIDGET(plain));
    gtk_widget_destroy(GTK_WIDGET(menus));
    check(sp_app_main_window() == NULL, "the main window ends with the windows");
    mainWindowEnd();
    return failures ? 1 : 0;
}
