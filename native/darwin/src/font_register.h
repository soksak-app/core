#pragma once

#include <stdbool.h>
#include <stddef.h>

// Registers the TrueType or OpenType font data of length bytes for the running process, so that its faces draw by their PostScript
// names in every window (CTFontManagerRegisterGraphicsFont with the process scope). The data is copied, so the caller keeps its
// buffer. Registering data whose font is already registered succeeds. Empty data or data that is not a font returns false. On
// failure the reason is written to error as a NUL-terminated text of at most error_size bytes.
bool sp_font_register_data(const void *bytes, size_t length, char *error, size_t error_size);
