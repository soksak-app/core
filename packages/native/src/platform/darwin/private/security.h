// Private Security framework declarations that this library uses.
// List and conditions of use: docs/operations/private-native-apis.md
#include <CoreFoundation/CoreFoundation.h>
#include <stdbool.h>

// App Translocation: macOS runs an application that the person started from its quarantined download location from a read-only
// copy in a folder of its own. The Security framework exports these functions and declares them in no public header.
// Sets *isTranslocated to whether path lies in a translocated copy; returns false with *error set when the path cannot be read.
extern Boolean SecTranslocateIsTranslocatedURL(CFURLRef path, bool *isTranslocated, CFErrorRef *error);
// Returns the original path of a path in a translocated copy, which the caller releases, or NULL with *error set.
extern CFURLRef SecTranslocateCreateOriginalPathForURL(CFURLRef translocatedPath, CFErrorRef *error);
