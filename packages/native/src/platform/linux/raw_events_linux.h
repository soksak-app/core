#pragma once

#include <gdk/gdk.h>
#include <stdbool.h>

// The raw events of XInput 2 that the library selects on the root window of the connection of GDK for every master device, which
// the X server sends for each event of a device whatever window has the pointer, the focus or a grab. The X server keeps one
// selection of a client for each window and device, and a selection replaces the earlier one (XISelectEvents), so every module
// of the library selects through this function, which selects the union of the raw events that the modules asked for.

// Adds the raw event types of types, count of them, to the selection of the process and sets *opcode to the major opcode of
// XInput, which the generic events of XInput carry. Returns false and sets *failure to a text that the caller frees with g_free
// when the display of GDK is no X11 display, the X server has no XInput or refuses the selection; the selection then stays as it
// was. Call it on the thread that runs the default GLib main context. GDK has announced its version of XInput 2 to the X server
// already, and the X server refuses a later announcement of a lower version, so the function announces none.
bool sp_raw_events_select(const int *types, int count, int *opcode, char **failure);
