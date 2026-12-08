// Checks the binary store of a document region (docs/spec/native-surfaces.md#document-regions): a plugin page uploads bytes
// by POST to soksak://<plugin>/.binary and downloads them by GET to soksak://<plugin>/.binary/<id>, the host refuses an upload
// over 16 MiB, a page over 64 MiB, an upload for another plugin's origin, each request that a page of another origin sends
// in a region of the plugin and an id that is not stored, a download releases
// its id, a native take returns the bytes and releases the id, a native put stores bytes under a new id with the bounds of
// an upload, closing the region releases every id it holds, and the
// upload body reader reads a streamed body, refuses one over the limit after one chunk past it, reports a read failure,
// and refuses a request with neither body form.
#import <Cocoa/Cocoa.h>
#import <Network/Network.h>
#import <WebKit/WebKit.h>
#import "support/records.h"
#import "support/temporary_folder.h"
#import "document_upload_body.h"
#import "document_view.h"
#import "webview_geometry.h"
#import "window_facts.h"
#import "support/event_wait.h"

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static NSDictionary *latest;
static NSMutableArray<id> *messages;

static void changed(void *context, const char *text) {
    (void)context;
    latest = [[NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:text length:strlen(text)] options:0 error:nil] retain];
}

static void message(void *context, const char *text) {
    (void)context;
    NSDictionary *value = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:text length:strlen(text)] options:0 error:nil];
    [messages addObject:value[@"message"] ?: value];
}

static void writeFile(NSString *root, NSString *path, NSString *text) {
    NSString *file = [root stringByAppendingPathComponent:path];
    [[NSFileManager defaultManager] createDirectoryAtPath:file.stringByDeletingLastPathComponent
        withIntermediateDirectories:YES attributes:nil error:nil];
    [text writeToFile:file atomically:YES encoding:NSUTF8StringEncoding error:nil];
}

// The reply of the page to one command. The page receives its own command first, because the message script forwards
// the messages that the window receives, and then posts exactly one reply.
static NSDictionary *ask(void *document, NSDictionary *command) {
    NSUInteger index = messages.count;
    NSData *json = [NSJSONSerialization dataWithJSONObject:command options:0 error:nil];
    NSString *text = [[NSString alloc] initWithData:json encoding:NSUTF8StringEncoding];
    check(sp_document_post(document, text.UTF8String), [NSString stringWithFormat:@"the page receives the command %@", text]);
    eventWait([NSString stringWithFormat:@"the page answers %@", text], ^BOOL{ return messages.count >= index + 2; });
    return messages[index + 1];
}

static BOOL isBinaryId(id value) {
    if (![value isKindOfClass:NSString.class]) return NO;
    NSString *text = value;
    if (text.length != 32) return NO;
    for (NSUInteger index = 0; index < text.length; index++) {
        unichar character = [text characterAtIndex:index];
        if (!((character >= '0' && character <= '9') || (character >= 'a' && character <= 'f'))) return NO;
    }
    return YES;
}

static BOOL storeClosed;
static NSString *storeError;

static void recordStoreClosed(void *context, const char *error) {
    (void)context;
    storeClosed = YES;
    if (error) storeError = [@(error) retain];
}

// The bytes of a take hold the pattern that the page uploads: the byte at index i is i modulo 256.
static BOOL matchesPattern(const unsigned char *bytes, size_t length) {
    for (size_t i = 0; i < length; i++) if (bytes[i] != (unsigned char)(i & 255)) return NO;
    return YES;
}

static const size_t kMiB = 1024 * 1024;

// An input stream of the pattern bytes: it delivers length bytes and counts them in delivered. When failAt is not NSNotFound,
// it delivers failAt bytes and then fails its read with an error.
@interface PatternInputStream : NSInputStream {
    NSUInteger _length;
    NSUInteger _failAt;
    NSUInteger _position;
    NSUInteger _delivered;
    BOOL _failed;
}
- (instancetype)initWithLength:(NSUInteger)length failAt:(NSUInteger)failAt;
- (NSUInteger)delivered;
@end

