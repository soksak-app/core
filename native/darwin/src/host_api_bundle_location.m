#include <CoreFoundation/CoreFoundation.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "host_api_bundle_location.h"
#include "private/security.h"

// The function runs on the calling thread and sends no Objective-C message: it uses the CoreFoundation and Security C calls only.

// The reason of a failed Security call, as a UTF-8 string that the caller must free().
static char *failure(const char *step, CFErrorRef error) {
    char reason[1024] = "no reason";
    if (error) {
        CFStringRef description = CFErrorCopyDescription(error);
        if (description) {
            CFStringGetCString(description, reason, sizeof reason, kCFStringEncodingUTF8);
            CFRelease(description);
        }
        CFRelease(error);
    }
    char *text = NULL;
    if (asprintf(&text, "%s: %s", step, reason) < 0) return strdup(step);
    return text;
}

char *hostBundleOriginalPath(const char *bundle, char **error) {
    *error = NULL;
    CFURLRef url = CFURLCreateFromFileSystemRepresentation(NULL, (const UInt8 *)bundle, (CFIndex)strlen(bundle), true);
    if (!url) {
        *error = strdup("the bundle path is not a file URL");
        return NULL;
    }
    bool translocated = false;
    CFErrorRef cause = NULL;
    if (!SecTranslocateIsTranslocatedURL(url, &translocated, &cause)) {
        CFRelease(url);
        *error = failure("SecTranslocateIsTranslocatedURL", cause);
        return NULL;
    }
    if (!translocated) {
        CFRelease(url);
        return strdup(bundle);
    }
    CFURLRef original = SecTranslocateCreateOriginalPathForURL(url, &cause);
    CFRelease(url);
    if (!original) {
        *error = failure("SecTranslocateCreateOriginalPathForURL", cause);
        return NULL;
    }
    char path[PATH_MAX];
    Boolean converted = CFURLGetFileSystemRepresentation(original, true, (UInt8 *)path, sizeof path);
    CFRelease(original);
    if (!converted) {
        *error = strdup("SecTranslocateCreateOriginalPathForURL: the original path does not fit a file system path");
        return NULL;
    }
    return strdup(path);
}
