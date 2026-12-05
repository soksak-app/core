#pragma once

#include <stdbool.h>

// The application appearance of Linux is the color scheme that the person chose for the desktop, which the Settings portal of the XDG
// desktop portal holds as the key color-scheme of the namespace org.freedesktop.appearance (0 no preference, 1 dark, 2 light) and
// whose changes it announces with its signal SettingChanged. GTK 3 follows no color scheme by itself, so the portal is the one
// source that the desktops share.

// Reads whether the color scheme of the desktop is dark, and stores it in dark: true for a preference of dark, false for a preference
// of light and for no preference, which the portal reports for the light appearance of the desktop. Returns false, after an error
// record of the place appearance, when dark is NULL, no session bus is reachable, the portal refuses the read or the value is not an
// unsigned integer. Call it on the thread of the default GLib main context.
bool sp_application_appearance_is_dark(bool *dark);

// Registers report for each change of the dark flag of the color scheme (the signal SettingChanged of the Settings portal, so no
// polling). The report runs on the thread of the default GLib main context and receives the flag only when it differs from the flag
// delivered before. Returns false, after an error record of the place appearance, when report is missing, an observer is already
// registered or the color scheme cannot be read. Only one observer is registered at a time.
bool sp_appearance_observe(void (*report)(bool dark));
