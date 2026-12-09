// Checks the view channel of a view configuration (docs/spec/native-surfaces.md#view-surfaces): the configuration runs the
// channel script at document start, and the script's messages reach the host through the sok-view handler. A document
// region has neither the script nor the handler.
#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import "support/temporary_folder.h"
#import "support/view_import_map.h"
#import "document_view.h"
#import "document_message.h"
#import "private/webkit.h"
#import "webview_geometry.h"
#import "window_facts.h"
#import "support/event_wait.h"
#import "support/records.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static int viewEnded = 0;
static int unresponsiveCalls = 0;
static int responsiveCalls = 0;

static void viewResponsivenessReceiver(void *context, bool responsive) {
    (void)context;
    if (responsive) responsiveCalls++;
    else unresponsiveCalls++;
}

static void viewEndedReceiver(void *context) {
    (void)context;
    viewEnded++;
}

static NSDictionary *latest;
static NSMutableArray<NSDictionary *> *viewMessages;
static NSMutableArray<NSDictionary *> *viewStates;

static void changed(void *context, const char *text) {
    (void)context;
    latest = [[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:text length:strlen(text)] options:0 error:nil] retain];
    [viewStates addObject:latest ?: @{}];
}

// A JSON boolean parses to a CFBoolean; a number such as 1 or 0 parses to a CFNumber.
static BOOL isJSONBoolean(id value) {
    return value != nil && CFGetTypeID((__bridge CFTypeRef)value) == CFBooleanGetTypeID();
}

static void viewMessage(void *context, const char *text) {
    (void)context;
    NSDictionary *value = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:text length:strlen(text)] options:0 error:nil];
    [viewMessages addObject:value ?: @{}];
}

static void writeFile(NSString *root, NSString *path, NSString *text) {
    NSString *file = [root stringByAppendingPathComponent:path];
    [[NSFileManager defaultManager] createDirectoryAtPath:file.stringByDeletingLastPathComponent
        withIntermediateDirectories:YES attributes:nil error:nil];
    [text writeToFile:file atomically:YES encoding:NSUTF8StringEncoding error:nil];
}

// The channel script posts the ready message at document start through the handler of the view.
static NSString *const channelScript = @"window.webkit.messageHandlers['sok-view'].postMessage("
    "{ event: 'view.ready', plugin: 'probe', document: 'doc-1' });";

// The page reports whether the handler sok-view exists in its world, through the title. A page without any page-world handler
// has no window.webkit, which the script reads as no handler.
static NSString *const page = @"<!doctype html><meta charset=utf-8><title>loading</title>"
    "<script>const handlers = window.webkit && window.webkit.messageHandlers;"
    "document.title = 'handler ' + (handlers ? typeof handlers['sok-view'] : 'undefined');</script>";

// The theme script that the host adds to a view: the frozen theme value that the first page script reads from window.sokTheme.
static NSString *const themeScript = @"window.sokTheme = Object.freeze({\"scheme\":\"dark\",\"tokens\":{\"surface\":\"#101010\"}});";

// The page reports the scheme that its first script reads, through the title.
static NSString *const themePage = @"<!doctype html><meta charset=utf-8><title>loading</title>"
    "<script>const theme = window.sokTheme;"
    "document.title = 'theme ' + (theme ? theme.scheme : 'undefined');</script>";

static BOOL hasChannelScript(WKWebView *web) {
    for (WKUserScript *script in web.configuration.userContentController.userScripts) {
        if ([script.source isEqualToString:channelScript]) return YES;
    }
    return NO;
}

static void checkMessageLifetime(void) {
    NSHashTable *strings = [[NSHashTable weakObjectsHashTable] retain];
    NSAutoreleasePool *pool = [[NSAutoreleasePool alloc] init];
    NSString *text = [@"message" stringByPaddingToLength:65536 withString:@"x" startingAtIndex:0];
    NSDictionary *body = @{ @"value": text, @"null": NSNull.null };
    NSString *json = sp_document_view_message_json(body);
    NSDictionary *decoded = [NSJSONSerialization JSONObjectWithData:[json dataUsingEncoding:NSUTF8StringEncoding]
        options:0 error:nil];
    check([decoded isEqual:@{ @"message": body }], @"view message encoding preserves the complete body");
    [strings addObject:json];
    [pool drain];
    check(strings.allObjects.count == 0, @"view message encoding releases its temporary JSON string");
    [strings release];
}

