#pragma once

#include <gtk/gtk.h>
#include <stdbool.h>

// The application menu of the gpuikit host on Linux (docs/spec/hosts.md#linux-state): GPUI keeps the menus of the application on
// Linux without showing them, so the library shows the menu of the host as a GtkMenuBar at the top of the box of each attached
// window, the composition windows (composition_window.h), and builds one bar and one accelerator group for each window. The
// library holds one menu, which a later set replaces in every attached window. Call every function on the thread that runs the
// default GLib main context.
//
// The menu is a JSON array of menus {"title": text, "items": [item]}, and an item is one of:
// - {"separator": true}: a separator.
// - {"title": text, "id": text, "key": key}: an item of the host. Choosing it or its key delivers the id through the callback
//   menu_selected of host_callbacks.h on the worker, which the library lends for the call.
// - {"title": text, "edit": command, "key": key}: an edit command, one of undo, redo, cut, copy, paste and select-all, on the focus
//   widget of the window. In a WebKitWebView the command runs as an editing command of WebKit; in another widget cut, copy, paste and
//   select-all send the key sequence of the command to the window, which GTK gives the focus widget, and undo and redo do nothing,
//   because GTK 3 has no undo. The keys of cut, copy, paste and select-all show in the item without an accelerator of the window, so
//   GTK gives the key to the focus widget itself; the keys of undo and redo are accelerators of the window.
// - {"title": text, "about": {"name": text, "version": text}}: shows the about dialog of GTK with the name and the version.
// - {"title": text, "key": key}: an item without an action on Linux, shown insensitive with its key.
// The key is optional in each form and has the format of the menu table of the host: the modifiers cmd, ctrl, shift and opt joined
// with + before the key, a character or the GDK name of a key without a character (F11). cmd and ctrl are the control key and opt
// the Alt key. The keys of the host items and of undo and redo are accelerators of the window, which GTK runs while GTK holds the
// keyboard, so the framework binds the keys that GTK does not receive itself.

// Replaces the menu with menus and rebuilds the bar of each attached window. Returns false, keeps the earlier menu and sets *error
// to a text that the caller frees with free when menus is no menu of the form above, naming the fault.
bool sp_menu_bar_set(const char *menus, char **error);

// sp_menu_bar_set on the thread that runs the default GLib main context, for the framework adapter.
bool main_sp_menu_bar_set(const char *menus, char **error);

// Attaches window, whose child is box, to the menu bar: the bar of the menu goes to the top of box now and after each set, until
// window is destroyed.
void sp_menu_bar_attach(GtkWindow *window, GtkBox *box);
