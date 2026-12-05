#ifndef SOKSAK_PROCESS_IDENTITY_H
#define SOKSAK_PROCESS_IDENTITY_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

// Sets the display name of the current process (docs/spec/process-identity.md). On macOS the call registers the process with its
// LaunchServices display name, and LaunchServices lists the process with that name from its registration. On Linux the call writes
// the name as the process title in the argument strings of the process, so a caller reads its arguments before the call.
// A sidecar passes its declared displayName URI. Returns 0 only after exact readback.
// On failure, writes a NUL-terminated operation and status to error when capacity permits.
int soksak_process_set_display_name(const char *display_name, char *error, size_t error_capacity);

#ifdef __cplusplus
}
#endif

#endif
