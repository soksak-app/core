// Records the activity of the application and of its windows as events of the ring of the process
// (docs/spec/logging.md#entrances).
#pragma once
#include <stdbool.h>

// Installs the observers of the active state of the application, of the focus and the iconified state of its windows, of the
// screen and of the keymap. The active state is judged at each focus change of a GtkWindow and of the foreign top-level window
// of a container window (sp_window_foreign_top), such as the window of GPUI, whose focus changes the observers select at the map of
// that GtkWindow (source `activity.top_focus`). Each change is one event `native.app.<kind>`, `native.window.<kind>`, `native.screen.changed` or
// `native.input.source_changed` at the level info. The observers of the screen and of the keymap start when GDK sets the default
// display, or at once when it is open. A second call installs nothing more. Call it on the thread of the default GLib
// main context.
void sp_observe_activity(void);

// Whether the observer of the activation of the application is installed: the focus, unmap and map hooks of the toplevels and the
// counter `activity.app.activated` that counts each activation, whatever the policy of the events. This query installs nothing. A
// zero count is evidence only when it returns true. Any thread may call it.
bool sp_activity_activation_registered(void);