// The error that the encoding of body gives, or a failure text when it raises an exception or encodes the body.
static NSString *encodingError(id body) {
    NSString *json = nil;
    @try {
        json = sp_document_view_message_json(body);
    } @catch (NSException *exception) {
        return [NSString stringWithFormat:@"raised %@: %@", exception.name, exception.reason];
    }
    NSDictionary *decoded = [NSJSONSerialization JSONObjectWithData:[json dataUsingEncoding:NSUTF8StringEncoding] options:0 error:nil];
    return [decoded[@"error"] isKindOfClass:NSString.class] ? decoded[@"error"] : [NSString stringWithFormat:@"encoded %@", json];
}

// A page posts a Foundation value, which keeps NaN and Infinity as numbers that JSON cannot write; NSJSONSerialization throws for
// them, so the encoding refuses such a body with the path of the number (docs/spec/native-surfaces.md#view-surfaces, item 8).
static void checkNonFiniteMessage(void) {
    NSDictionary *call = @{ @"sok": @1, @"id": @3, @"command": @"runtime.native.call",
        @"params": @{ @"name": @"changed", @"payload": @{ @"name": @"probe.count", @"value": @(INFINITY), @"version": @1 } } };
    NSString *error = encodingError(call);
    check([error isEqual:@"the view channel message is not JSON: message.params.payload.value is Infinity"],
        [NSString stringWithFormat:@"a view message with an infinite number is refused with its path: %@", error]);
    error = encodingError(@{ @"list": @[ @1, @(NAN) ] });
    check([error isEqual:@"the view channel message is not JSON: message.list[1] is NaN"],
        [NSString stringWithFormat:@"a view message with NaN in a list is refused with its path: %@", error]);
    // A refused reply of the view to a request of the page is passed on as the error of the reply, so the request of the page ends.
    NSString *json = nil;
    @try {
        json = sp_document_view_message_json(@{ @"sok": @1, @"reply": @9, @"result": @{ @"v": @(INFINITY) } });
    } @catch (NSException *exception) {
        json = [NSString stringWithFormat:@"raised %@", exception.reason];
    }
    NSDictionary *reply = json ? [NSJSONSerialization JSONObjectWithData:[json dataUsingEncoding:NSUTF8StringEncoding] options:0 error:nil] : nil;
    check([reply isEqual:@{ @"message": @{ @"sok": @1, @"reply": @9, @"error": @{ @"code": @(-32000),
        @"message": @"the view channel message is not JSON: message.result.v is Infinity" } } }],
        [NSString stringWithFormat:@"a refused reply is passed on as the error of the reply: %@", json]);
    error = encodingError(@(-INFINITY));
    check([error isEqual:@"the view channel message is not JSON: message is -Infinity"],
        [NSString stringWithFormat:@"a view message that is -Infinity is refused: %@", error]);
    error = encodingError(@{ @"at": [NSDate dateWithTimeIntervalSince1970:0] });
    check([error hasPrefix:@"the view channel message is not JSON: message.at is a "] && [error hasSuffix:@", which JSON cannot write"],
        [NSString stringWithFormat:@"a view message with a date is refused with its path and type: %@", error]);
}

