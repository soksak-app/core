#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

// Host-facing native operations; callback contexts are integer tokens, never Go pointers.
// Installs the Dock menu of the application identifier, whose new window item has the title newWindowTitle, which the host takes
// from its menu table (docs/spec/host-contract.md#application-menu), and delivers the host callback dock_new_window on the
// worker. Returns NULL on success, or an error text that the caller frees with free. On macOS the Dock menu belongs to the bundle
// that runs, which the system knows by its identifier, so the identifier is not read; on Linux the identifier names the desktop
// entry and the name on the session bus of the launcher actions (docs/spec/hosts.md#launcher-actions), whose application also
// delivers the address of each deep link of the desktop through the host callback deep_link_opened on the worker
// (docs/spec/hosts.md#linux-deep-links). The library of macOS delivers no deep_link_opened.
char *installDockMenu(const char *identifier, const char *newWindowTitle);
char *main_sp_dock_items(void);
char *main_sp_menu_items(void);
char *main_sp_preferred_language(void);
const char *main_sp_menu_select(uintptr_t window, const char *menu, const char *title);
uintptr_t main_sp_app_main_window(void);
bool main_sp_dock_select(const char *title);
