// The still capture of a document region (docs/spec/native-surfaces.md#region-capture). A local site serves a page with a known
// body. The check requires that sp_document_capture writes a PNG whose pixel size is the region rectangle at the backing scale of
// its window, and that a region that is not shown and a region with no document each reply with their error text without a file.
// The check does not activate the application.
#import <Cocoa/Cocoa.h>
#import <Network/Network.h>
#import <WebKit/WebKit.h>
#import <string.h>
#import "support/event_wait.h"
#import "support/temporary_folder.h"
#import "document_view.h"
#import "webview_geometry.h"
#import "window_facts.h"
#import "capture_sequence.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

// The latest state of the region.
static NSDictionary *latest;

static void changed(void *context, const char *text) {
    (void)context;
    [latest release];
    latest = [[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:text length:strlen(text)] options:0 error:nil] retain];
}

static NSString *pageFor(NSString *path) {
    if ([path isEqualToString:@"/rows"]) {
        return @"<!doctype html><title>Rows</title><style>body{margin:0}.row{position:absolute;left:10px;width:100px;height:20px;"
            "font-size:13px;color:rgb(1,2,3)}</style>"
            "<div class=row id=a style='top:10px'></div><div class=row id=b style='top:40px'></div>"
            "<div class=row id=c style='top:70px'></div>";
    }
    if ([path isEqualToString:@"/tall"]) {
        // A document 1000 points tall in a region 400 points tall: a red top half and a blue bottom half. The page scrolls
        // itself to 300 points, so the scroll capture has a position to restore.
        return @"<!doctype html><title>Tall</title><style>body{margin:0}div{height:500px}</style>"
            "<div style='background:rgb(255,0,0)'></div><div style='background:rgb(0,0,255)'></div>"
            "<script>scrollTo(0, 300);</script>";
    }
    if ([path isEqualToString:@"/many"]) {
        return @"<!doctype html><title>Many</title><body><script>for (let i = 0; i < 501; i++) document.body.appendChild("
            "document.createElement('i'));document.title = 'Many';</script></body>";
    }
    return nil;
}

// An HTTP server that sends one response per request and closes the connection.
static nw_listener_t serve(void) {
    nw_parameters_t parameters = nw_parameters_create_secure_tcp(NW_PARAMETERS_DISABLE_PROTOCOL, NW_PARAMETERS_DEFAULT_CONFIGURATION);
    nw_parameters_set_local_endpoint(parameters, nw_endpoint_create_host("127.0.0.1", "0"));
    nw_listener_t server = nw_listener_create(parameters);
    nw_listener_set_queue(server, dispatch_get_main_queue());
    nw_listener_set_new_connection_handler(server, ^(nw_connection_t connection) {
        nw_connection_set_queue(connection, dispatch_get_main_queue());
        nw_connection_start(connection);
        nw_connection_receive(connection, 1, 65536, ^(dispatch_data_t content, nw_content_context_t context, bool complete, nw_error_t error) {
            NSString *request = content ? [[[NSString alloc] initWithData:(NSData *)content encoding:NSUTF8StringEncoding] autorelease] : @"";
            NSArray<NSString *> *parts = [request componentsSeparatedByString:@" "];
            NSString *body = parts.count >= 2 ? pageFor(parts[1]) : nil;
            NSString *status = body ? @"200 OK" : @"404 Not Found";
            body = body ?: @"missing";
            NSData *bytes = [body dataUsingEncoding:NSUTF8StringEncoding];
            NSString *head = [NSString stringWithFormat:@"HTTP/1.1 %@\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: %lu\r\nConnection: close\r\n\r\n",
                status, (unsigned long)bytes.length];
            NSMutableData *response = [NSMutableData dataWithData:[head dataUsingEncoding:NSUTF8StringEncoding]];
            [response appendData:bytes];
            dispatch_data_t out = dispatch_data_create(response.bytes, response.length, dispatch_get_main_queue(), DISPATCH_DATA_DESTRUCTOR_DEFAULT);
            nw_connection_send(connection, out, NW_CONNECTION_FINAL_MESSAGE_CONTEXT, true, ^(nw_error_t sent) {
                nw_connection_cancel(connection);
            });
        });
    });
    __block BOOL ready = NO;
    nw_listener_set_state_changed_handler(server, ^(nw_listener_state_t state, nw_error_t error) {
        if (state == nw_listener_state_ready) ready = YES;
    });
    nw_listener_start(server);
    eventWait(@"the test server starts", ^BOOL { return ready; });
    return server;
}

