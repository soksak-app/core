#pragma once

// Returns the path of the application that the person keeps for the application at bundle, as a UTF-8 string that the caller must
// free() (docs/spec/installation.md#application-update). On macOS it is the original path when macOS runs bundle from a copy of App
// Translocation, and bundle itself otherwise; Linux runs an application from the folder where the person keeps it, so it is bundle
// itself when that folder can be read. Returns NULL with *error set to a UTF-8 string that the caller must free() when the location
// cannot be read. It runs on the calling thread.
char *hostBundleOriginalPath(const char *bundle, char **error);
