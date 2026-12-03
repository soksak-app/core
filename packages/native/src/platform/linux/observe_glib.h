#pragma once

// The GLib entrances of the one entrance of the native library (observe.h): the registrations that take GLib and GIO objects and
// callbacks. observe.h holds the C part, which the host API declares. Each registration records the event
// `native.observe.registered` (or `native.observe.failed` at the level error when it is refused) and counts each delivery by the name
// of its source before it calls the handler. The sources and subscriptions belong to the default GLib main context, whose thread runs
// the handlers.
#include <gio/gio.h>
#include <glib-unix.h>
#include "observe.h"

// Subscribes handler to the D-Bus signal of connection that matches sender, interface, member and path (NULL matches any), as
// g_dbus_connection_signal_subscribe does. Returns the subscription identifier, which g_dbus_connection_signal_unsubscribe removes, or
// 0 after the event `native.observe.failed` when the connection or the handler is missing. Call it on the thread of the default
// main context, which then runs the handler.
guint sp_observe_dbus_signal(const char *source, sp_observe_mode mode, GDBusConnection *connection, const char *sender,
    const char *interface, const char *member, const char *path, GDBusSignalCallback handler, gpointer data);

// Attaches a source for condition on the file descriptor fd to the default main context, as g_unix_fd_source_new does; target names
// what the descriptor reports. Returns the source, which g_source_destroy removes and g_source_unref releases, or NULL after the
// event `native.observe.failed` when the handler is missing or fd is negative.
GSource *sp_observe_fd(const char *source, sp_observe_mode mode, int fd, GIOCondition condition, const char *target,
    GUnixFDSourceFunc handler, gpointer data);

// Creates a deadline on the default main context: a source that runs handler once at each time that the caller sets with
// g_source_set_ready_time, on the clock of g_get_monotonic_time, and then waits until the caller sets the next time; target names
// what the deadline waits for. The source starts without a time. Returns the source, which g_source_destroy removes and
// g_source_unref releases, or NULL after the event `native.observe.failed` when the handler is missing.
GSource *sp_observe_deadline(const char *source, sp_observe_mode mode, const char *target, void (*handler)(gpointer data),
    gpointer data);

// Installs a poll function on the default main context that calls the poll function installed before it. before runs on the thread
// of the context before each poll with the timeout of the poll, and after runs when that poll returns; a poll whose timeout is not 0
// may wait, and waits counts those polls and wakes their returns. One installation exists per process. Returns false after the event
// `native.observe.failed` when a function is missing or the poll function is already installed.
bool sp_observe_main_poll(const char *waits, const char *wakes, sp_observe_mode mode, void (*before)(gint timeout),
    void (*after)(gint timeout));
