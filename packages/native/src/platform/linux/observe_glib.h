#pragma once

// The GLib entrances of the one entrance of the native library (observe.h): the registrations that take GLib, GIO, GObject and GDK
// objects and callbacks. observe.h holds the C part, which the host API declares. Each registration records the event
// `native.observe.registered` (or `native.observe.failed` at the level error when it is refused) and counts each delivery by the name
// of its source before it calls the handler. The sources and subscriptions belong to the default GLib main context, whose thread runs
// the handlers.
#include <gdk/gdk.h>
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

// Connects handler to the signal of instance (a name with an optional detail, as g_signal_connect_data takes it) with flags, and
// counts each emission that reaches the handler before it calls the handler with the arguments of the signal and data. Returns the
// handler identifier, which g_signal_handler_disconnect removes, or 0 after the event `native.observe.failed` when the instance, the
// signal or the handler is missing. The handler runs on the thread that emits the signal.
gulong sp_observe_signal(const char *source, sp_observe_mode mode, gpointer instance, const char *signal, GCallback handler,
    gpointer data, GConnectFlags flags);

// Adds hook as an emission hook of the signal of type, as g_signal_add_emission_hook does, so hook sees each emission of the signal
// on every instance of type, and counts each call of hook. The hook stays for the life of the process. Returns false after the
// event `native.observe.failed` when the type has no such signal, the signal takes no hooks or the hook is missing.
bool sp_observe_emission_hook(const char *source, sp_observe_mode mode, GType type, const char *signal, GSignalEmissionHook hook,
    gpointer data);

// Adds filter to the GDK window window, as gdk_window_add_filter does, so filter sees each event of the X server for that window
// before GDK translates it, and counts each call of filter. The filter stays for the life of the process. target names what the
// filter reads. Returns false after the event `native.observe.failed` when the window or the filter is missing. Call it on the
// thread of the default main context, which then runs the filter.
bool sp_observe_gdk_filter(const char *source, sp_observe_mode mode, GdkWindow *window, const char *target, GdkFilterFunc filter,
    gpointer data);
