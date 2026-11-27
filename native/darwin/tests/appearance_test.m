#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>

#import "appearance.h"
#import "support/records.h"

static NSMutableArray<NSNumber *> *deliveries;

static void recordDelivery(bool dark) {
    [deliveries addObject:@(dark)];
}

static void check(BOOL condition, NSString *message) {
    if (!condition) {
        NSLog(@"FAIL: %@", message);
        exit(1);
    }
    NSLog(@"PASS: %@", message);
}

int main(void) {
    @autoreleasepool {
        WKWebView *view = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 100, 100)];
        check(sp_webview_set_appearance(view, true), @"dark appearance is applied by the native helper");
        check([view.appearance.name isEqual:NSAppearanceNameDarkAqua], @"dark appearance name is exact");
        check(sp_webview_set_appearance(view, false), @"light appearance is applied by the native helper");
        check([view.appearance.name isEqual:NSAppearanceNameAqua], @"light appearance name is exact");
        __block bool refused = true;
        NSArray<NSDictionary *> *events = capturedEvents(^{ refused = sp_webview_set_appearance(NULL, true); });
        check(!refused, @"a null view is an explicit failure");
        check(events.count == 1 && [events[0][@"name"] isEqual:@"native.record.error"] && [events[0][@"fields"][@"where"] isEqual:@"appearance"],
            @"the refusal is one error record of the place appearance");

        // The application appearance is set only for this process: NSApp.appearance changes no system setting.
        [NSApplication sharedApplication];
        bool dark = false;
        NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
        check(sp_application_appearance_is_dark(&dark) && dark, @"the application reads dark when its appearance is dark");
        NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameAqua];
        check(sp_application_appearance_is_dark(&dark) && !dark, @"the application reads light when its appearance is light");
        check(sp_application_appearance_is_dark(NULL) == false, @"a null result is an explicit failure");

        // The observer delivers each change of the dark flag once, in order, and never the unchanged flag.
        deliveries = [NSMutableArray array];
        NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameAqua];
        check(sp_appearance_observe(^(bool dark) { recordDelivery(dark); }), @"the appearance observer registers");
        __block bool second = true;
        NSArray<NSDictionary *> *refusals = capturedEvents(^{ second = sp_appearance_observe(^(bool dark) { recordDelivery(dark); }); });
        check(!second && refusals.count == 1, @"a second appearance observer is refused with one error record");
        NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
        NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
        NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameAqua];
        check([deliveries isEqualToArray:(@[@YES, @NO])], @"the observer delivers the dark flag at each change, once");
    }
    return 0;
}
