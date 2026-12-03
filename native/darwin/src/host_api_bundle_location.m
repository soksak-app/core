#import <Foundation/Foundation.h>
#import "host_api_bundle_location.h"
#import "private/security.h"

// The reason of a failed Security call, as a UTF-8 string that the caller must free().
static char *failure(NSString *step, CFErrorRef error) {
    NSString *reason = error ? ((__bridge NSError *)error).localizedDescription : @"no reason";
    if (error) CFRelease(error);
    return strdup([NSString stringWithFormat:@"%@: %@", step, reason].UTF8String);
}

char *hostBundleOriginalPath(const char *bundle, char **error) {
    @autoreleasepool {
        *error = NULL;
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:bundle isDirectory:YES relativeToURL:nil];
        bool translocated = false;
        CFErrorRef cause = NULL;
        if (!SecTranslocateIsTranslocatedURL((__bridge CFURLRef)url, &translocated, &cause)) {
            *error = failure(@"SecTranslocateIsTranslocatedURL", cause);
            return NULL;
        }
        if (!translocated) return strdup(bundle);
        CFURLRef original = SecTranslocateCreateOriginalPathForURL((__bridge CFURLRef)url, &cause);
        if (!original) {
            *error = failure(@"SecTranslocateCreateOriginalPathForURL", cause);
            return NULL;
        }
        char *path = strdup(((__bridge NSURL *)original).fileSystemRepresentation);
        CFRelease(original);
        return path;
    }
}