@implementation PatternInputStream
- (instancetype)initWithLength:(NSUInteger)length failAt:(NSUInteger)failAt {
    self = [super init];
    if (self) {
        _length = length;
        _failAt = failAt;
    }
    return self;
}

- (NSUInteger)delivered {
    return _delivered;
}

- (void)open {
}

- (void)close {
}

- (NSInteger)read:(uint8_t *)buffer maxLength:(NSUInteger)maxLength {
    if (_failAt != NSNotFound && _position >= _failAt) {
        _failed = YES;
        return -1;
    }
    NSUInteger end = _failAt != NSNotFound && _failAt < _length ? _failAt : _length;
    if (_position >= end) return 0;
    NSUInteger count = MIN(maxLength, end - _position);
    for (NSUInteger index = 0; index < count; index++) buffer[index] = (uint8_t)((_position + index) & 255);
    _position += count;
    _delivered += count;
    return (NSInteger)count;
}

- (BOOL)hasBytesAvailable {
    return !_failed && _position < _length;
}

- (NSStreamStatus)streamStatus {
    return _failed ? NSStreamStatusError : NSStreamStatusOpen;
}

- (NSError *)streamError {
    if (!_failed) return nil;
    return [NSError errorWithDomain:NSPOSIXErrorDomain code:EIO userInfo:@{ NSLocalizedDescriptionKey: @"injected read failure" }];
}
@end

static NSURLRequest *uploadRequest(NSInputStream *stream) {
    NSMutableURLRequest *request = [NSMutableURLRequest requestWithURL:[NSURL URLWithString:@"soksak://probe/.binary"]];
    request.HTTPMethod = @"POST";
    request.HTTPBodyStream = stream;
    return request;
}

// The upload body reader of a stream body (sp_document_upload_body): a 1 MiB stream is read byte-equal, a stream over the
// 16 MiB limit is refused after reading at most one chunk past the limit, a stream that fails mid-read reports its error,
// and a request with neither body form gives the 400 text of the binary store.
static void checkUploadBodies(void) {
    const NSUInteger chunk = 64 * 1024;
    const NSUInteger limit = 16 * kMiB;
    NSError *error = nil;

    // An HTTPBody is returned as the object that the request holds, without a copy.
    NSData *fixed = [NSData dataWithBytes:"abc" length:3];
    NSMutableURLRequest *plain = [NSMutableURLRequest requestWithURL:[NSURL URLWithString:@"soksak://probe/.binary"]];
    plain.HTTPBody = fixed;
    NSData *body = sp_document_upload_body(plain, limit, &error);
    check(body == fixed && error == nil, @"an HTTPBody is returned without a copy");

    PatternInputStream *small = [[[PatternInputStream alloc] initWithLength:kMiB failAt:NSNotFound] autorelease];
    error = nil;
    body = sp_document_upload_body(uploadRequest(small), limit, &error);
    check(body != nil && error == nil && body.length == kMiB && matchesPattern(body.bytes, body.length),
        [NSString stringWithFormat:@"a 1 MiB stream body is read byte-equal: %@ (%lu bytes)",
            error.localizedDescription ?: @"ok", (unsigned long)body.length]);

    PatternInputStream *big = [[[PatternInputStream alloc] initWithLength:32 * kMiB failAt:NSNotFound] autorelease];
    error = nil;
    body = sp_document_upload_body(uploadRequest(big), limit, &error);
    check(body != nil && error == nil && body.length > limit && body.length <= limit + chunk,
        [NSString stringWithFormat:@"a stream over 16 MiB is read to one chunk past the limit: %@ (%lu bytes)",
            error.localizedDescription ?: @"ok", (unsigned long)body.length]);
    check(big.delivered == body.length && big.delivered <= limit + chunk,
        [NSString stringWithFormat:@"the stream over 16 MiB delivers at most one chunk past the limit: %lu bytes read",
            (unsigned long)big.delivered]);

    PatternInputStream *broken = [[[PatternInputStream alloc] initWithLength:kMiB failAt:256 * 1024] autorelease];
    error = nil;
    body = sp_document_upload_body(uploadRequest(broken), limit, &error);
    check(body == nil && [error.localizedDescription containsString:@"injected read failure"],
        [NSString stringWithFormat:@"a stream that fails mid-read reports its error: %@", error.localizedDescription ?: @"no error"]);

    NSURLRequest *empty = [NSURLRequest requestWithURL:[NSURL URLWithString:@"soksak://probe/.binary"]];
    error = nil;
    body = sp_document_upload_body(empty, limit, &error);
    check(body == nil && [error.localizedDescription isEqualToString:@"the upload has no body that WebKit delivers as HTTPBody or HTTPBodyStream"],
        [NSString stringWithFormat:@"a request with neither body gives the 400 text: %@", error.localizedDescription ?: @"no error"]);
}

