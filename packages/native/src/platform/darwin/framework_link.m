#import <Cocoa/Cocoa.h>
#import <CoreServices/CoreServices.h>
#include <pthread.h>
#include <stdlib.h>
#include <string.h>

#import "application_log.h"
#import "framework_link.h"

// The handler of the GURL Apple events, which holds the function of the host.
@interface SPFrameworkLinkHandler : NSObject {
@public
    void (*opened)(void *context, const char *url);
    void *context;
}
@end

@implementation SPFrameworkLinkHandler
- (void)handleURLEvent:(NSAppleEventDescriptor *)event withReplyEvent:(NSAppleEventDescriptor *)reply {
    // The URL of a GURL event is its direct object (Apple, "Handling URL events").
    const char *url = [event paramDescriptorForKeyword:keyDirectObject].stringValue.UTF8String;
    if (!url) {
        sp_log_error("deep link", "the URL event has no URL");
        return;
    }
    opened(context, url);
}
@end

// The installed handler, which the Apple event manager does not retain; it is read and set on the main thread only.
static SPFrameworkLinkHandler *installedHandler;

bool sp_framework_deep_links_handle(void (*opened)(void *context, const char *url), void *context, char **failure) {
    if (!failure) abort();
    if (!pthread_main_np()) {
        *failure = strdup("the deep links are handled on the main thread");
        return false;
    }
    if (!opened) {
        *failure = strdup("the function of the deep links is missing");
        return false;
    }
    SPFrameworkLinkHandler *handler = [[SPFrameworkLinkHandler alloc] init];
    handler->opened = opened;
    handler->context = context;
    [NSAppleEventManager.sharedAppleEventManager setEventHandler:handler
                                                     andSelector:@selector(handleURLEvent:withReplyEvent:)
                                                   forEventClass:kInternetEventClass
                                                      andEventID:kAEGetURL];
    [installedHandler release];
    installedHandler = handler;
    *failure = NULL;
    return true;
}
