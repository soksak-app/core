#pragma once

// The folder of the crash reports that the core dump pattern of the kernel (/proc/sys/kernel/core_pattern) names, which
// sp_diagnostic_reports_directory reads: a pattern that pipes the core dump to systemd-coredump names /var/lib/systemd/coredump, one
// that pipes it to apport names /var/crash, an absolute file pattern names its folder, and a relative file pattern, which the kernel
// writes in the working folder of the crashed process, names its folder in the working folder of this process, which the processes
// that it starts inherit. Returns the absolute path, which the caller frees with free(), or NULL with *failure set to a UTF-8 error
// text that the caller frees with free(): for another handler and for a folder that holds a specifier of the pattern.
char *sp_diagnostic_reports_directory_of_pattern(const char *pattern, char **failure);
