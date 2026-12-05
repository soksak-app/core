#pragma once

#include <glib.h>
#include <stdint.h>

// Adds to graphics the resident memory in KB of the DRM client that fdinfo, the text of one /proc/<pid>/fdinfo/<fd> entry,
// describes: the sum of its drm-resident-<region> entries (bytes, KiB, MiB or GiB, the DRM client usage stats of the kernel). A
// client counts once by its drm-client-id, which clients holds; an entry that describes no DRM client adds nothing.
void sp_process_footprint_add_drm_client(const char *fdinfo, GHashTable *clients, uint64_t *graphics);
