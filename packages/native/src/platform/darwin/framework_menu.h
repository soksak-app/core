#pragma once

#include <stdbool.h>
#include <stdint.h>

// The application menu that the gpuikit framework adapter builds from the menus of the language host library
// (docs/spec/hosts.md#gpuikit-host). The adapter creates a bar, adds its menus in order and the items of each menu after it, and
// installs the bar as the main menu of the application. An item of the host carries a number of the adapter, and choosing the
// item calls the selection function of its bar with that number on the main thread. Each function runs on the main thread. A
// call on another thread, a missing bar, title or address, an unknown role and an item before the first menu return false, set
// *failure to the reason, a text that the caller frees with free, and change nothing; a call that succeeds sets *failure to NULL.

// The modifier bits of the key of an item of the host.
enum {
    SP_FRAMEWORK_MENU_COMMAND = 1 << 0,
    SP_FRAMEWORK_MENU_SHIFT = 1 << 1,
    SP_FRAMEWORK_MENU_CONTROL = 1 << 2,
    SP_FRAMEWORK_MENU_OPTION = 1 << 3,
};

// Creates an empty bar whose items of the host call selected with context and the number of the item. The caller installs the bar
// or discards it.
bool sp_framework_menu_bar_create(void (*selected)(void *context, uint64_t item), void *context, void **bar, char **failure);
// Adds a menu with the title to the end of the bar; the items that follow go to this menu.
bool sp_framework_menu_bar_add_menu(void *bar, const char *title, char **failure);
// Adds a separator to the last menu.
bool sp_framework_menu_bar_add_separator(void *bar, char **failure);
// Adds an item of the host to the last menu. key is the key equivalent, or NULL for an item without a key, and modifiers holds
// the SP_FRAMEWORK_MENU bits of the key; a modifier without a key is refused.
bool sp_framework_menu_bar_add_item(void *bar, const char *title, const char *key, uint32_t modifiers, uint64_t item,
    char **failure);
// Adds an item of AppKit to the last menu: about, hide, hide-others, show-all, close-window, undo, redo, cut, copy, paste,
// select-all, fullscreen and bring-all-to-front send their standard action to the responder chain, and services holds the services
// menu that the system fills. title is the title of the item, or NULL for an item without a title.
bool sp_framework_menu_bar_add_role(void *bar, const char *role, const char *title, char **failure);
// Installs the bar as the main menu of the application and releases the bar of the caller; the application keeps the menu and the
// selection function of its items until another bar is installed. A refused install keeps the bar of the caller.
bool sp_framework_menu_bar_install(void *bar, char **failure);
// Releases a bar that is not installed.
void sp_framework_menu_bar_discard(void *bar);
