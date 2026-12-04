#pragma once

#include <stdbool.h>

// The quit request of the operating system on Linux is the end of the desktop session (log out, restart, power off), which the
// Inhibit portal of the XDG desktop portal announces to a session monitor with the signal StateChanged and the session state
// Query End. The monitor answers each Query End with QueryEndResponse, which the portal requires within one second, and holds the
// end of the session with an inhibitor of the flag logout while the host saves.
//
// Installs the session monitor (CreateMonitor of org.freedesktop.portal.Inhibit). At each Query End it takes the inhibitor, answers
// the portal and calls request on the thread of the default GLib main context with the sender pid 0 and no sender name, because the
// portal names no process that asked for the end of the session. The host finishes saving and, just before it ends, releases the
// inhibitor with sp_quit_request_answer. Install only once; a second installation returns false, and so does a session bus or a
// portal that refuses the monitor, after an error record of the place quit request. Call it on the thread of the default GLib main
// context.
bool sp_quit_request_install(void (*request)(int senderPid, const char *sender));

// The type (GdkEventType) of the event that GTK handles now (gtk_get_current_event), or -1 without one: a quit that the menu or a key
// accelerator asked for names its event by it. Call it on the thread of the default GLib main context.
int sp_quit_request_event_type(void);

// Hands the texts that the library wrote to a clipboard to the clipboard manager (sp_clipboard_store) and releases the inhibitor of
// a Query End, so the session ends. The host calls it just before it ends, also when no Query End is held, which has no inhibitor
// to release. Call it on the thread of the default GLib main context.
void sp_quit_request_answer(void);

// Keeps the inhibitor of a Query End until the session returns to the state Running, so the session manager shows that the
// application holds the end of the session because a window keeps a modified tab, and the person decides. Does nothing when no
// Query End is held. Call it on the thread of the default GLib main context.
void sp_quit_request_cancel(void);
