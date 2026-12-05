#define _GNU_SOURCE
#include "host_api_process_footprint.h"
#include "process_footprint_linux.h"

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

// The footprint of a process on Linux, which keeps no footprint ledgers: the parts are the counters of the kernel that hold the
// memory that the process alone keeps in use.
//   internal   RssAnon of /proc/<pid>/status: the resident anonymous memory
//   compressed VmSwap of the same file: the anonymous memory that the kernel moved to swap, which zswap keeps compressed
//   graphics   the sum of the drm-resident-<region> entries of the DRM clients in /proc/<pid>/fdinfo, each client counted once
//              by its drm-client-id (the DRM client usage stats of the kernel)
//   total      internal + compressed + graphics
//   resident   VmRSS of the status
// Linux has no purgeable, media, network or neural memory of a process, so those parts are 0. The counters of the kernel are
// unsigned, so no part is negative. step names the failed read: 1 the status, 2 the descriptors of fdinfo; the return value is
// its errno, and count and expected are the numbers of the status fields found and read.

enum { STATUS_FIELDS = 3 };

// Reads the value in kB of the status line that starts with name.
static bool statusValue(const char *line, const char *name, uint64_t *value) {
    size_t length = strlen(name);
    if (strncmp(line, name, length) != 0) return false;
    char *end = NULL;
    errno = 0;
    unsigned long long parsed = strtoull(line + length, &end, 10);
    if (errno != 0 || end == line + length || strncmp(end, " kB", 3) != 0) return false;
    *value = parsed;
    return true;
}

static int readStatus(int pid, uint64_t *anonymous, uint64_t *swapped, uint64_t *resident, uint32_t *count) {
    char path[64];
    snprintf(path, sizeof path, "/proc/%d/status", pid);
    FILE *file = fopen(path, "re");
    if (!file) return errno;
    char line[256];
    bool found[STATUS_FIELDS] = {false};
    while (fgets(line, sizeof line, file)) {
        if (!found[0] && statusValue(line, "RssAnon:", anonymous)) found[0] = true;
        else if (!found[1] && statusValue(line, "VmSwap:", swapped)) found[1] = true;
        else if (!found[2] && statusValue(line, "VmRSS:", resident)) found[2] = true;
    }
    int failure = ferror(file) ? EIO : 0;
    fclose(file);
    for (int index = 0; index < STATUS_FIELDS; index++) *count += found[index];
    return failure;
}

void sp_process_footprint_add_drm_client(const char *text, GHashTable *clients, uint64_t *graphics) {
    const char *client = strstr(text, "drm-client-id:");
    if (!client || (client != text && client[-1] != '\n')) return;
    guint64 identifier = g_ascii_strtoull(client + strlen("drm-client-id:"), NULL, 10);
    if (!g_hash_table_add(clients, g_memdup2(&identifier, sizeof identifier))) return;
    for (const char *line = text; line && *line; line = strchr(line, '\n') ? strchr(line, '\n') + 1 : NULL) {
        if (strncmp(line, "drm-resident-", strlen("drm-resident-")) != 0) continue;
        const char *colon = strchr(line, ':');
        if (!colon) continue;
        char *unit = NULL;
        guint64 amount = g_ascii_strtoull(colon + 1, &unit, 10);
        while (unit && *unit == ' ') unit++;
        if (unit && strncmp(unit, "KiB", 3) == 0) *graphics += amount;
        else if (unit && strncmp(unit, "MiB", 3) == 0) *graphics += amount * 1024;
        else if (unit && strncmp(unit, "GiB", 3) == 0) *graphics += amount * 1024 * 1024;
        else *graphics += amount / 1024;
    }
}

static int readGraphics(int pid, uint64_t *graphics) {
    char path[64];
    snprintf(path, sizeof path, "/proc/%d/fdinfo", pid);
    DIR *directory = opendir(path);
    if (!directory) return errno;
    GHashTable *clients = g_hash_table_new_full(g_int64_hash, g_int64_equal, g_free, NULL);
    int failure = 0;
    struct dirent *entry;
    errno = 0;
    while ((entry = readdir(directory))) {
        if (entry->d_name[0] == '.') continue;
        char *file = g_strdup_printf("%s/%s", path, entry->d_name);
        char *text = NULL;
        GError *error = NULL;
        // A descriptor that the process closed after the listing has no fdinfo, which is no failure.
        if (g_file_get_contents(file, &text, NULL, &error)) {
            sp_process_footprint_add_drm_client(text, clients, graphics);
            g_free(text);
        } else {
            if (!g_error_matches(error, G_FILE_ERROR, G_FILE_ERROR_NOENT)) failure = EIO;
            g_error_free(error);
        }
        g_free(file);
        if (failure) break;
        errno = 0;
    }
    if (!failure && errno != 0) failure = errno;
    closedir(directory);
    g_hash_table_destroy(clients);
    return failure;
}

int hostProcessFootprint(int pid, uint64_t *values, int *step, uint32_t *count, uint32_t *expected, int *negativeLedger,
    int64_t *negativeValue) {
    *step = 0;
    *count = 0;
    *expected = STATUS_FIELDS;
    *negativeLedger = -1;
    *negativeValue = 0;
    uint64_t anonymous = 0, swapped = 0, resident = 0, graphics = 0;
    int code = readStatus(pid, &anonymous, &swapped, &resident, count);
    if (code != 0) {
        *step = 1;
        *count = 0;
        return code;
    }
    if (*count < *expected) return 0;
    code = readGraphics(pid, &graphics);
    if (code != 0) {
        *step = 2;
        return code;
    }
    values[0] = anonymous + swapped + graphics;
    values[1] = anonymous;
    values[2] = swapped;
    values[3] = 0;
    values[4] = graphics;
    values[5] = 0;
    values[6] = 0;
    values[7] = 0;
    values[8] = resident;
    return 0;
}
