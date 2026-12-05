// The Linux process display identity (docs/spec/process-identity.md#linux): the display name replaces the process title, the
// text that /proc/<pid>/cmdline reports and that process lists show, in the argument strings of the process. The kernel reads the
// title from the start of the argument strings up to its first NUL once the last byte of the argument strings is not NUL, and
// the title may continue into the environment strings that follow them, so the call moves each environment string that lies in
// that area to the heap before it writes there. The process keeps its executable path, and its comm, which holds 15 bytes, keeps
// the name of the executable.
#define _GNU_SOURCE
#include <ctype.h>
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "soksak_process_identity.h"

extern char **environ;

static void setError(char *error, size_t capacity, const char *operation, int status) {
    if (error == NULL || capacity == 0) return;
    snprintf(error, capacity, "%s failed with status %d", operation, status);
}

static bool validDisplayName(const char *name) {
    static const char prefix[] = "soksak://sidecar/";
    if (name == NULL || strncmp(name, prefix, sizeof(prefix) - 1) != 0) return false; // silent: this predicate rejects names that the caller reports as invalid.
    const unsigned char *id = (const unsigned char *)name + sizeof(prefix) - 1;
    if (*id < 'a' || *id > 'z') return false; // silent: this predicate rejects ids that the caller reports as invalid.
    for (; *id; id++) {
        if ((*id >= 'a' && *id <= 'z') || (*id >= '0' && *id <= '9') || *id == '-') continue;
        return false; // silent: this predicate rejects characters that the caller reports as an invalid display name.
    }
    return true;
}

#ifdef SOKSAK_PROCESS_IDENTITY_DIAGNOSTICS
// The fault point SOKSAK_FAULT_PROCESS_IDENTITY is a comma-separated list of the failures that the real process does not produce on
// demand: stat:<status> replaces the status of the read of /proc/self/stat, and readback:string:<name> replaces the title that the
// readback of /proc/self/cmdline returned. The real steps run before a fault replaces their result. Only the diagnostics build
// reads it. fault returns whether the list names the fault and copies its argument (empty when it has none) into value.
static bool fault(const char *name, char *value, size_t capacity) {
    const char *list = getenv("SOKSAK_FAULT_PROCESS_IDENTITY");
    size_t length = strlen(name);
    while (list != NULL && *list) {
        const char *end = strchr(list, ',');
        size_t itemLength = end ? (size_t)(end - list) : strlen(list);
        if (itemLength >= length && strncmp(list, name, length) == 0 && (itemLength == length || list[length] == ':')) {
            size_t argument = itemLength == length ? 0 : itemLength - length - 1;
            if (argument >= capacity) argument = capacity - 1;
            memcpy(value, list + (itemLength == length ? itemLength : length + 1), argument);
            value[argument] = '\0';
            return true;
        }
        list = end ? end + 1 : NULL;
    }
    return false;
}
#endif

// Reads the whole file path into a new NUL-terminated buffer and stores its length; returns 0 or the errno of the failed step.
static int readFile(const char *path, char **text, size_t *length) {
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    if (fd < 0) return errno;
    size_t capacity = 4096, total = 0;
    char *buffer = malloc(capacity + 1);
    if (buffer == NULL) {
        close(fd);
        return ENOMEM;
    }
    for (;;) {
        if (total == capacity) {
            char *larger = realloc(buffer, capacity * 2 + 1);
            if (larger == NULL) {
                free(buffer);
                close(fd);
                return ENOMEM;
            }
            buffer = larger;
            capacity *= 2;
        }
        ssize_t count = read(fd, buffer + total, capacity - total);
        if (count < 0 && errno == EINTR) continue;
        if (count < 0) {
            int status = errno;
            free(buffer);
            close(fd);
            return status;
        }
        if (count == 0) break;
        total += (size_t)count;
    }
    close(fd);
    buffer[total] = '\0';
    *text = buffer;
    *length = total;
    return 0;
}

// The addresses of the argument and environment strings: fields 48 to 51 of /proc/self/stat (proc(5)), counted after the command
// name, which is in parentheses and may hold spaces and parentheses itself. Returns 0 or the errno of the failed step.
static int readStringAreas(unsigned long areas[4]) {
    char *text = NULL;
    size_t length = 0;
    int status = readFile("/proc/self/stat", &text, &length);
    if (status != 0) return status;
    char *cursor = strrchr(text, ')');
    int field = 2;
    while (cursor != NULL && field < 51) {
        cursor++;
        while (*cursor == ' ') cursor++;
        if (*cursor == '\0') break;
        field++;
        char *end = cursor;
        while (*end != '\0' && *end != ' ') end++;
        if (field >= 48) {
            errno = 0;
            char *parsed = NULL;
            unsigned long value = strtoul(cursor, &parsed, 10);
            if (errno != 0 || parsed != end) break;
            areas[field - 48] = value;
        }
        cursor = end;
    }
    free(text);
    if (field != 51 || areas[0] == 0 || areas[0] >= areas[1] || areas[2] > areas[3]) return EPROTO;
    return 0;
}

