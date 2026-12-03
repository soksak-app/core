#include "host_api_notifications.h"

#include "host_callbacks.h"
#include "main_thread_linux.h"
#include "notifications.h"

// The callback runs its host function on the worker, and the native calls run on the main thread (main_thread_linux.h).
typedef struct {
    void *context;
    const char *json;
} notificationEvent;

static void eventOnWorker(void *context) {
    notificationEvent *event = context;
    sp_host_callback_notification_event((uintptr_t)event->context, (char *)event->json);
}

static void notificationEventBridge(void *context, const char *json) {
    notificationEvent event = {context, json};
    hostRunOnWorker(eventOnWorker, &event);
}

static void start(void *context) { *(const char **)context = sp_notifications_start(notificationEventBridge, NULL); }

const char *startNotifications(void) {
    const char *failure = NULL;
    hostRunOnMain(start, &failure);
    return failure;
}

typedef struct {
    const char *identifier;
    const char *title;
    const char *body;
} notificationPost;

static void post(void *context) {
    notificationPost *call = context;
    sp_notifications_post(call->identifier, call->title, call->body);
}

void main_sp_notifications_post(const char *identifier, const char *title, const char *body) {
    notificationPost call = {identifier, title, body};
    hostRunOnMain(post, &call);
}

static void removeNotification(void *context) { sp_notifications_remove(context); }

void main_sp_notifications_remove(const char *identifier) { hostRunOnMain(removeNotification, (void *)identifier); }