// The page of another origin that a region of the plugin loads. The host posts no message to a page outside the plugin, so
// the test calls run(command) in the page: it answers after it fetches, loads as an image or uploads to the binary path of
// the plugin.
static NSString *const kOtherOriginPage = @"<!doctype html><title>web</title><script>"
    "window.run = async (command) => {"
    "const address = `soksak://probe/.binary/${command.id}`;"
    "if (command.run === 'fetch') { try { await fetch(address); return 'answered'; } catch (error) { return 'network error'; } }"
    "if (command.run === 'image') { await new Promise((settle) => {"
    " const image = new Image(); image.onload = image.onerror = settle; image.src = address; }); return 'settled'; }"
    "if (command.run === 'upload') { try {"
    " await fetch('soksak://probe/.binary', { method: 'POST', body: new Uint8Array([1, 2, 3]) }); return 'answered'; }"
    " catch (error) { return 'network error'; } }"
    "return 'unknown command ' + command.run; };"
    "</script>";

// The answer of the page of another origin to one command, which the page returns from run(command).
static NSDictionary *askPage(void *document, NSDictionary *command) {
    WKWebView *view = (WKWebView *)document;
    __block BOOL done = NO;
    __block id result = nil;
    __block NSError *failure = nil;
    [view callAsyncJavaScript:@"return await run(command);" arguments:@{ @"command": command } inFrame:nil
        inContentWorld:WKContentWorld.pageWorld completionHandler:^(id value, NSError *error) {
            result = [value retain];
            failure = [error retain];
            done = YES;
        }];
    eventWait([NSString stringWithFormat:@"the page answers %@", command], ^BOOL{ return done; });
    check(failure == nil, [NSString stringWithFormat:@"the page runs the command %@: %@", command, failure]);
    return @{ @"result": [result autorelease] ?: [NSNull null] };
}

