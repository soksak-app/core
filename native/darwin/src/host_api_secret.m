#include "host_api_secret.h"

#include <stdlib.h>
#include "secret.h"
#include "main_thread.h"

// The native calls run on the main thread (main_thread.h).
char *main_sp_secret_set(const char *service, const char *account, const unsigned char *value, size_t length) {
    return ON_MAIN(char *, sp_secret_set(service, account, value, length));
}
char *main_sp_secret_get(const char *service, const char *account) {
    return ON_MAIN(char *, sp_secret_get(service, account));
}
char *main_sp_secret_delete(const char *service, const char *account) {
    return ON_MAIN(char *, sp_secret_delete(service, account));
}
