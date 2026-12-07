#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>

#import "webview_configuration.h"
#import "support/records.h"

static void check(BOOL condition, NSString *message) {
    if (!condition) {
        NSLog(@"FAIL: %@", message);
        exit(1);
    }
    NSLog(@"PASS: %@", message);
}

// A copy of a configuration shares the content controller of the original; the call gives the copy a controller of its own, so a
// script message handler of a name that the original holds is added to the copy as well, which a shared controller refuses.
@interface Handler : NSObject <WKScriptMessageHandler>
@end
@implementation Handler
- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)message {
}
@end

int main(void) {
    @autoreleasepool {
        WKWebViewConfiguration *original = [[[WKWebViewConfiguration alloc] init] autorelease];
        Handler *handler = [[[Handler alloc] init] autorelease];
        [original.userContentController addScriptMessageHandler:handler name:@"input"];
        WKWebViewConfiguration *copy = [[original copy] autorelease];
        check(copy.userContentController == original.userContentController, @"a copy of a configuration shares its content controller");
        check(sp_webview_configuration_own_controller(copy), @"the call gives the copy a content controller");
        check(copy.userContentController != original.userContentController, @"the copy holds a content controller of its own");
        check(copy.userContentController.userScripts.count == 0, @"the content controller of the copy holds no script");
        [copy.userContentController addScriptMessageHandler:handler name:@"input"];
        check(original.userContentController != nil, @"the original keeps its content controller");

        __block bool refused = true;
        NSArray<NSDictionary *> *missing = capturedEvents(^{ refused = sp_webview_configuration_own_controller(NULL); });
        check(!refused, @"a missing configuration is an explicit failure");
        check(missing.count == 1 && [missing[0][@"name"] isEqual:@"native.record.error"]
                && [missing[0][@"fields"][@"where"] isEqual:@"web view configuration"],
            @"the refusal of a missing configuration is one error record of the place web view configuration");
        NSArray<NSDictionary *> *other = capturedEvents(^{ refused = sp_webview_configuration_own_controller(handler); });
        check(!refused && other.count == 1, @"an object that is no configuration is refused with one error record");
    }
    return 0;
}
