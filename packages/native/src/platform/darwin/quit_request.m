#import <Cocoa/Cocoa.h>
#import "quit_request.h"
#import "application_log.h"
#import "observe_objc.h"

// Holds the quit event and notifies the host. applicationShouldTerminate: of the application framework replies cancel
// while windows are saving, so the quit request of the operating system runs the quit request of the host instead of that path and replies just before the host ends.
@interface SPQuitRequest : NSObject
@property(copy) void (^request)(int senderPid, const char *sender);
@property(retain) NSMutableArray<NSValue *> *suspended;
@property(retain) NSMutableArray<NSAppleEventDescriptor *> *replies;
- (void)handleQuit:(NSAppleEventDescriptor *)event withReplyEvent:(NSAppleEventDescriptor *)reply;
@end

@implementation SPQuitRequest
- (void)handleQuit:(NSAppleEventDescriptor *)event withReplyEvent:(NSAppleEventDescriptor *)reply {
    sp_observe_delivered("quit_request");
    // The Apple event manager names the process that sent an event; a sender that runs is named by its bundle identifier or name.
    int senderPid = [event attributeDescriptorForKeyword:keySenderPIDAttr].int32Value;
    NSRunningApplication *running = senderPid > 0 ? [NSRunningApplication runningApplicationWithProcessIdentifier:senderPid] : nil;
    NSString *sender = running.bundleIdentifier ?: running.localizedName;
    NSAppleEventManagerSuspensionID suspension = [[NSAppleEventManager sharedAppleEventManager] suspendCurrentAppleEvent];
    if (suspension) {
        [self.suspended addObject:[NSValue valueWithPointer:suspension]];
        [self.replies addObject:reply];
    }
    self.request(senderPid, sender.UTF8String);
}
- (void)dealloc { [_request release]; [_suspended release]; [_replies release]; [super dealloc]; }
@end

static SPQuitRequest *quitRequest;

bool sp_quit_request_install(void (^request)(int senderPid, const char *sender)) {
    NSCAssert(NSThread.isMainThread, @"quit request registration requires the AppKit thread");
    if (quitRequest) return false;
    quitRequest = [[SPQuitRequest alloc] init];
    quitRequest.request = request;
    quitRequest.suspended = [NSMutableArray array];
    quitRequest.replies = [NSMutableArray array];
    if (!sp_observe_apple_event("quit_request", SP_OBSERVE_RECORD, quitRequest, @selector(handleQuit:withReplyEvent:), kCoreEventClass, kAEQuitApplication)) {
        [quitRequest release];
        quitRequest = nil;
        return false;
    }
    return true;
}

// Resumes every suspended event; with an error, the reply of each carries it first.
static void resumeSuspended(OSErr error) {
    NSArray<NSValue *> *suspended = [[quitRequest.suspended copy] autorelease];
    NSArray<NSAppleEventDescriptor *> *replies = [[quitRequest.replies copy] autorelease];
    [quitRequest.suspended removeAllObjects];
    [quitRequest.replies removeAllObjects];
    for (NSUInteger index = 0; index < suspended.count; index++) {
        if (error != noErr) {
            [replies[index] setParamDescriptor:[NSAppleEventDescriptor descriptorWithInt32:error] forKeyword:keyErrorNumber];
        }
        [[NSAppleEventManager sharedAppleEventManager] resumeWithSuspensionID:suspended[index].pointerValue];
    }
}

void sp_quit_request_answer(void) {
    NSCAssert(NSThread.isMainThread, @"quit request answers require the AppKit thread");
    sp_log_info("quit request", "the host answered the quit request");
    resumeSuspended(noErr);
}

void sp_quit_request_cancel(void) {
    NSCAssert(NSThread.isMainThread, @"quit request answers require the AppKit thread");
    sp_log_info("quit request", "the host cancelled the quit request");
    resumeSuspended(userCanceledErr);
}

int sp_quit_request_event_type(void) {
    NSCAssert(NSThread.isMainThread, @"the current event is read on the AppKit thread");
    NSEvent *event = NSApp.currentEvent;
    return event ? (int)event.type : -1;
}
