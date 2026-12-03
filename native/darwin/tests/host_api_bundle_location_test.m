#import <Foundation/Foundation.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "host_api_bundle_location.h"

static int failures;
#define CHECK(condition, label) do { if (condition) puts("PASS: " label); else { fputs("FAIL: " label "\n", stderr); failures++; } } while (0)

// A process cannot create a translocated copy (SecTranslocateCreateSecureDirectoryForURL is not permitted), so the check covers a
// bundle that macOS did not translocate and a path that cannot be read (docs/operations/private-native-apis.md).
int main(void) {
    @autoreleasepool {
        NSString *folder = [NSTemporaryDirectory() stringByAppendingPathComponent:[NSUUID UUID].UUIDString];
        NSString *bundle = [folder stringByAppendingPathComponent:@"soksak.app"];
        [[NSFileManager defaultManager] createDirectoryAtPath:[bundle stringByAppendingPathComponent:@"Contents/MacOS"]
                                  withIntermediateDirectories:YES attributes:nil error:NULL];
        char *error = (char *)1;
        char *original = hostBundleOriginalPath(bundle.fileSystemRepresentation, &error);
        CHECK(original && !strcmp(original, bundle.fileSystemRepresentation) && !error,
            "a bundle that macOS did not translocate is its own original path");
        free(original);

        NSString *missing = [folder stringByAppendingPathComponent:@"missing.app"];
        original = hostBundleOriginalPath(missing.fileSystemRepresentation, &error);
        CHECK(!original && error && !strncmp(error, "SecTranslocateIsTranslocatedURL: ", 33),
            "a path that cannot be read fails with the reason of SecTranslocateIsTranslocatedURL");
        free(error);
        [[NSFileManager defaultManager] removeItemAtPath:folder error:NULL];
    }
    return failures ? 1 : 0;
}
