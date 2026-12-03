// Measures how WebKit treats one module that two related pages of one WebContent process import while the first page's load of it
// is still open, and the first page then stops (docs/spec/native-surfaces.md#view-surfaces). The views of one plugin share a process
// through _setRelatedWebView, as the document view creates them, so a view that closes while a new view of the plugin starts can stop
// a load that the new view waits for. Each page has its own scheme handler, as each document view has; the handler of page A holds
// the response of the module until the case releases or stops it, and the handler of page B answers at once. The case records
// whether page B requested the module itself, and whether its import succeeded.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import "../../../src/platform/darwin/private/webkit.h"
#import "support/event_wait.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static NSWindow *window;

// The page posts {phase: "importing"} when it called import() and two tasks of its event loop ran after the call, so the request of the
// module has left the page, then {imported, error} once. A frame callback would not run: the window of the check is ordered behind.
static NSString *const page = @"<!doctype html><meta charset=utf-8><title>probe</title>"
    "<script type=module>"
    "const post = (value) => window.webkit.messageHandlers.probe.postMessage(value);"
    "const loading = import('soksak://probe/m.js').then((m) => post({ imported: true, value: m.default }),"
    "(error) => post({ imported: false, error: String(error) }));"
    "setTimeout(() => setTimeout(() => post({ phase: 'importing' })));"
    "</script>";

@interface SharedLoadMessages : NSObject <WKScriptMessageHandler>
@property (nonatomic, retain) NSMutableArray<NSDictionary *> *messages;
@end

@implementation SharedLoadMessages
- (instancetype)init {
    self = [super init];
    if (self) _messages = [NSMutableArray new];
    return self;
}

- (void)dealloc {
    [_messages release];
    [super dealloc];
}

- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)message {
    (void)controller;
    [self.messages addObject:message.body];
}

- (NSDictionary *)result {
    for (NSDictionary *message in self.messages) if (message[@"imported"] != nil) return message;
    return nil;
}

- (BOOL)importing {
    for (NSDictionary *message in self.messages) if ([message[@"phase"] isEqualToString:@"importing"]) return YES;
    return NO;
}
@end

// Serves the page and the module. With hold set, the task of the module stays open until the case finishes or WebKit stops it.
@interface SharedLoadScheme : NSObject <WKURLSchemeHandler>
@property (nonatomic) BOOL hold;
@property (nonatomic) NSUInteger moduleRequests;
@property (nonatomic) NSUInteger moduleStops;
@property (nonatomic, retain) id<WKURLSchemeTask> heldTask;
@end

@implementation SharedLoadScheme
- (void)dealloc {
    [_heldTask release];
    [super dealloc];
}

static void answer(id<WKURLSchemeTask> task, NSString *type, NSString *body) {
    NSHTTPURLResponse *response = [[[NSHTTPURLResponse alloc] initWithURL:task.request.URL statusCode:200 HTTPVersion:@"HTTP/1.1"
        headerFields:@{ @"Content-Type": type }] autorelease];
    [task didReceiveResponse:response];
    [task didReceiveData:[body dataUsingEncoding:NSUTF8StringEncoding]];
    [task didFinish];
}

- (void)webView:(WKWebView *)webView startURLSchemeTask:(id<WKURLSchemeTask>)task {
    (void)webView;
    NSString *path = task.request.URL.path;
    if ([path isEqualToString:@"/m.js"]) {
        self.moduleRequests++;
        if (self.hold) {
            self.heldTask = task;
            eventWake();
            return;
        }
        answer(task, @"text/javascript", @"export default 42;\n");
        return;
    }
    answer(task, @"text/html", page);
}

- (void)webView:(WKWebView *)webView stopURLSchemeTask:(id<WKURLSchemeTask>)task {
    (void)webView;
    if ([task.request.URL.path isEqualToString:@"/m.js"]) self.moduleStops++;
    if (task == self.heldTask) self.heldTask = nil;
    eventWake();
}

- (void)finishHeld {
    if (self.heldTask == nil) return;
    answer(self.heldTask, @"text/javascript", @"export default 42;\n");
    self.heldTask = nil;
}
@end

static WKWebView *openPage(SharedLoadScheme *scheme, SharedLoadMessages *messages, WKWebsiteDataStore *store, WKWebView *related) {
    WKWebViewConfiguration *configuration = [[[WKWebViewConfiguration alloc] init] autorelease];
    configuration.websiteDataStore = store;
    if (related) {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
        configuration.processPool = related.configuration.processPool;
#pragma clang diagnostic pop
        [configuration _setRelatedWebView:related];
    }
    [configuration setURLSchemeHandler:scheme forURLScheme:@"soksak"];
    [configuration.userContentController addScriptMessageHandler:messages name:@"probe"];
    WKWebView *web = [[WKWebView alloc] initWithFrame:window.contentView.bounds configuration:configuration];
    [window.contentView addSubview:web];
    [web loadRequest:[NSURLRequest requestWithURL:[NSURL URLWithString:@"soksak://probe/index.html"]]];
    return web;
}

