#pragma once

// Allows only the X11 backend of GDK (docs/spec/hosts.md#x11-display). GDK reads the allowed backends when it opens a display, so
// a host calls it at its start, before its framework initializes GTK; a call after GTK opened its display changes nothing. Any
// thread may call it: it only stores the name of the backend, and no main context runs before GTK initializes.
void sp_x11_display_select(void);

// Checks at the start of the host, after the framework opened its display, that the default GdkDisplay is a GdkX11Display
// (docs/spec/hosts.md#x11-display). Returns NULL when it is, and otherwise an error that names the display type that it found, or
// that no display is open, which the caller frees with free. Call it on the thread that runs the default GLib main context.
char *sp_x11_display_check(void);

// sp_x11_display_check for the language host libraries, which run it on the thread of the default main context
// (main_thread_linux.h).
char *main_sp_x11_display_check(void);
