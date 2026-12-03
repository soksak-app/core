// The Linux shared object exports every function of the host API declaration (host_api.json), so a binding that loads it by
// name, as the mygo adapter does through purego, finds each one. HOST_API_NAMES is a file with one declared name per line, which
// the Makefile writes from host_api.json, and LINUX_LIBRARY is the shared object.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <limits.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    char library[PATH_MAX];
    if (realpath(LINUX_LIBRARY, library) == NULL) {
        perror("FAIL: " LINUX_LIBRARY);
        return 1;
    }
    // RTLD_NOW resolves every reference of the shared object at load, so an undefined function fails here and is named.
    void *handle = dlopen(library, RTLD_NOW | RTLD_LOCAL);
    if (handle == NULL) {
        fprintf(stderr, "FAIL: the shared object does not load: %s\n", dlerror());
        return 1;
    }
    FILE *names = fopen(HOST_API_NAMES, "r");
    if (names == NULL) {
        perror("FAIL: " HOST_API_NAMES);
        return 1;
    }
    char name[256];
    int count = 0, missing = 0;
    while (fgets(name, sizeof name, names) != NULL) {
        size_t length = strcspn(name, "\n");
        if (name[length] != '\n') {
            fprintf(stderr, "FAIL: a name of %s is longer than %zu bytes\n", HOST_API_NAMES, sizeof name - 2);
            return 1;
        }
        name[length] = '\0';
        count++;
        void *address = dlsym(handle, name);
        Dl_info info;
        if (address == NULL || dladdr(address, &info) == 0) {
            fprintf(stderr, "FAIL: %s is not exported\n", name);
            missing++;
            continue;
        }
        // The declaration also lists functions of the C library (malloc, calloc, free, strlen) that the bindings call; the
        // shared object takes them from libc, and every other function is its own.
        char found[PATH_MAX];
        bool own = realpath(info.dli_fname, found) != NULL && strcmp(found, library) == 0;
        if (!own && strstr(info.dli_fname, "/libc.so") == NULL) {
            fprintf(stderr, "FAIL: %s resolves to %s and not to the shared object\n", name, info.dli_fname);
            missing++;
        }
    }
    if (ferror(names)) {
        perror("FAIL: " HOST_API_NAMES);
        return 1;
    }
    fclose(names);
    if (count == 0) {
        fprintf(stderr, "FAIL: %s holds no name\n", HOST_API_NAMES);
        return 1;
    }
    if (missing) {
        fprintf(stderr, "FAIL: %d of %d host API functions are not exported by the shared object\n", missing, count);
        return 1;
    }
    printf("PASS: the shared object exports each of the %d host API functions\n", count);
    return 0;
}
