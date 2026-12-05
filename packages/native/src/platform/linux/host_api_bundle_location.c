// The location of the application that the person keeps on Linux. Linux has no counterpart of App Translocation: a program runs from
// the folder that holds it, so the kept location is the folder itself, and a folder whose status cannot be read is an error.
#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include "host_api_bundle_location.h"

char *hostBundleOriginalPath(const char *bundle, char **error) {
    *error = NULL;
    struct stat status;
    if (stat(bundle, &status) != 0) {
        int code = errno;
        if (asprintf(error, "stat %s: %s", bundle, strerror(code)) < 0) *error = NULL;
        return NULL;
    }
    char *original = strdup(bundle);
    if (!original && asprintf(error, "copy of %s: %s", bundle, strerror(ENOMEM)) < 0) *error = NULL;
    return original;
}
