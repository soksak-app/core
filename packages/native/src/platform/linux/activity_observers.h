// Records the activity of the application and of its windows as events of the ring of the process
// (docs/spec/logging.md#entrances).
#pragma once

// Installs the observers of the active state of the application, of the focus and the iconified state of its windows, of the
// screen and of the keymap. Each change is one event `native.app.<kind>`, `native.window.<kind>`, `native.screen.changed` or
// `native.input.source_changed` at the level info. A second call installs nothing more. Call it on the thread of the default GLib
// main context.
void sp_observe_activity(void);
