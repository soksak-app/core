#pragma once

#include <stdbool.h>

// The actions of the application in the launcher of the desktop, the Linux counterpart of the Dock menu of macOS
// (docs/spec/hosts.md#linux-state). The desktop entry of the application lists the actions in its key Actions and marks the entry
// DBusActivatable (Desktop Entry Specification, Additional applications actions and D-Bus Activation), so a launcher runs an action
// with the method ActivateAction of the interface org.freedesktop.Application on the session bus under the application identifier.
// A GApplication of GIO under that identifier answers the method with its action of the same name.

// installDockMenu, main_sp_dock_items and main_sp_dock_select of host_api_dock.h run sp_launcher_install, sp_launcher_items and
// sp_launcher_select on the thread of the default GLib main context (main_thread_linux.h), from any thread.

// Registers a GApplication under identifier on the session bus with the action new-window, whose activation calls the host callback
// dock_new_window on the worker, and whose signal open delivers each address of the Open calls of the deep links through the host
// callback deep_link_opened on the worker, in the order of the call (docs/spec/hosts.md#linux-deep-links), and writes the desktop
// entry `applications/<identifier>.desktop`, which gives the action the title newWindowTitle that the host takes from its menu
// table, and the D-Bus service file `dbus-1/services/<identifier>.service` in the data folder of the user (g_get_user_data_dir,
// $XDG_DATA_HOME), so the session bus starts the application for an action while it does not run.
// Returns NULL on success, or an error text that the caller frees with free, after an error record of the place dock menu, when
// identifier is not a valid application identifier, newWindowTitle is missing, empty or not UTF-8, the launcher is already
// installed, no session bus is reachable, the registration fails or a file cannot be written. When another process of the session
// owns identifier, the actions and the deep links go to that process, and the library stores an info record that names it. Call it
// on the thread of the default GLib main context.
char *sp_launcher_install(const char *identifier, const char *newWindowTitle);

// The titles of the actions of the desktop entry that sp_launcher_install wrote, in the order of its key Actions, as a JSON array
// that the caller frees with free: the names that a launcher shows. An empty array before the installation. Returns NULL, after an
// error record of the place dock menu, when the entry cannot be read. Call it on the thread of the default GLib main context.
char *sp_launcher_items(void);

// Runs the action of the desktop entry whose title is title, as a launcher runs it: the method ActivateAction of
// org.freedesktop.Application under the application identifier, which returns before the action runs. A failure of the call is an
// error record of the place dock menu. Returns false, after an error record, when the entry has no action with that title. Call it
// on the thread of the default GLib main context.
bool sp_launcher_select(const char *title);
