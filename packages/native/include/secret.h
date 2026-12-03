#pragma once

#include <stddef.h>

// The stored item of a secret setting: service and account name the item, and the value is its data
// (docs/spec/settings.md#secret-settings). The item is a generic password of the macOS keychain (secret.m) and an item of the
// Secret Service of the session bus on Linux (secret.c). Calls run on the calling thread.
// Each result is a UTF-8 JSON string that the caller must free(). The status of a result is one of "ok", "absent" and "error".
// set and delete: {status:"ok"} or {status:"error", error}.
// get: {status:"ok", value:<base64 of the bytes>}, {status:"absent"} when no item exists, or {status:"error", error}.
// The error text names the account and the message of the store, and never the value.
char *sp_secret_set(const char *service, const char *account, const unsigned char *value, size_t length);
char *sp_secret_get(const char *service, const char *account);
char *sp_secret_delete(const char *service, const char *account);