// Answers each request of the local HTTP server with the page of another origin.
static nw_listener_t serveOtherOrigin(void) {
    nw_parameters_t parameters = nw_parameters_create_secure_tcp(NW_PARAMETERS_DISABLE_PROTOCOL, NW_PARAMETERS_DEFAULT_CONFIGURATION);
    nw_parameters_set_local_endpoint(parameters, nw_endpoint_create_host("127.0.0.1", "0"));
    nw_listener_t server = nw_listener_create(parameters);
    nw_listener_set_queue(server, dispatch_get_main_queue());
    nw_listener_set_new_connection_handler(server, ^(nw_connection_t connection) {
        nw_connection_set_queue(connection, dispatch_get_main_queue());
        nw_connection_start(connection);
        nw_connection_receive(connection, 1, 65536, ^(dispatch_data_t content, nw_content_context_t context, bool complete, nw_error_t error) {
            NSData *body = [kOtherOriginPage dataUsingEncoding:NSUTF8StringEncoding];
            NSString *head = [NSString stringWithFormat:@"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n"
                "Content-Length: %lu\r\nConnection: close\r\n\r\n", (unsigned long)body.length];
            NSMutableData *response = [NSMutableData dataWithData:[head dataUsingEncoding:NSUTF8StringEncoding]];
            [response appendData:body];
            dispatch_data_t out = dispatch_data_create(response.bytes, response.length, dispatch_get_main_queue(),
                DISPATCH_DATA_DESTRUCTOR_DEFAULT);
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
    eventWait(@"the HTTP server starts", ^BOOL { return ready; });
    return server;
}

// The binary path refuses each request of a page of another origin in a region of the plugin with 403, before the method and
// the body: a fetch, which sends the Origin of the page, an image, which sends no Origin and is judged by the main document, an
// upload and a navigation of the main document to the path. The id of a native put stays stored.
static void checkOtherOrigin(void *surface, NSString *store, NSString *folder) {
    nw_listener_t server = serveOtherOrigin();
    NSString *origin = [NSString stringWithFormat:@"http://127.0.0.1:%d", nw_listener_get_port(server)];
    NSString *page = [origin stringByAppendingString:@"/page.html"];
    void *document = sp_document_create(surface, store.fileSystemRepresentation, folder.fileSystemRepresentation, "probe", NULL, NULL,
        false, changed, NULL);
    check(document != NULL, @"a region of the plugin for a page of another origin is created");
    sp_document_set_message(document, message, NULL);
    sp_document_place(document, 0, 0, 0, 0, true);
    check(sp_document_load(document, page.UTF8String), @"a region loads the page of another origin");
    eventWait(@"the page of another origin loads", ^BOOL{ return [latest[@"title"] isEqual:@"web"] && [latest[@"loading"] isEqual:@NO]; });
    char putId[33] = {0};
    char *putError = sp_document_binary_put(document, "web", 3, "text/plain", putId);
    check(putError == NULL, [NSString stringWithFormat:@"a native put into the region of the page of another origin: %s", putError ?: "ok"]);
    free(putError);
    // A block cannot capture the array, so the blocks read the identifier as a string.
    NSString *putText = @(putId);
    NSString *address = [NSString stringWithFormat:@"soksak://probe/.binary/%@", putText];
    NSString *download = [NSString stringWithFormat:@"%@ is sent by %@, not by a document of plugin probe", address, origin];
    NSString *upload = [NSString stringWithFormat:@"soksak://probe/.binary is sent by %@, not by a document of plugin probe", origin];
    NSArray<NSArray<NSString *> *> *cases = @[
        @[ @"fetch", download, @"a download that the page of another origin fetches is refused" ],
        @[ @"image", download, @"a download that an image of the page of another origin loads is refused" ],
        @[ @"upload", upload, @"an upload of the page of another origin is refused" ],
    ];
    for (NSArray<NSString *> *item in cases) {
        __block NSDictionary *answer = nil;
        NSString *records = capturedRecords(^{ answer = askPage(document, @{ @"run": item[0], @"id": putText }); });
        check([records containsString:item[1]], [NSString stringWithFormat:@"%@: %@", item[2], records]);
        if (![item[0] isEqual:@"image"])
            check([answer[@"result"] isEqual:@"network error"], [NSString stringWithFormat:@"the page of another origin reads no answer: %@", answer]);
    }
    NSString *records = capturedRecords(^{
        __block BOOL started = NO;
        [(WKWebView *)document evaluateJavaScript:[NSString stringWithFormat:@"location.href = '%@'; true", address]
            completionHandler:^(id value, NSError *error) { started = YES; }];
        eventWait(@"the page of another origin starts the navigation", ^BOOL{ return started; });
        eventWait(@"the navigation to the binary path ends", ^BOOL{ return [latest[@"url"] isEqual:address] && [latest[@"loading"] isEqual:@NO]; });
    });
    // WKWebView.URL is the address of the navigation or still the page that navigates when the request starts, so the reason
    // names the load of the main document or the origin of the page.
    NSString *load = [NSString stringWithFormat:@"%@ is a load of the main document, not a request of a document of plugin probe", address];
    check([records containsString:download] || [records containsString:load],
        [NSString stringWithFormat:@"a navigation of the page of another origin to the binary path is refused: %@", records]);
    void *bytes = NULL;
    size_t length = 0;
    const char *error = sp_document_binary_take(document, putId, &bytes, &length);
    check(error == NULL && length == 3 && memcmp(bytes, "web", 3) == 0,
        [NSString stringWithFormat:@"the refused requests keep the id stored: %s", error ?: "ok"]);
    free(bytes);
    sp_document_close(document);
    nw_listener_cancel(server);
}

int main(void) { @autoreleasepool {
    checkUploadBodies();
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
    [NSApp finishLaunching];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    messages = [NSMutableArray new];

    NSString *temporary = temporaryFolder(@"soksak-document-binary-");
    NSString *folder = [temporary stringByAppendingPathComponent:@"plugin"];
    // The page answers each command with one message. A fetch that the host refuses without a response of its own, or
    // that a cross-origin page cannot read, is answered as refused.
    writeFile(folder, @"ui/binary/index.html", @"<!doctype html><title>loading</title><script type=module src=./main.js></script>");
    writeFile(folder, @"ui/binary/main.js", @"document.title = `ready ${location.origin}`;"
        "const pattern = (size) => { const bytes = new Uint8Array(size); for (let i = 0; i < size; i++) bytes[i] = i & 255; return bytes; };"
        "const matches = (bytes) => { for (let i = 0; i < bytes.length; i++) if (bytes[i] !== (i & 255)) return false; return true; };"
        "const upload = async (size) => {"
        "const response = await fetch('soksak://probe/.binary', { method: 'POST', body: pattern(size), headers: { 'Content-Type': 'application/x-test' } });"
        "return { status: response.status, body: await response.json() }; };"
        "const download = async (id) => {"
        "const response = await fetch(`soksak://probe/.binary/${id}`);"
        "const bytes = new Uint8Array(await response.arrayBuffer());"
        "return { status: response.status, type: response.headers.get('Content-Type'), length: response.headers.get('Content-Length'), size: bytes.length, equal: matches(bytes) }; };"
        "addEventListener('message', async (event) => {"
        "if (event.source !== window || !event.data || !event.data.run) return;"
        "const command = event.data;"
        "let result;"
        "try {"
        "if (command.run === 'upload') result = await upload(command.size);"
        "else if (command.run === 'download') result = await download(command.id);"
        "else if (command.run === 'upload-other') {"
        "try { const response = await fetch('soksak://other/.binary', { method: 'POST', body: pattern(1) }); result = { refused: false, status: response.status }; }"
        "catch (error) { result = { refused: true }; }"
        "} else result = { error: 'unknown command ' + command.run };"
        "} catch (error) { result = { error: String(error) }; }"
        "postMessage(result, location.origin); });");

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
    // The document and every autoreleased reference to it live in this pool, so the closed document and its data store are
    // released before the store ends.
    @autoreleasepool {
        void *document = sp_document_create(surface, store.fileSystemRepresentation, folder.fileSystemRepresentation, "probe", NULL, NULL, false, changed, NULL);
        check(document != NULL, @"a document region is created with the folder of its plugin");
        sp_document_set_message(document, message, NULL);
        sp_document_place(document, 0, 0, 0, 0, true);
        check(sp_document_load(document, "soksak://probe/ui/binary/index.html"), @"a region loads the binary page");
        eventWait(@"the binary page runs", ^BOOL{ return [latest[@"title"] hasPrefix:@"ready"]; });

        // A 1 MiB upload returns its id and length, and the download returns the same bytes once.
        NSDictionary *uploaded = ask(document, @{ @"run": @"upload", @"size": @(kMiB) });
        check([uploaded[@"status"] isEqual:@200], [NSString stringWithFormat:@"a 1 MiB upload is stored: %@", uploaded]);
        check([uploaded[@"body"][@"length"] isEqual:@(kMiB)], [NSString stringWithFormat:@"the upload reports its length: %@", uploaded]);
        NSString *first = uploaded[@"body"][@"id"];
        check(isBinaryId(first), [NSString stringWithFormat:@"the upload answers a 32-character lowercase hex id: %@", first]);

        NSDictionary *downloaded = ask(document, @{ @"run": @"download", @"id": first ?: @"" });
        check([downloaded[@"status"] isEqual:@200] && [downloaded[@"equal"] isEqual:@YES] && [downloaded[@"size"] isEqual:@(kMiB)],
            [NSString stringWithFormat:@"a 1 MiB download returns the uploaded bytes: %@", downloaded]);
        check([downloaded[@"type"] isEqual:@"application/x-test"] && [downloaded[@"length"] isEqual:[@(kMiB) stringValue]],
            [NSString stringWithFormat:@"the download keeps the content type and the content length: %@", downloaded]);

        NSDictionary *again = ask(document, @{ @"run": @"download", @"id": first ?: @"" });
        check([again[@"status"] isEqual:@404], [NSString stringWithFormat:@"a second download of the same id is not found: %@", again]);

        // A native take returns the bytes of an id and releases it; the second take fails.
        NSDictionary *second = ask(document, @{ @"run": @"upload", @"size": @(kMiB) });
        NSString *taken = second[@"body"][@"id"];
        check(isBinaryId(taken), [NSString stringWithFormat:@"a second upload is stored: %@", second]);
        check(sp_document_binary_count(document) == 1, [NSString stringWithFormat:@"the region holds one id: %zu", sp_document_binary_count(document)]);
        void *bytes = NULL;
        size_t length = 0;
        const char *error = sp_document_binary_take(document, taken.UTF8String, &bytes, &length);
        check(error == NULL, [NSString stringWithFormat:@"a native take of a stored id returns its bytes: %s", error ?: "ok"]);
        check(length == kMiB && bytes != NULL && matchesPattern(bytes, length),
            [NSString stringWithFormat:@"the taken bytes are the uploaded 1 MiB: %zu", length]);
        free(bytes);
        const char *again_take = sp_document_binary_take(document, taken.UTF8String, &bytes, &length);
        check(again_take != NULL, @"a native take releases the id, so a second take of it fails");
        check(sp_document_binary_count(document) == 0, [NSString stringWithFormat:@"the take leaves no id: %zu", sp_document_binary_count(document)]);

        // A native put stores bytes under a new id with the bounds of an upload, and the page downloads them once.
        NSMutableData *pattern = [NSMutableData dataWithLength:kMiB];
        for (size_t i = 0; i < kMiB; i++) ((unsigned char *)pattern.mutableBytes)[i] = (unsigned char)(i & 255);
        char putId[33] = {0};
        char *putError = sp_document_binary_put(document, pattern.bytes, pattern.length, "image/png", putId);
        NSString *put = @(putId);
        check(putError == NULL && isBinaryId(put),
            [NSString stringWithFormat:@"a native put stores the bytes under a new id: %s (%@)", putError ?: "ok", put]);
        free(putError);
        check(sp_document_binary_count(document) == 1, [NSString stringWithFormat:@"the put holds one id: %zu", sp_document_binary_count(document)]);
        NSDictionary *putDownload = ask(document, @{ @"run": @"download", @"id": put });
        check([putDownload[@"status"] isEqual:@200] && [putDownload[@"equal"] isEqual:@YES] && [putDownload[@"size"] isEqual:@(kMiB)]
            && [putDownload[@"type"] isEqual:@"image/png"],
            [NSString stringWithFormat:@"the page downloads the put bytes with their type: %@", putDownload]);
        NSDictionary *putAgain = ask(document, @{ @"run": @"download", @"id": put });
        check([putAgain[@"status"] isEqual:@404] && sp_document_binary_count(document) == 0,
            [NSString stringWithFormat:@"the download releases the put id: %@", putAgain]);
        char refusedId[33] = {0};
        char *emptyPut = sp_document_binary_put(document, pattern.bytes, 0, "image/png", refusedId);
        check(emptyPut && strcmp(emptyPut, "the put holds no bytes") == 0 && sp_document_binary_count(document) == 0,
            [NSString stringWithFormat:@"a put of no bytes is refused and stores nothing: %s", emptyPut ?: "stored"]);
        free(emptyPut);
        NSMutableData *oversized = [NSMutableData dataWithLength:16 * kMiB + 1];
        char *bigPut = sp_document_binary_put(document, oversized.bytes, oversized.length, "image/png", refusedId);
        check(bigPut && strcmp(bigPut, "the put is over the limit of 16777216 bytes") == 0 && sp_document_binary_count(document) == 0,
            [NSString stringWithFormat:@"a put over 16 MiB is refused and stores nothing: %s", bigPut ?: "stored"]);
        free(bigPut);
        char *untypedPut = sp_document_binary_put(document, pattern.bytes, pattern.length, NULL, refusedId);
        check(untypedPut && strcmp(untypedPut, "the put has no content type") == 0 && sp_document_binary_count(document) == 0,
            [NSString stringWithFormat:@"a put without a content type is refused and stores nothing: %s", untypedPut ?: "stored"]);
        free(untypedPut);

        // An upload over 16 MiB is refused with 413 and stores nothing.
        NSDictionary *big = ask(document, @{ @"run": @"upload", @"size": @(17 * kMiB) });
        check([big[@"status"] isEqual:@413], [NSString stringWithFormat:@"a 17 MiB upload is refused with 413: %@", big]);
        check(sp_document_binary_count(document) == 0, @"a refused upload stores nothing");

        // An upload for another plugin's origin is refused, and it stores nothing.
        NSDictionary *other = ask(document, @{ @"run": @"upload-other" });
        check([other[@"refused"] isEqual:@YES], [NSString stringWithFormat:@"an upload to another plugin's origin is refused: %@", other]);
        check(sp_document_binary_count(document) == 0, @"a refused upload to another origin stores nothing");

        // Four 16 MiB uploads fill the page limit of 64 MiB; a fifth byte is refused with 413.
        for (int index = 0; index < 4; index++) {
            NSDictionary *full = ask(document, @{ @"run": @"upload", @"size": @(16 * kMiB) });
            check([full[@"status"] isEqual:@200], [NSString stringWithFormat:@"16 MiB upload %d of the page is stored: %@", index + 1, full]);
        }
        NSDictionary *over = ask(document, @{ @"run": @"upload", @"size": @1 });
        check([over[@"status"] isEqual:@413], [NSString stringWithFormat:@"an upload over the page limit of 64 MiB is refused with 413: %@", over]);
        check(sp_document_binary_count(document) == 4, [NSString stringWithFormat:@"the region holds the four uploads: %zu", sp_document_binary_count(document)]);
        char pageId[33] = {0};
        char *pagePut = sp_document_binary_put(document, pattern.bytes, 1, "image/png", pageId);
        check(pagePut && strcmp(pagePut, "the binary store of the page would hold 67108865 bytes, over the limit of 67108864 bytes") == 0
            && sp_document_binary_count(document) == 4,
            [NSString stringWithFormat:@"a put over the page limit of 64 MiB is refused and stores nothing: %s", pagePut ?: "stored"]);
        free(pagePut);

        // Closing the region releases every id it holds. The count reads the region after it closes, so the test keeps
        // the region alive until the count is read.
        id region = (id)document;
        [region retain];
        sp_document_close(document);
        check(sp_document_binary_count((void *)region) == 0,
            [NSString stringWithFormat:@"closing the region releases its ids: %zu", sp_document_binary_count((void *)region)]);
        char closedId[33] = {0};
        char *closedPut = sp_document_binary_put((void *)region, pattern.bytes, pattern.length, "image/png", closedId);
        check(closedPut && strcmp(closedPut, "the document region is closed") == 0 && sp_document_binary_count((void *)region) == 0,
            [NSString stringWithFormat:@"a put into a closed region is refused: %s", closedPut ?: "stored"]);
        free(closedPut);
        [region release];
        checkOtherOrigin(surface, store, folder);
    }
    // The store ends before the check removes its folder, so the network process writes nothing into it afterward.
    sp_document_store_close(store.fileSystemRepresentation, recordStoreClosed, NULL);
    eventWait(@"the data store ends", ^BOOL{ return storeClosed; });
    check(storeError == nil, [NSString stringWithFormat:@"the data store ends without an error: %@", storeError]);
    sp_surface_close(surface);
    [window close];
    if (failures) fprintf(stderr, "%d failures\n", failures);
    return failures ? 1 : 0;
}}
