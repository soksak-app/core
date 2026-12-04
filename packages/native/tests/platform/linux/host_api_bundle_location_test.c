// The location of the application that the person keeps on Linux through the host API: hostBundleOriginalPath returns the folder
// itself, and fails with the reason of stat for a path that does not exist.
#define _GNU_SOURCE
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#include <glib.h>
#include "host_api_bundle_location.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

int main(void) {
    GError *failure = NULL;
    char *folder = g_dir_make_tmp("bundle-location-XXXXXX", &failure);
    if (!folder) {
        fprintf(stderr, "the temporary folder: %s\n", failure->message);
        g_error_free(failure);
        return 1;
    }
    char *application = NULL;
    char *missing = NULL;
    if (asprintf(&application, "%s/soksak", folder) < 0 || asprintf(&missing, "%s/missing", folder) < 0 || mkdir(application, 0700) != 0) {
        perror("the application folder");
        return 1;
    }

    char *error = (char *)1;
    char *original = hostBundleOriginalPath(application, &error);
    check(original && !strcmp(original, application) && !error, "an application folder is its own original path");
    free(original);

    original = hostBundleOriginalPath(missing, &error);
    char *expected = NULL;
    if (asprintf(&expected, "stat %s: No such file or directory", missing) < 0) return 1;
    check(!original && error && !strcmp(error, expected), "a path that cannot be read fails with the reason of stat");
    if (error && strcmp(error, expected)) fprintf(stderr, "the error is %s\n", error);
    free(error);
    free(expected);

    if (rmdir(application) != 0 || rmdir(folder) != 0) {
        perror("the removal of the application folder");
        failures++;
    }
    free(application);
    free(missing);
    g_free(folder);
    return failures ? 1 : 0;
}
