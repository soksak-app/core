#include "secret.h"

#include <json-glib/json-glib.h>
#include <libsecret/secret.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "application_log.h"

// A secret is one item of the Secret Service of the session bus (org.freedesktop.secrets), which libsecret reaches. The item has
// the schema app.soksak.Secret with the attributes service and account, which name it as the service and the account name a
// generic password of the macOS keychain, and it is stored in the default collection of the service. The calls run on the calling
// thread: each synchronous call of libsecret runs a main context of its own until the service answers, so a call on the main
// thread would hold every callback of the main thread for that wait, and the item is written with no prompt of the person when
// the default collection is unlocked. Each result is a copy from malloc of the text of json-glib, which the caller frees with free.

static const SecretSchema schema = {
    "app.soksak.Secret",
    SECRET_SCHEMA_NONE,
    {
        {"service", SECRET_SCHEMA_ATTRIBUTE_STRING},
        {"account", SECRET_SCHEMA_ATTRIBUTE_STRING},
        {NULL, 0},
    },
    0, NULL, NULL, NULL, NULL, NULL, NULL, NULL,
};

static char *reply(const char *status, const char *member, const char *value) {
    JsonBuilder *builder = json_builder_new();
    json_builder_begin_object(builder);
    json_builder_set_member_name(builder, "status");
    json_builder_add_string_value(builder, status);
    if (member) {
        json_builder_set_member_name(builder, member);
        json_builder_add_string_value(builder, value);
    }
    json_builder_end_object(builder);
    JsonNode *root = json_builder_get_root(builder);
    char *json = json_to_string(root, FALSE);
    json_node_unref(root);
    g_object_unref(builder);
    char *text = strdup(json);
    g_free(json);
    if (!text) {
        fprintf(stderr, "error: secret: no memory for a result\n");
        abort();
    }
    return text;
}

// Names the account and the reason, and never the value, so the error reaches the log without the secret.
static char *errorResult(const char *account, const char *reason) {
    char *text = account ? g_strdup_printf("secret service account %s: %s", account, reason) : g_strdup(reason);
    sp_log_error("secret", text);
    char *result = reply("error", "error", text);
    g_free(text);
    return result;
}

static char *failed(const char *account, GError *error) {
    char *result = errorResult(account, error->message);
    g_error_free(error);
    return result;
}

char *sp_secret_set(const char *service, const char *account, const unsigned char *value, size_t length) {
    if (!service || !account) return errorResult(NULL, "the secret service or account is missing");
    if (!value && length) return errorResult(account, "the value is missing");
    SecretValue *secret = secret_value_new((const gchar *)value, (gssize)length, "application/octet-stream");
    char *label = g_strdup_printf("%s %s", service, account);
    GError *error = NULL;
    gboolean stored = secret_password_store_binary_sync(&schema, SECRET_COLLECTION_DEFAULT, label, secret, NULL, &error, "service",
        service, "account", account, NULL);
    g_free(label);
    secret_value_unref(secret);
    if (!stored) return failed(account, error);
    return reply("ok", NULL, NULL);
}

char *sp_secret_get(const char *service, const char *account) {
    if (!service || !account) return errorResult(NULL, "the secret service or account is missing");
    GError *error = NULL;
    SecretValue *secret = secret_password_lookup_binary_sync(&schema, NULL, &error, "service", service, "account", account, NULL);
    if (error) return failed(account, error);
    if (!secret) return reply("absent", NULL, NULL);
    gsize length = 0;
    const gchar *bytes = secret_value_get(secret, &length);
    char *encoded = g_base64_encode((const guchar *)bytes, length);
    secret_value_unref(secret);
    char *result = reply("ok", "value", encoded);
    g_free(encoded);
    return result;
}

char *sp_secret_delete(const char *service, const char *account) {
    if (!service || !account) return errorResult(NULL, "the secret service or account is missing");
    GError *error = NULL;
    // secret_password_clear_sync answers FALSE without an error when no item matched, which is the delete of a missing item.
    secret_password_clear_sync(&schema, NULL, &error, "service", service, "account", account, NULL);
    if (error) return failed(account, error);
    return reply("ok", NULL, NULL);
}