int main(void) { @autoreleasepool {
    checkMessageLifetime();
    checkNonFiniteMessage();
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [NSApp finishLaunching];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];

    NSString *temporary = temporaryFolder(@"soksak-view-channel-");
    sp_view_import_map_set(viewImportMapFixture().UTF8String);
    NSString *folder = [temporary stringByAppendingPathComponent:@"plugin"];
    writeFile(folder, @"ui/page.html", page);

    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 100, 500, 400)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    [window setReleasedWhenClosed:NO];
    window.contentView = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 500, 400)] autorelease];
    WKWebView *main = [[[WKWebView alloc] initWithFrame:window.contentView.bounds] autorelease];
    [window.contentView addSubview:main];
    [window orderBack:nil];
    void *surface = sp_surface_create(sp_window_set_main_webview(main.window, main));
    webviewSetFrame(surface, 0, 0, 500, 400);
    webviewSetSurfaceHidden(surface, false);
    NSString *store = [temporary stringByAppendingPathComponent:@"store"];
    viewMessages = [NSMutableArray array];
    viewStates = [NSMutableArray array];

    @autoreleasepool {
        void *view = sp_document_create(surface, store.fileSystemRepresentation, folder.fileSystemRepresentation, "probe", NULL,
            channelScript.UTF8String, false, changed, NULL);
        check(view != NULL, @"a view configuration is created with the channel script");
        sp_document_set_view_message(view, viewMessage, NULL);
        sp_document_place(view, 0, 0, 0, 0, true);
        check(hasChannelScript((WKWebView *)view), @"the view configuration runs the channel script at document start");
        latest = nil;
        check(sp_document_load(view, "soksak://probe/ui/page.html"), @"the view loads the page of its plugin");
        eventWait(@"the view page reports its handler", ^BOOL{ return [latest[@"title"] hasPrefix:@"handler"]; });
        check(viewStates.count > 0, @"the view reports its navigation state");
        BOOL everyLoadingIsBoolean = YES;
        for (NSDictionary *state in viewStates) {
            if (!isJSONBoolean(state[@"loading"])) everyLoadingIsBoolean = NO;
        }
        check(everyLoadingIsBoolean,
            [NSString stringWithFormat:@"every view state reports loading as a JSON boolean: %@", viewStates.lastObject[@"loading"]]);
        // The progress of one load is reported as loading, but the load starts one navigation, so every state counts one navigation.
        BOOL everyCountIsOne = YES;
        for (NSDictionary *state in viewStates) {
            if (![state[@"navigations"] isEqual:@1]) everyCountIsOne = NO;
        }
        check(everyCountIsOne,
            [NSString stringWithFormat:@"every view state of one load counts one navigation: %@", viewStates.lastObject[@"navigations"]]);
        check([latest[@"title"] isEqual:@"handler object"],
            [NSString stringWithFormat:@"the view page has the sok-view handler: %@", latest[@"title"]]);
        eventWait(@"the ready message reaches the view receiver", ^BOOL{ return viewMessages.count > 0; });
        check([viewMessages[0][@"message"][@"event"] isEqual:@"view.ready"]
            && [viewMessages[0][@"message"][@"document"] isEqual:@"doc-1"],
            [NSString stringWithFormat:@"the view receives the ready message: %@", viewMessages[0]]);
        // A message with a number that JSON cannot carry reaches the receiver as the refusal that names the view and the path, and the
        // view keeps its channel (docs/spec/native-surfaces.md#view-surfaces, view channel item 8).
        NSUInteger beforeInfinite = viewMessages.count;
        [(WKWebView *)view evaluateJavaScript:@"window.webkit.messageHandlers['sok-view'].postMessage({sok: 1, id: 7, command: "
            "'runtime.native.call', params: {name: 'changed', payload: {name: 'probe.count', value: Infinity, version: 1}}}); 1"
            completionHandler:nil];
        eventWait(@"the refused message reaches the view receiver", ^BOOL{ return viewMessages.count > beforeInfinite; });
        NSString *refusal = viewMessages.lastObject[@"error"];
        check([refusal isEqual:@"view probe soksak://probe/ui/page.html: the view channel message is not JSON: "
            "message.params.payload.value is Infinity"],
            [NSString stringWithFormat:@"a view message with an infinite number is refused with the view and the path: %@", viewMessages.lastObject]);
        // The refused call is answered in the page with the refusal, so the call of the view ends. The page forwards each window message
        // to the receiver; a marker that the page posts after the refusal arrived comes after the answer, because the native view posts
        // the answer before it passes the refusal on, so the arrival of the marker ends the wait.
        NSUInteger beforeMarker = viewMessages.count;
        [(WKWebView *)view evaluateJavaScript:@"addEventListener('message', (event) => window.webkit.messageHandlers['sok-view']"
            ".postMessage({event: 'probe.window', data: event.data})); window.postMessage({marker: 1}, location.origin); 1"
            completionHandler:nil];
        eventWait(@"the marker of the page reaches the view receiver", ^BOOL{
            for (NSUInteger index = beforeMarker; index < viewMessages.count; index++) {
                if ([viewMessages[index][@"message"][@"data"][@"marker"] isEqual:@1]) return YES;
            }
            return NO;
        });
        NSDictionary *answer = nil;
        for (NSUInteger index = beforeMarker; index < viewMessages.count; index++) {
            NSDictionary *data = viewMessages[index][@"message"][@"data"];
            if ([data[@"id"] isEqual:@7]) answer = data;
        }
        check([answer isEqual:@{ @"sok": @1, @"id": @7, @"error": @{ @"code": @(-32602), @"message": refusal ?: @"" } }],
            [NSString stringWithFormat:@"the refused call is answered in the page with the refusal: %@", answer]);
        // A file of the page that failed to load has its cause beside the report: the outcome of each request of the page.
        NSString *absent = @"soksak://probe/ui/absent.js";
        NSUInteger beforeFailure = viewMessages.count;
        NSArray<NSDictionary *> *failureEvents = capturedEvents(^{
            NSString *script = [NSString stringWithFormat:@"{ const s = document.createElement('script'); s.src = '%@'; "
                "s.onerror = () => window.webkit.messageHandlers['sok-view'].postMessage({event: 'view.error', plugin: 'probe', "
                "reason: 'script %@ failed to load'}); document.head.append(s); }", absent, absent];
            [(WKWebView *)view evaluateJavaScript:script completionHandler:nil];
            eventWait(@"the view reports the file that failed to load", ^BOOL{ return viewMessages.count > beforeFailure; });
        });
        NSString *requests = nil;
        for (NSDictionary *event in failureEvents) {
            NSString *text = event[@"fields"][@"text"];
            if ([event[@"name"] isEqual:@"native.record.error"] && [text containsString:@": requests of the page: "]) requests = text;
        }
        check([requests hasPrefix:[NSString stringWithFormat:@"script %@ failed to load: requests of the page: ", absent]] &&
            [requests containsString:[absent stringByAppendingString:@" not found"]] &&
            [requests containsString:@"soksak://probe/ui/page.html served "],
            [NSString stringWithFormat:@"the report of a file that failed to load names the outcome of each request: %@", requests]);
        // A reload of the view, which the default context menu or the page itself starts, would replace the document whose
        // registrations the main page holds under the same source generation; the view keeps its first document.
        NSUInteger readyMessages = viewMessages.count;
        [(WKWebView *)view evaluateJavaScript:@"location.reload()" completionHandler:nil];
        eventWait(@"the view reports the refused reload", ^BOOL{ return [latest[@"error"] isKindOfClass:NSString.class]; });
        check([latest[@"error"] hasPrefix:@"a view keeps its first document"],
            [NSString stringWithFormat:@"the view refuses a reload of its document: %@", latest[@"error"]]);
        check([latest[@"navigations"] isEqual:@1] && viewMessages.count == readyMessages,
            [NSString stringWithFormat:@"the refused reload starts no navigation and no document: %@ navigations, %lu messages",
                latest[@"navigations"], (unsigned long)viewMessages.count]);
        sp_document_set_view_ended(view, viewEndedReceiver, NULL);
        [(id<WKNavigationDelegate>)view webViewWebContentProcessDidTerminate:(WKWebView *)view];
        check(viewEnded == 1, [NSString stringWithFormat:@"the end of the view process calls the ended receiver once: %d", viewEnded]);
        // The responsiveness notices are delivered through the private navigation delegate selectors, invoked here as WebKit invokes them.
        SEL unresponsive = NSSelectorFromString(@"_webViewWebProcessDidBecomeUnresponsive:");
        SEL responsive = NSSelectorFromString(@"_webViewWebProcessDidBecomeResponsive:");
        sp_document_set_view_responsiveness(view, viewResponsivenessReceiver, NULL);
        check([(id)view respondsToSelector:unresponsive], @"the view responds to _webViewWebProcessDidBecomeUnresponsive:");
        check([(id)view respondsToSelector:responsive], @"the view responds to _webViewWebProcessDidBecomeResponsive:");
        if ([(id)view respondsToSelector:unresponsive]) [(id<SPNavigationDelegatePrivate>)view _webViewWebProcessDidBecomeUnresponsive:(WKWebView *)view];
        check(unresponsiveCalls == 1 && responsiveCalls == 0,
            [NSString stringWithFormat:@"the unresponsive notice calls the receiver once: %d unresponsive, %d responsive", unresponsiveCalls, responsiveCalls]);
        if ([(id)view respondsToSelector:responsive]) [(id<SPNavigationDelegatePrivate>)view _webViewWebProcessDidBecomeResponsive:(WKWebView *)view];
        check(responsiveCalls == 1 && unresponsiveCalls == 1,
            [NSString stringWithFormat:@"the responsive notice calls the receiver once: %d unresponsive, %d responsive", unresponsiveCalls, responsiveCalls]);
        check(viewEnded == 1, @"a responsiveness notice does not end the view process");
        sp_document_close(view);
    }

    @autoreleasepool {
        NSUInteger viewMessageCount = viewMessages.count;
        void *region = sp_document_create(surface, store.fileSystemRepresentation, folder.fileSystemRepresentation, "probe", NULL,
            NULL, false, changed, NULL);
        check(region != NULL, @"a document region is created without a channel script");
        check(!hasChannelScript((WKWebView *)region), @"the region configuration has no channel script");
        sp_document_place(region, 0, 0, 0, 0, true);
        latest = nil;
        check(sp_document_load(region, "soksak://probe/ui/page.html"), @"the region loads the page of its plugin");
        eventWait(@"the region page reports its handler", ^BOOL{ return [latest[@"title"] hasPrefix:@"handler"]; });
        check([latest[@"title"] isEqual:@"handler undefined"],
            [NSString stringWithFormat:@"the region page has no sok-view handler: %@", latest[@"title"]]);
        check(viewMessages.count == viewMessageCount, @"the region sends no message to a view receiver");
        [(id<WKNavigationDelegate>)region webViewWebContentProcessDidTerminate:(WKWebView *)region];
        check(viewEnded == 1, @"the end of a document region does not call the view ended receiver");
        sp_document_close(region);
    }
    @autoreleasepool {
        writeFile(folder, @"ui/theme.html", themePage);
        void *themed = sp_document_create(surface, store.fileSystemRepresentation, folder.fileSystemRepresentation, "probe", NULL,
            channelScript.UTF8String, false, changed, NULL);
        check(themed != NULL, @"a themed view configuration is created");
        sp_document_set_view_message(themed, viewMessage, NULL);
        sp_document_add_user_script(themed, themeScript.UTF8String);
        sp_document_place(themed, 0, 0, 0, 0, true);
        latest = nil;
        check(sp_document_load(themed, "soksak://probe/ui/theme.html"), @"the themed view loads its page");
        eventWait(@"the theme page reports the scheme of its first script", ^BOOL{ return [latest[@"title"] hasPrefix:@"theme"]; });
        check([latest[@"title"] isEqual:@"theme dark"],
            [NSString stringWithFormat:@"the first page script reads the theme from window.sokTheme: %@", latest[@"title"]]);
        sp_document_close(themed);
    }
    @autoreleasepool {
        // A declared overlay of a view is drawn by the DOM of the view itself, so the overlay mask of the native plane must not
        // cut the view: the view is not a native region of the plane, and the input under the overlay goes to the view.
        void *overlayed = sp_document_create(surface, store.fileSystemRepresentation, folder.fileSystemRepresentation, "probe", NULL,
            channelScript.UTF8String, false, changed, NULL);
        check(overlayed != NULL, @"a view configuration is created for the overlay check");
        sp_document_place(overlayed, 0, 0, 0, 0, true);
        WKWebView *overlayedView = (WKWebView *)overlayed;
        NSView *plane = (NSView *)sp_surface_native_plane(surface);
        check(![overlayedView isDescendantOf:plane], @"the view web view is not inside the native plane of its surface");
        double overlay[5] = {0, 0, 0, 0, 1};
        webviewSetSurfaceOverlays(surface, overlay, 1);
        NSPoint point = [overlayedView convertPoint:NSMakePoint(20, 20) toView:nil];
        NSView *hit = [window.contentView hitTest:point];
        check(hit == overlayedView || [hit isDescendantOf:overlayedView],
            @"a visible overlay of a view leaves the input under it with the view");
        webviewSetSurfaceOverlays(surface, NULL, 0);
        sp_document_close(overlayed);
    }
    sp_surface_close(surface);
    [window close];
    if (failures) fprintf(stderr, "%d failures\n", failures);
    return failures ? 1 : 0;
}}
