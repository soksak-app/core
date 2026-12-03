// The folder of the crash reports on Linux (diagnostic_reports.h). The kernel writes the core dump of a crashed process as its
// core dump pattern says (core(5)): a pattern that starts with '|' pipes the dump to a handler program, and another pattern names a
// file, relative to the working folder of the process unless it is absolute. The folder is discovered from that pattern and not
// assumed.
#include "diagnostic_reports.h"
#include "diagnostic_reports_linux.h"

#include <glib.h>
#include <stdlib.h>
#include <string.h>
#include "application_log.h"

static const char corePatternFile[] = "/proc/sys/kernel/core_pattern";

static char *refuse(char **failure, char *reason) {
    sp_log_error("diagnostic reports", reason);
    *failure = strdup(reason);
    g_free(reason);
    return NULL;
}

char *sp_diagnostic_reports_directory_of_pattern(const char *pattern, char **failure) {
    if (pattern[0] == '|') {
        // The handlers write the dumps that they receive to a folder of their own: systemd-coredump to the folder of its Storage
        // setting external (coredump.conf(5)), apport to its crash folder.
        char **words = g_strsplit_set(pattern + 1, " \t", 2);
        char *handler = g_path_get_basename(words[0]);
        g_strfreev(words);
        const char *folder = strcmp(handler, "systemd-coredump") == 0 ? "/var/lib/systemd/coredump"
            : strcmp(handler, "apport") == 0                         ? "/var/crash"
                                                                     : NULL;
        if (folder) {
            g_free(handler);
            return strdup(folder);
        }
        char *reason = g_strdup_printf("the core dump pattern \"%s\" pipes the dumps to %s, whose folder is not known", pattern, handler);
        g_free(handler);
        return refuse(failure, reason);
    }
    if (pattern[0] != '/') {
        return refuse(failure, g_strdup_printf("the core dump pattern \"%s\" is relative, so the kernel writes a dump to the working "
                                               "folder of the crashed process", pattern));
    }
    char *folder = g_path_get_dirname(pattern);
    if (strchr(folder, '%')) {
        char *reason = g_strdup_printf("the core dump pattern \"%s\" names its folder with a specifier", pattern);
        g_free(folder);
        return refuse(failure, reason);
    }
    char *path = strdup(folder);
    g_free(folder);
    return path;
}

char *sp_diagnostic_reports_directory(char **failure) {
    char *contents = NULL;
    GError *error = NULL;
    if (!g_file_get_contents(corePatternFile, &contents, NULL, &error)) {
        char *reason = g_strdup_printf("%s cannot be read: %s", corePatternFile, error->message);
        g_error_free(error);
        return refuse(failure, reason);
    }
    g_strchomp(contents);
    char *path = sp_diagnostic_reports_directory_of_pattern(contents, failure);
    g_free(contents);
    return path;
}
