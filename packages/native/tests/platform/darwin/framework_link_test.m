// Checks the deep links of the gpuikit framework adapter (framework_link.h): a GURL Apple event that the process dispatches
// calls the function of the host with the URL of its direct object, a later call replaces the function, and an event without a
// URL is one error record. The check does not activate the application.
#import <Cocoa/Cocoa.h>
#import <CoreServices/CoreServices.h>
#import "framework_link.h"
#import "support/records.h"

static int failures;
static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static void opened(void *context, const char *url) {
    [(NSMutableArray<NSString *> *)context addObject:@(url)];
}

// Dispatches a GURL Apple event of the process with the URL as its direct object, or without a direct object for nil.
static OSErr dispatchURL(NSString *url) {
    NSAppleEventDescriptor *event = [NSAppleEventDescriptor appleEventWithEventClass:kInternetEventClass eventID:kAEGetURL
        targetDescriptor:[NSAppleEventDescriptor currentProcessDescriptor] returnID:kAutoGenerateReturnID
        transactionID:kAnyTransactionID];
    if (url) [event setParamDescriptor:[NSAppleEventDescriptor descriptorWithString:url] forKeyword:keyDirectObject];
    AppleEvent reply = {typeNull, NULL};
    OSErr result = [NSAppleEventManager.sharedAppleEventManager dispatchRawAppleEvent:event.aeDesc withRawReply:&reply
        handlerRefCon:0];
    AEDisposeDesc(&reply);
    return result;
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    NSMutableArray<NSString *> *first = [NSMutableArray array];
    NSMutableArray<NSString *> *second = [NSMutableArray array];
    char *failure = NULL;
    bool done = sp_framework_deep_links_handle(opened, first, &failure);
    check(done && !failure, @"the deep links are handled");
    OSErr result = dispatchURL(@"soksak://open?project=a");
    check(result == noErr && [first isEqual:@[@"soksak://open?project=a"]], @"a GURL event calls the function with its URL");
    done = sp_framework_deep_links_handle(opened, second, &failure);
    dispatchURL(@"soksak://open?project=b");
    check(done && first.count == 1 && [second isEqual:@[@"soksak://open?project=b"]], @"a later call replaces the function");
    NSArray<NSDictionary *> *records = capturedEvents(^{ dispatchURL(nil); });
    check(second.count == 1 && records.count == 1 && [records[0][@"name"] isEqual:@"native.record.error"]
        && [records[0][@"fields"][@"text"] isEqual:@"the URL event has no URL"], @"an event without a URL is one error record");
    done = sp_framework_deep_links_handle(NULL, NULL, &failure);
    check(!done && failure && strcmp(failure, "the function of the deep links is missing") == 0, @"a missing function is refused");
    free(failure);
    return failures == 0 ? 0 : 1;
} }
