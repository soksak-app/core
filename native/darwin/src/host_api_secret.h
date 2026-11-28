#pragma once

#include <stddef.h>

// Host-facing keychain operations of a secret setting (secret.h).
char *main_sp_secret_set(const char *service, const char *account, const unsigned char *value, size_t length);
char *main_sp_secret_get(const char *service, const char *account);
char *main_sp_secret_delete(const char *service, const char *account);
