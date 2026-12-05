#pragma once

// Checks at the start of the host, after the framework opened its display, that the default GdkDisplay is a GdkX11Display
// (docs/spec/hosts.md#x11-display). Returns NULL when it is, and otherwise an error that names the display type that it found, or
// that no display is open, which the caller frees with free. Call it on the thread that runs the default GLib main context.
char *sp_x11_display_check(void);

// sp_x11_display_check for the language host libraries, which run it on the thread of the default main context
// (main_thread_linux.h).
char *main_sp_x11_display_check(void);
