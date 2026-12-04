// The secret store of the display session of the Linux test targets and window checks (scripts/platform/linux/session.mjs): the
// session bus of that session has a Secret Service whose default collection exists and is unlocked, so libsecret writes an item
// there without a prompt, reads it back and clears it. The check runs on the session bus that the display run gives the tests in
// DBUS_SESSION_BUS_ADDRESS and starts no bus of its own, so it judges the session that the window checks get.
#define _GNU_SOURCE
#include <libsecret/secret.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static void stop(const char *what, GError *error) {
    fprintf(stderr, "FAIL: %s: %s\n", what, error ? error->message : "no reason");
    exit(1);
}

static const SecretSchema schema = {
    "app.soksak.DisplaySessionCheck",
    SECRET_SCHEMA_NONE,
    {
        {"run", SECRET_SCHEMA_ATTRIBUTE_STRING},
        {NULL, 0},
    },
    0, NULL, NULL, NULL, NULL, NULL, NULL, NULL,
};

int main(void) {
    if (!g_getenv("DBUS_SESSION_BUS_ADDRESS")) stop("the check runs without the session bus of a display session", NULL);
    GError *error = NULL;
    SecretService *service = secret_service_get_sync(SECRET_SERVICE_LOAD_COLLECTIONS, NULL, &error);
    if (!service) stop("the Secret Service of the session bus is not reachable", error);
    SecretCollection *collection =
        secret_collection_for_alias_sync(service, SECRET_COLLECTION_DEFAULT, SECRET_COLLECTION_NONE, NULL, &error);
    if (error) stop("the default collection of the Secret Service cannot be read", error);
    check(collection != NULL, "the Secret Service of the session has a default collection");
    if (!collection) return 1;
    check(!secret_collection_get_locked(collection), "the default collection of the session is unlocked");

    char *run = g_strdup_printf("%d", (int)getpid());
    check(secret_password_store_sync(&schema, SECRET_COLLECTION_DEFAULT, "display session check", "stored value", NULL, &error,
              "run", run, NULL),
        "libsecret writes an item to the default collection without a prompt");
    if (error) stop("the write of the item failed", error);
    char *value = secret_password_lookup_sync(&schema, NULL, &error, "run", run, NULL);
    if (error) stop("the read of the item failed", error);
    check(g_strcmp0(value, "stored value") == 0, "libsecret reads the written value back");
    secret_password_free(value);
    check(secret_password_clear_sync(&schema, NULL, &error, "run", run, NULL), "libsecret clears the item");
    if (error) stop("the clear of the item failed", error);
    value = secret_password_lookup_sync(&schema, NULL, &error, "run", run, NULL);
    if (error) stop("the read of the cleared item failed", error);
    check(value == NULL, "no item remains after the clear");
    g_free(run);
    g_object_unref(collection);
    g_object_unref(service);
    return failures ? 1 : 0;
}
