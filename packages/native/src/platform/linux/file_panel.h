#pragma once

#include <stdbool.h>
#include <stdint.h>

// The folder panel and the save panel of the gpuikit host on Linux (docs/spec/hosts.md#dialog-parent): a GtkFileChooserNative,
// which shows the file chooser of the desktop through the file chooser portal when GTK uses the portals and the file chooser dialog
// of GTK otherwise, modal and transient for a foreign top-level window, the X window of a GPUI window, through the parent that
// sp_foreign_top_parent makes on it (foreign_top.h). The file chooser of GPUI on Linux asks only the file chooser portal, with a
// fixed title, for the window that holds the keyboard, and fails where no portal runs (prompt_for_paths and prompt_for_new_path of
// gpui-pre-linux 0.3.15), so it misses the title of the folder panel and the window of the request.
//
// A panel shows without a nested main loop and returns at once; the response of the person releases the parent and calls answered
// once on the worker (main_thread_linux.h) with the context, the chosen path and the error. The path is NULL for a cancel, and the
// error is NULL unless the chosen location has no file path or the release of the parent failed; the library lends both texts for
// the call. Call the functions without the main_ prefix on the thread that runs the default GLib main context.
typedef void (*sp_file_panel_answered)(void *context, const char *path, const char *error);

// Shows the folder panel with title for top, which lets the person create a folder. Returns false, calls answered never and sets
// *error to a text that the caller frees with free when the library makes no parent for top.
bool sp_file_panel_choose_folder(uint32_t top, const char *title, sp_file_panel_answered answered, void *context, char **error);

// Shows the save panel for top with the file name name in the folder directory, or in the folder that GTK chooses when directory is
// NULL. The panel asks before it chooses an existing file, as the save panel of macOS does. Returns false, calls answered never and
// sets *error to a text that the caller frees with free when the library makes no parent for top or the panel does not open
// directory.
bool sp_file_panel_save(uint32_t top, const char *name, const char *directory, sp_file_panel_answered answered, void *context,
    char **error);

// The panels on the thread that runs the default GLib main context, for the framework adapter.
bool main_sp_file_panel_choose_folder(uint32_t top, const char *title, sp_file_panel_answered answered, void *context, char **error);
bool main_sp_file_panel_save(uint32_t top, const char *name, const char *directory, sp_file_panel_answered answered, void *context,
    char **error);
