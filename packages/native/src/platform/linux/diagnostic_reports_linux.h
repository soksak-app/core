#pragma once

// The folder of the crash reports that the core dump pattern of the kernel (/proc/sys/kernel/core_pattern) names, which
// sp_diagnostic_reports_directory reads: a pattern that pipes the core dump to systemd-coredump names /var/lib/systemd/coredump, one
// that pipes it to apport names /var/crash, and an absolute file pattern names its folder. Returns the path, which the caller frees
// with free(), or NULL with *failure set to a UTF-8 error text that the caller frees with free(): for another handler, a relative
// pattern, which the kernel writes to the working folder of the crashed process, and a folder that holds a specifier of the pattern.
char *sp_diagnostic_reports_directory_of_pattern(const char *pattern, char **failure);
