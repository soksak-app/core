#pragma once

// Returns the path of the bundle that the person keeps for the application bundle at bundle, as a UTF-8 string that the caller
// must free(): the original path when macOS runs bundle from a copy of App Translocation, and bundle itself otherwise
// (docs/spec/installation.md#application-update). Returns NULL with *error set to a UTF-8 string that the caller must free() when the
// location cannot be read. It runs on the calling thread.
char *hostBundleOriginalPath(const char *bundle, char **error);
