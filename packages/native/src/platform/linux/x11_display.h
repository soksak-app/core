#pragma once

#include <stdbool.h>

// Allows only the X11 backend of GDK (docs/spec/hosts.md#x11-display). GDK reads the allowed backends when it opens a display, so
// a host calls it at its start, before its framework initializes GTK; a call after GTK opened its display changes nothing. Any
// thread may call it: it only stores the name of the backend, and no main context runs before GTK initializes.
void sp_x11_display_select(void);

// Checks at the start of the host, after the framework opened its display, that the default GdkDisplay is a GdkX11Display
// (docs/spec/hosts.md#x11-display). Returns NULL when it is, and otherwise an error that names the display type that it found, or
// that no display is open, which the caller frees with free. Call it on the thread that runs the default GLib main context.
char *sp_x11_display_check(void);

// Starts GTK on the X11 display for a framework that does not start GTK, the gpuikit host (docs/spec/hosts.md#x11-display): selects
// the X11 backend (sp_x11_display_select), initializes GTK without arguments and checks the default display
// (sp_x11_display_check). Returns false and sets *error to a text that the caller frees with free when GTK opens no display or the
// display is not an X11 display. Call it once on the thread that then runs the default GLib main context (main_context.h).
bool sp_x11_display_start(char **error);

// sp_x11_display_check for the language host libraries, which run it on the thread of the default main context
// (main_thread_linux.h).
char *main_sp_x11_display_check(void);

// sp_x11_display_start for the framework adapter, on the thread that runs the default GLib main context.
bool main_sp_x11_display_start(char **error);