// Closes a page as sp_document_close does: it stops the loads of the page and removes it from the window.
static void closePage(WKWebView *web) {
    [web.configuration.userContentController removeScriptMessageHandlerForName:@"probe"];
    [web stopLoading];
    [web removeFromSuperview];
    [web release];
}

// Page A holds its load of the module; page B, related to A, imports the same module; then A ends as `end` states: "released" answers
// the held task, "stopped" closes A while its task is open, and "held" removes A from the window and its channel, answers the task and
// closes A after B reported. Returns the result of B and prints what the handlers saw.
static NSDictionary *runCase(NSString *end, NSUInteger *bRequests) {
    WKWebsiteDataStore *store = [WKWebsiteDataStore nonPersistentDataStore];
    SharedLoadScheme *schemeA = [[SharedLoadScheme new] autorelease];
    SharedLoadScheme *schemeB = [[SharedLoadScheme new] autorelease];
    SharedLoadMessages *messagesA = [[SharedLoadMessages new] autorelease];
    SharedLoadMessages *messagesB = [[SharedLoadMessages new] autorelease];
    schemeA.hold = YES;
    WKWebView *a = openPage(schemeA, messagesA, store, nil);
    eventWait([NSString stringWithFormat:@"%@: page A requests the module", end], ^BOOL{ return schemeA.heldTask != nil; });
    WKWebView *b = openPage(schemeB, messagesB, store, a);
    eventWait([NSString stringWithFormat:@"%@: page B imports the module", end], ^BOOL{
        return messagesB.importing || messagesB.result != nil;
    });
    if ([end isEqualToString:@"released"]) {
        [schemeA finishHeld];
    } else if ([end isEqualToString:@"held"]) {
        // The held close of sp_document_close: the page leaves the window and its channel, and keeps its loads until they end.
        [a.configuration.userContentController removeScriptMessageHandlerForName:@"probe"];
        [a removeFromSuperview];
        [schemeA finishHeld];
    } else {
        closePage(a);
        a = nil;
    }
    // A page whose import waits for ever reports nothing, so the wait has a limit and the case states what the handlers saw at it.
    NSString *state = eventWaitUntil([NSString stringWithFormat:@"%@: page B reports its import", end], 30, ^BOOL{ return messagesB.result != nil; },
        ^NSString *{ return [NSString stringWithFormat:@"A stops=%lu, B requests=%lu", (unsigned long)schemeA.moduleStops,
            (unsigned long)schemeB.moduleRequests]; });
    NSDictionary *result = state ? @{ @"imported": @NO, @"error": [@"no result: " stringByAppendingString:state] } : [[messagesB.result retain] autorelease];
    printf("OBSERVED %s: A module requests=%lu stops=%lu, B module requests=%lu, B imported=%s error=%s\n", end.UTF8String,
        (unsigned long)schemeA.moduleRequests, (unsigned long)schemeA.moduleStops, (unsigned long)schemeB.moduleRequests,
        [result[@"imported"] boolValue] ? "YES" : "NO", [result[@"error"] ?: @"none" UTF8String]);
    *bRequests = schemeB.moduleRequests;
    closePage(b);
    if (a) closePage(a);
    return result;
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [NSApp finishLaunching];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];

    window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 100, 500, 400)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    [window setReleasedWhenClosed:NO];
    window.contentView = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 500, 400)] autorelease];
    [window orderBack:nil];

    NSUInteger requests = 0;
    NSDictionary *released = runCase(@"released", &requests);
    check([released[@"imported"] boolValue], @"page B imports the module when page A's held load of it finishes");
    check(requests == 0, @"page B does not request the module that page A loads; it waits for the load of page A");
    NSDictionary *stopped = runCase(@"stopped", &requests);
    check(![stopped[@"imported"] boolValue] && [stopped[@"error"] containsString:@"Importing a module script failed"],
        [NSString stringWithFormat:@"page B fails to import the module when page A stops while its load of the module is open: %@", stopped[@"error"]]);
    NSDictionary *held = runCase(@"held", &requests);
    check([held[@"imported"] boolValue], @"page B imports the module when page A leaves the window and keeps its load until it ends");

    [window close];
    if (failures) fprintf(stderr, "%d failures\n", failures);
    return failures ? 1 : 0;
}}
