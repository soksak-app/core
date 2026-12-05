#pragma once

#include <stdbool.h>

// The notification server of the desktop (docs/spec/plugins.md#tab-reports): the service org.freedesktop.Notifications of the session
// bus (the Desktop Notifications Specification), which every desktop provides and which shows a notification of any client. The
// specification has no authorization, so the module reports the authorization authorized. event receives a JSON string on the
// thread of the default GLib main context.
//   {"type":"state","authorization":"authorized","error":null|"<last failure>"}
//   {"type":"posted","identifier":"<notification identifier>"}    the notification server accepted the notification
//   {"type":"activated","identifier":"<notification identifier>"} the person clicked the notification (its action default)
typedef void (*sp_notification_event)(void *context, const char *json);

// Connects to the session bus, subscribes to the signals ActionInvoked and NotificationClosed of the notification server, and
// reports the state once as a state event in a later iteration of the default GLib main context. Returns NULL on success and the
// reason on failure: a second call, or a session bus that is not reachable. Call it on the thread of the default GLib main context.
const char *sp_notifications_start(sp_notification_event event, void *context);

// Posts the notification with identifier, replacing an earlier notification with the same identifier (the replaces_id of Notify).
// A failure of the server is reported as a state event with the failure. Call it on the thread of the default GLib main context.
void sp_notifications_post(const char *identifier, const char *title, const char *body);

// Removes the notification with identifier (CloseNotification). Call it on the thread of the default GLib main context.
void sp_notifications_remove(const char *identifier);

// Diagnostics only. Passes the notifications that the host posted and the server has not closed to done, in a later iteration of the
// default GLib main context, as the JSON [{"identifier","title","body"}]: the specification has no method that lists the shown
// notifications, so the module keeps them from the answers of Notify and the signal NotificationClosed.
void sp_notifications_delivered(void (*done)(void *context, const char *json), void *context);
