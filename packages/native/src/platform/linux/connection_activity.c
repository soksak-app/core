// The connection activity of Linux (connection_activity.h). macOS lowers the scheduling of an application that no person uses (App
// Nap) unless it holds a user-initiated activity; the Linux kernel schedules a process by its own priority and its cgroup whether
// or not a window of it is active or shown, and no interface of the desktop lowers the scheduling of a background application. A
// held connection therefore needs no call of the system: the module keeps the state and records each change, so the records of a
// host on Linux and on macOS hold the same changes.
#include "connection_activity.h"

#include <glib.h>
#include "event_ring.h"

static GMutex lock;
static bool activityHeld;

void sp_connection_activity_hold(bool held) {
    g_mutex_lock(&lock);
    if (held != activityHeld) {
        activityHeld = held;
        // The record follows the change under the lock, so the records of the changes keep their order.
        sp_event(SP_CLASS_LIFECYCLE, SP_EVENT_INFO, "native.connection.activity", held ? "{\"held\":true}" : "{\"held\":false}");
    }
    g_mutex_unlock(&lock);
}

bool sp_connection_activity_held(void) {
    g_mutex_lock(&lock);
    bool held = activityHeld;
    g_mutex_unlock(&lock);
    return held;
}