static void replied(void *context, const char *json) {
    NSDictionary **slot = (NSDictionary **)context;
    *slot = [[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:json length:strlen(json)] options:0 error:nil] retain];
}

// Captures the region into path and returns the reply, which is an object of the path or of the error.
static NSDictionary *capture(void *document, NSString *options, NSString *path, NSString *step) {
    NSDictionary *reply = nil;
    NSDictionary **slot = &reply;
    sp_document_capture(document, options.UTF8String, path.fileSystemRepresentation, replied, slot);
    eventWait([NSString stringWithFormat:@"the capture of %@ replies", step], ^BOOL { return *slot != nil; });
    return [reply autorelease];
}

static void waitForTitle(NSString *title) {
    eventWait([NSString stringWithFormat:@"the region shows %@", title], ^BOOL {
        return [latest[@"title"] isEqual:title] && ![latest[@"loading"] boolValue];
    });
}

int main(void) { @autoreleasepool {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [NSApp finishLaunching];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    nw_listener_t listener = serve();
    NSString *base = [NSString stringWithFormat:@"http://127.0.0.1:%d/", nw_listener_get_port(listener)];

    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 100, 500, 400)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    [window setReleasedWhenClosed:NO];
    window.contentView = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 500, 400)] autorelease];
    WKWebView *main = [[[WKWebView alloc] initWithFrame:window.contentView.bounds] autorelease];
    [window.contentView addSubview:main];
    [window orderBack:nil];
    void *surface = sp_surface_create(sp_window_set_main_webview(main.window, main));
    if (!surface) { fprintf(stderr, "FAIL: a logical surface is not created\n"); return 1; }
    webviewSetFrame(surface, 0, 0, 500, 400);
    webviewSetSurfaceHidden(surface, false);
    NSString *temporary = temporaryFolder(@"soksak-document-capture-");
    const char *store = [temporary stringByAppendingPathComponent:@"store"].fileSystemRepresentation;
    CGFloat scale = window.backingScaleFactor;

    // A region that has loaded no page refuses the capture and writes no file.
    void *empty = sp_document_create(surface, store, NULL, NULL, NULL, NULL, false, changed, (void *)2);
    if (!empty) { fprintf(stderr, "FAIL: the empty region is not created\n"); return 1; }
    sp_document_place(empty, 0, 0, 0, 0, true);
    NSString *emptyPath = [temporary stringByAppendingPathComponent:@"empty.png"];
    NSDictionary *noDocument = capture(empty, @"{\"mode\":\"still\"}", emptyPath, @"an empty region");
    check([noDocument[@"error"] isEqual:@"document region has no document"], [NSString stringWithFormat:
        @"a region without a document refuses the capture (%@)", noDocument]);
    check(![[NSFileManager defaultManager] fileExistsAtPath:emptyPath], @"a refused capture writes no file");
    sp_document_close(empty);

    void *document = sp_document_create(surface, store, NULL, NULL, NULL, NULL, false, changed, (void *)1);
    if (!document) { fprintf(stderr, "FAIL: the document region is not created\n"); return 1; }
    sp_document_place(document, 0, 0, 0, 0, true);
    sp_document_load(document, [base stringByAppendingString:@"rows"].UTF8String);
    waitForTitle(@"Rows");

    NSString *path = [temporary stringByAppendingPathComponent:@"still.png"];
    NSDictionary *reply = capture(document, @"{\"mode\":\"still\"}", path, @"the rows");
    check([reply[@"path"] isEqual:path], [NSString stringWithFormat:@"the capture replies with the path it wrote (%@)", reply]);
    NSBitmapImageRep *image = [NSBitmapImageRep imageRepWithData:[NSData dataWithContentsOfFile:path]];
    check(image != nil, @"the file is a PNG image");
    check(image.pixelsWide == (NSInteger)llround(500 * scale) && image.pixelsHigh == (NSInteger)llround(400 * scale),
        [NSString stringWithFormat:@"the image has the region rectangle at device pixels (%ldx%ld at scale %.1f)",
            (long)image.pixelsWide, (long)image.pixelsHigh, scale]);

    // A scroll capture of a document taller than the region writes one PNG of the whole document, in document order, and restores
    // the scroll position of the document.
    sp_document_load(document, [base stringByAppendingString:@"tall"].UTF8String);
    waitForTitle(@"Tall");
    eventWait(@"the tall document scrolls to 300 points", ^BOOL {
        return [latest[@"scroll"][@"y"] doubleValue] == 300;
    });
    NSString *scrollPath = [temporary stringByAppendingPathComponent:@"scroll.png"];
    NSDictionary *scrolled = capture(document, @"{\"mode\":\"scroll\"}", scrollPath, @"the tall document");
    check([scrolled[@"path"] isEqual:scrollPath], [NSString stringWithFormat:
        @"the scroll capture replies with the path it wrote (%@)", scrolled]);
    NSBitmapImageRep *whole = [NSBitmapImageRep imageRepWithData:[NSData dataWithContentsOfFile:scrollPath]];
    check(whole.pixelsWide == (NSInteger)llround(500 * scale) && whole.pixelsHigh == (NSInteger)llround(1000 * scale),
        [NSString stringWithFormat:@"the scroll image has the whole document at device pixels (%ldx%ld)",
            (long)whole.pixelsWide, (long)whole.pixelsHigh]);
    NSColor *top = [whole colorAtX:whole.pixelsWide / 2 y:10];
    NSColor *bottom = [whole colorAtX:whole.pixelsWide / 2 y:whole.pixelsHigh - 10];
    check(top.redComponent > 0.9 && top.blueComponent < 0.1, @"the top of the scroll image is the top of the document");
    check(bottom.blueComponent > 0.9 && bottom.redComponent < 0.1, @"the bottom of the scroll image is the bottom of the document");
    // The restored position reaches the region as a document-state event, which can arrive after the reply.
    eventWait(@"the region reports the restored scroll position of 300 points", ^BOOL {
        return [latest[@"scroll"][@"y"] doubleValue] == 300;
    });
    check([latest[@"scroll"][@"y"] doubleValue] == 300,
        [NSString stringWithFormat:@"the scroll capture restores the scroll position (%@)", latest[@"scroll"]]);

    // A sequence takes its frames at the display frames of the window: count bounds the frames, and each frame is a PNG beside the
    // requested path as <stem>-<n>.png. The minimum every is one display frame of the window's screen.
    double minimum = captureSequenceMinimumMilliseconds(window.screen.maximumFramesPerSecond);
    NSString *sequencePath = [temporary stringByAppendingPathComponent:@"sequence.png"];
    NSDictionary *sequence = capture(document, @"{\"mode\":\"sequence\",\"every\":100,\"count\":3}", sequencePath, @"the sequence");
    NSArray *frames = sequence[@"frames"];
    check([sequence[@"count"] isEqual:@3] && frames.count == 3 && sequence[@"limited"] == nil,
        [NSString stringWithFormat:@"a sequence of count 3 replies with its three frames (%@)", sequence]);
    for (NSUInteger n = 1; n <= 3 && frames.count == 3; n++) {
        NSString *framePath = [temporary stringByAppendingPathComponent:[NSString stringWithFormat:@"sequence-%lu.png", (unsigned long)n]];
        check([frames[n - 1] isEqual:framePath] && [[NSFileManager defaultManager] fileExistsAtPath:framePath],
            [NSString stringWithFormat:@"frame %lu is the file %@", (unsigned long)n, framePath]);
    }
    NSBitmapImageRep *frame = [NSBitmapImageRep imageRepWithData:[NSData dataWithContentsOfFile:[temporary stringByAppendingPathComponent:@"sequence-1.png"]]];
    check(frame.pixelsWide == (NSInteger)llround(500 * scale) && frame.pixelsHigh == (NSInteger)llround(400 * scale),
        [NSString stringWithFormat:@"a frame has the region rectangle at device pixels (%ldx%ld)", (long)frame.pixelsWide, (long)frame.pixelsHigh]);

    // A sequence with a for bound ends with that bound, before its count is reached.
    NSDictionary *timed = capture(document, @"{\"mode\":\"sequence\",\"every\":100,\"count\":100,\"for\":250}",
        [temporary stringByAppendingPathComponent:@"timed.png"], @"the timed sequence");
    NSNumber *timedCount = timed[@"count"];
    check(timedCount.integerValue >= 1 && timedCount.integerValue <= 3 && [timed[@"frames"] count] == timedCount.unsignedIntegerValue,
        [NSString stringWithFormat:@"a sequence with for 250 ms ends at the bound (%@)", timed]);

    // A frame that fails to write ends the request with that error, and the error names the frames written before it. The second
    // frame cannot be written because a folder of its name exists.
    NSString *failingBase = [temporary stringByAppendingPathComponent:@"failing.png"];
    [[NSFileManager defaultManager] createDirectoryAtPath:[temporary stringByAppendingPathComponent:@"failing-2.png"]
        withIntermediateDirectories:NO attributes:nil error:nil];
    NSDictionary *blocked = capture(document, @"{\"mode\":\"sequence\",\"every\":100,\"count\":3}", failingBase, @"the blocked sequence");
    NSString *blockedError = blocked[@"error"];
    NSString *firstFrame = [temporary stringByAppendingPathComponent:@"failing-1.png"];
    check(blockedError.length > 0 && [blockedError containsString:firstFrame] && blocked[@"frames"] == nil && blocked[@"path"] == nil,
        [NSString stringWithFormat:@"a failed frame write ends the sequence with an error that names the frames written before it (%@)", blocked]);

    // An every below one display frame of the window's screen is refused at the request, and the reply names that minimum.
    NSDictionary *fast = capture(document, @"{\"mode\":\"sequence\",\"every\":1,\"count\":3}",
        [temporary stringByAppendingPathComponent:@"fast.png"], @"the fast sequence");
    check([fast[@"error"] isEqual:captureSequenceRefusalText(1, minimum)], [NSString stringWithFormat:
        @"an every below the display frame is refused with its minimum (%@)", fast]);

    // A region that is not shown refuses the capture.
    sp_document_place(document, 0, 0, 0, 0, false);
    NSString *hiddenPath = [temporary stringByAppendingPathComponent:@"hidden.png"];
    NSDictionary *hidden = capture(document, @"{\"mode\":\"still\"}", hiddenPath, @"a hidden region");
    check([hidden[@"error"] isEqual:@"document region is not shown"], [NSString stringWithFormat:
        @"a region that is not shown refuses the capture (%@)", hidden]);
    check(![[NSFileManager defaultManager] fileExistsAtPath:hiddenPath], @"a refused capture of a hidden region writes no file");

    sp_document_close(document);
    sp_surface_close(surface);
    [window close];
    [window release];
    nw_listener_cancel(listener);
    printf("%s\n", failures ? "FAIL: document_capture_test" : "PASS: document_capture_test");
    return failures ? 1 : 0;
}}
