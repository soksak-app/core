// The folder of the crash reports on Linux (diagnostic_reports.h, diagnostic_reports_linux.h): the folder is the one that the core
// dump pattern of the kernel names. A pipe to systemd-coredump names /var/lib/systemd/coredump, a pipe to apport /var/crash, an
// absolute file pattern its folder, and a relative file pattern its folder in the working folder of the process; another handler
// and a folder with a specifier are refused with an error record, and sp_diagnostic_reports_directory judges the pattern of
// /proc/sys/kernel/core_pattern by the same rule.
#define _GNU_SOURCE
#include <glib.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "diagnostic_reports.h"
#include "diagnostic_reports_linux.h"
#include "support/records.h"

static int failures;

static void check(bool passed, const char *name) {
    fprintf(passed ? stdout : stderr, "%s: %s\n", passed ? "PASS" : "FAIL", name);
    if (!passed) failures++;
}

static bool folderIs(const char *pattern, const char *expected) {
    char *failure = NULL;
    char *folder = sp_diagnostic_reports_directory_of_pattern(pattern, &failure);
    bool same = folder && !failure && strcmp(folder, expected) == 0;
    if (!same) fprintf(stderr, "the pattern %s names %s (%s)\n", pattern, folder ? folder : "no folder", failure ? failure : "");
    free(folder);
    free(failure);
    return same;
}

static bool refused(const char *pattern, const char *reason) {
    testRecordsClear();
    char *failure = NULL;
    char *folder = sp_diagnostic_reports_directory_of_pattern(pattern, &failure);
    const test_record *record = testRecordFind("native.record.error", "where", "diagnostic reports");
    const char *text = record ? testRecordString(record, "text") : NULL;
    bool refusedWithReason = !folder && failure && strstr(failure, reason) && text && strcmp(text, failure) == 0;
    if (!refusedWithReason) {
        fprintf(stderr, "the pattern %s gives %s (%s)\n", pattern, folder ? folder : "no folder", failure ? failure : "");
    }
    free(folder);
    free(failure);
    return refusedWithReason;
}

int main(void) {
    check(testRecordsStoreEverything(), "the policy that stores every level of every class is accepted");
    check(folderIs("|/usr/lib/systemd/systemd-coredump %P %u %g %s %t %c %h", "/var/lib/systemd/coredump"),
        "a pipe to systemd-coredump names its folder");
    check(folderIs("|/usr/share/apport/apport -p%p -s%s -c%c -d%d -P%P -u%u -g%g -- %E", "/var/crash"),
        "a pipe to apport names its folder");
    check(folderIs("/var/cores/core.%e.%p", "/var/cores"), "an absolute file pattern names its folder");
    check(refused("|/usr/bin/other-handler %p", "pipes the dumps to other-handler"), "another handler is refused");
    char *working = g_get_current_dir();
    char *cores = g_build_filename(working, "cores", NULL);
    check(folderIs("core", working), "a relative pattern names the working folder of the process");
    check(folderIs("cores/core.%e.%p", cores), "a relative pattern with a folder names that folder in the working folder");
    check(refused("%u/core", "names its folder with a specifier"), "a relative folder with a specifier is refused");
    g_free(cores);
    g_free(working);
    check(refused("/var/cores/%u/core", "names its folder with a specifier"), "a folder with a specifier is refused");

    // The folder of this machine follows the pattern that the kernel holds now.
    char *pattern = NULL;
    check(g_file_get_contents("/proc/sys/kernel/core_pattern", &pattern, NULL, NULL), "the core dump pattern of the kernel is read");
    g_strchomp(pattern);
    char *expectedFailure = NULL;
    char *expected = sp_diagnostic_reports_directory_of_pattern(pattern, &expectedFailure);
    char *failure = NULL;
    char *folder = sp_diagnostic_reports_directory(&failure);
    check((expected && folder && strcmp(expected, folder) == 0 && !failure)
            || (!expected && !folder && failure && strcmp(expectedFailure, failure) == 0),
        "the folder of the system is the folder of the pattern of the kernel");
    printf("the core dump pattern \"%s\" gives %s\n", pattern, folder ? folder : failure);
    g_free(pattern);
    free(expected);
    free(expectedFailure);
    free(folder);
    free(failure);
    return failures ? 1 : 0;
}
