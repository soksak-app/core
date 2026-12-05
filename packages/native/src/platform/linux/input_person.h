// The diagnostic action of a person on Linux (docs/spec/endpoint.md#diagnostic-builds, docs/spec/hosts.md#linux-state), as the
// function of the same name of the macOS input_person.h. The window handle is the GtkWindow of the framework.
#pragma once

#include <stdbool.h>

// Dispatches in window, through the event function of GDK (window_keyboard.h), the event that GDK gives the application for an
// action of a person at x, y, in pixels from the top left of the content of window: action "press" is a GDK_BUTTON_PRESS and a
// GDK_BUTTON_RELEASE of the left button, "move" a GDK_MOTION_NOTIFY and "scroll" a smooth GDK_SCROLL of four pixels down, each for
// the deepest shown GdkWindow of the window at the point, as GDK routes the event of a person. The library makes the events in
// the process and does not give them as the input of a pointer (input_virtual.h), so they end the open synthetic gestures as an
// action of a person does (docs/spec/exposure.md#named-pointers), and then the widget at the point receives them. No event goes
// to the X server: the pointer of the person does not move. A press is refused unless window is active, the virtual key window or
// the window that the X server focused, because a person's press first gives the focus to the window that it presses.
//
// Returns true after the dispatch. Otherwise returns false and stores in *error a message that the caller frees with free():
// "the window is not shown", "a press of a person reaches only the key window", "action must be press, move or scroll",
// "no widget at the point", the reason that the content of the window has no origin, or "no window or not the main thread".
// Call it on the main thread.
bool sp_input_person(void *window, const char *action, double x, double y, char **error);