// Moves each environment string and the program names that lie in [start, end) to the heap, so writing the area changes no value.
static int moveStrings(char *start, char *end) {
    for (char **entry = environ; entry != NULL && *entry != NULL; entry++) {
        if (*entry < start || *entry >= end) continue;
        char *copy = strdup(*entry);
        if (copy == NULL) return ENOMEM;
        *entry = copy;
    }
    if (program_invocation_name >= start && program_invocation_name < end) {
        char *name = strdup(program_invocation_name);
        if (name == NULL) return ENOMEM;
        char *slash = strrchr(name, '/');
        program_invocation_name = name;
        program_invocation_short_name = slash ? slash + 1 : name;
    }
    return 0;
}

// Writes the found title into error with each byte that is not printable, such as the NUL between two arguments, as \xNN.
static void setReadbackError(char *error, size_t capacity, const char *found, size_t length, const char *expected) {
    if (error == NULL || capacity == 0) return;
    char shown[512];
    size_t used = 0;
    for (size_t index = 0; index < length && used + 5 < sizeof(shown); index++) {
        unsigned char byte = (unsigned char)found[index];
        if (index + 1 == length && byte == '\0') break;
        if (isprint(byte) && byte != '"' && byte != '\\') shown[used++] = (char)byte;
        else used += (size_t)snprintf(shown + used, sizeof(shown) - used, "\\x%02x", byte);
    }
    shown[used] = '\0';
    snprintf(error, capacity, "process title readback found \"%s\", expected \"%s\"", shown, expected);
}

int soksak_process_set_display_name(const char *display_name, char *error, size_t error_capacity) {
    if (error && error_capacity) error[0] = '\0';
    if (!validDisplayName(display_name)) {
        setError(error, error_capacity, "invalid process display name", EINVAL);
        return EINVAL;
    }
    unsigned long areas[4] = {0};
    int status = readStringAreas(areas);
#ifdef SOKSAK_PROCESS_IDENTITY_DIAGNOSTICS
    char argument[256];
    if (fault("stat", argument, sizeof(argument))) status = atoi(argument);
#endif
    if (status != 0) {
        setError(error, error_capacity, "process stat read", status);
        return status;
    }
    char *start = (char *)areas[0];
    char *argumentEnd = (char *)areas[1];
    // The environment strings extend the area only when they follow the argument strings directly.
    char *end = areas[2] == areas[1] ? (char *)areas[3] : argumentEnd;
    size_t length = strlen(display_name);
    if (length + 1 > (size_t)(end - start)) {
        if (error && error_capacity) {
            snprintf(error, error_capacity, "the argument and environment strings of %zu bytes hold no display name of %zu bytes and its NUL",
                (size_t)(end - start), length);
        }
        return ENOSPC;
    }
    // A title that fits the argument strings leaves the environment strings in their place.
    if (length + 1 <= (size_t)(argumentEnd - start)) end = argumentEnd;
    status = moveStrings(start, end);
    if (status != 0) {
        setError(error, error_capacity, "moving the strings of the title area", status);
        return status;
    }
    memset(start, 0, (size_t)(end - start));
    memcpy(start, display_name, length);
    // A last argument byte that is not NUL makes the kernel read the title up to its first NUL; a title whose NUL is that byte is
    // the whole argument area already.
    if (start + length < argumentEnd - 1) argumentEnd[-1] = '.';

    char *found = NULL;
    size_t foundLength = 0;
    status = readFile("/proc/self/cmdline", &found, &foundLength);
    if (status != 0) {
        setError(error, error_capacity, "process title readback", status);
        return status;
    }
#ifdef SOKSAK_PROCESS_IDENTITY_DIAGNOSTICS
    if (fault("readback", argument, sizeof(argument))) {
        if (strncmp(argument, "string:", 7) != 0) {
            if (error && error_capacity) snprintf(error, error_capacity, "unknown readback fault %s", argument);
            free(found);
            return EINVAL;
        }
        foundLength = strlen(argument + 7) + 1;
        memcpy(found, argument + 7, foundLength);
    }
#endif
    bool matches = foundLength == length + 1 && memcmp(found, display_name, length + 1) == 0;
    if (!matches) setReadbackError(error, error_capacity, found, foundLength, display_name);
    free(found);
    return matches ? 0 : EIO;
}
