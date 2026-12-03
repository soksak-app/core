// Sends physical keys to the active key window and checks the composition result of the macOS Korean 2-set input method.
//
// The input method handles only the active input context of the key window, so this check activates the application and takes the focus,
// and during the check switches the input source between English and Korean 2-set. At the end it restores the previous input source and the previous application.
// It is not part of make test and runs only by make test-app-activation. It fails if the Korean 2-set input source is not enabled.
// Keys are sent through the same -[NSWindow sendEvent:] path as the endpoint injector. The check first confirms that the AppKit text view control produces
// the correct document through this path, records the callbacks of a minimal input client without a document as measured values,
// and then checks that the image region commits exactly the order reported by the user (Hangul after ddd).
#import <Cocoa/Cocoa.h>
#import <Carbon/Carbon.h>
#import <WebKit/WebKit.h>
#include <unistd.h>
#import "event_ring.h"
#import "image_region.h"
#import "input_inject.h"
#import "input_source.h"
#import "support/event_wait.h"
#import "support/ime_cli.h"
#import "support/ime_reference_state.h"
#import "support/ime_source_restore.h"
#import "support/ime_wire_document.h"
#import "support/records.h"
#import "webview_geometry.h"
#import "window_facts.h"
#import "support/surface_view.h"

static NSString *const ABC = @"com.apple.keylayout.ABC";
static NSString *const KOREAN_2SET = @"com.apple.inputmethod.Korean.2SetKorean";
static NSString *runSource = nil;  // The input source to return to when a run ends early.
static BOOL focusedSourceTrace = NO;

static int failures = 0;

static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

static NSMutableArray<NSDictionary *> *events = nil;

static void regionEvent(void *context, const char *json) {
    NSData *data = [NSData dataWithBytes:json length:strlen(json)];
    NSDictionary *event = [NSJSONSerialization JSONObjectWithData:data options:0 error:NULL];
    [events addObject:event ?: @{@"type": @"invalid", @"raw": [NSString stringWithUTF8String:json]}];
}

// A change of the selected input source of the system is posted to every process as a distributed notification. Its
// observer wakes the waits, so a wait for a source judges again when the source changes, also while the application is not
// active.
static void inputSourceChanged(CFNotificationCenterRef center, void *observer, CFNotificationName name, const void *object,
    CFDictionaryRef userInfo) {
    (void)center; (void)observer; (void)name; (void)object; (void)userInfo;
    eventWake();
}

static NSString *currentSourceID(void) {
    char *identifier = sp_input_source_current();
    NSString *result = identifier ? [NSString stringWithUTF8String:identifier] : nil;
    free(identifier);
    return result;
}

static NSDictionary *sourceProbeSnapshot(void) {
    NSRunningApplication *frontmost = NSWorkspace.sharedWorkspace.frontmostApplication;
    return @{ @"source": currentSourceID() ?: [NSNull null],
        @"frontmostPID": @(frontmost.processIdentifier), @"processPID": @(getpid()) };
}

static NSDictionary *independentSourceProbe(NSString *executable, NSString **failure) {
    NSTask *task = [[[NSTask alloc] init] autorelease];
    NSPipe *pipe = [NSPipe pipe];
    task.executableURL = [NSURL fileURLWithPath:executable];
    task.arguments = @[];
    task.standardOutput = pipe;
    NSError *launchError = nil;
    if (![task launchAndReturnError:&launchError]) {
        if (failure) *failure = [NSString stringWithFormat:@"could not launch independent source probe: %@", launchError.localizedDescription];
        return nil;
    }
    NSData *output = [pipe.fileHandleForReading readDataToEndOfFile];
    [task waitUntilExit];
    if (task.terminationStatus != 0) {
        if (failure) *failure = [NSString stringWithFormat:@"independent source probe exited %d: %@",
            task.terminationStatus, [[[NSString alloc] initWithData:output encoding:NSUTF8StringEncoding] autorelease] ?: @"no output"];
        return nil;
    }
    NSError *parseError = nil;
    id value = [NSJSONSerialization JSONObjectWithData:output options:0 error:&parseError];
    if (![value isKindOfClass:NSDictionary.class]) {
        if (failure) *failure = [NSString stringWithFormat:@"independent source probe returned invalid JSON: %@",
            parseError.localizedDescription ?: @"not an object"];
        return nil;
    }
    return value;
}

// The answer of the selection can come from a timer of the library, which does not end a turn of the run loop, so the answer
// wakes the wait.
static BOOL selectAndAwaitInputSource(NSString *source) {
    NSString *before = currentSourceID();
    __block BOOL answered = NO;
    __block NSString *reason = nil;
    sp_input_source_select_and_await(source.UTF8String, NULL, ^(const char *error) {
        answered = YES;
        reason = error ? [NSString stringWithUTF8String:error] : nil;
        eventWake();
    });
    eventWait([NSString stringWithFormat:@"the selection of %@ answers", source], ^BOOL { return answered; });
    BOOL observed = reason == nil;
    NSString *after = currentSourceID();
    BOOL matches = [after isEqualToString:source];
    if (focusedSourceTrace) {
        fprintf(stdout, "SOURCE_EVENT: adoption requested=%s before=%s result=%s detail=%s sourceAfter=%s\n",
            source.UTF8String, before.UTF8String ?: "unknown", observed && matches ? "matched" : "error",
            reason.UTF8String ?: "none", after.UTF8String ?: "unknown");
    }
    return observed && matches;
}

static NSArray<NSString *> *outerStateRestoreErrors(NSString *outerSource, NSRunningApplication *outerApplication) {
    pid_t outerPID = outerApplication.processIdentifier;
    SPIMESelectAndAwaitSource select = ^BOOL(NSString *source) { return selectAndAwaitInputSource(source); };
    SPIMEReadSource readSource = ^NSString * { return currentSourceID(); };
    SPIMEActivateProcess activate = ^BOOL(pid_t processIdentifier) {
        if (!outerApplication || outerApplication.processIdentifier != processIdentifier) return NO;
        if (NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier == processIdentifier) return YES;
        if (![outerApplication activateWithOptions:0]) return NO;
        eventWait(@"the outer application becomes the frontmost application", ^BOOL {
            return NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier == processIdentifier;
        });
        return YES;
    };
    SPIMEReadFrontmostProcess readFrontmost = ^pid_t { return NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier; };
    NSMutableArray<NSString *> *errors = [NSMutableArray arrayWithArray:
        sp_ime_source_select_errors(outerSource, select, readSource)];
    [errors addObjectsFromArray:sp_ime_source_restore_errors(outerSource, outerSource, outerPID,
        readSource, activate, readFrontmost, select)];
    return errors;
}

static void closeTraceWindow(NSWindow *window, void *region, void *surface);

static NSArray<NSString *> *baselineAndOuterRestoreErrors(NSString *baselineSource, NSString *outerSource,
    NSRunningApplication *outerApplication, NSWindow *window, void *region, void *surface) {
    pid_t outerPID = outerApplication.processIdentifier;
    SPIMESelectAndAwaitSource select = ^BOOL(NSString *source) { return selectAndAwaitInputSource(source); };
    SPIMEReadSource readSource = ^NSString * { return currentSourceID(); };
    SPIMEActivateProcess activate = ^BOOL(pid_t processIdentifier) {
        if (!outerApplication || outerApplication.processIdentifier != processIdentifier) return NO;
        if (NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier == processIdentifier) return YES;
        if (![outerApplication activateWithOptions:0]) return NO;
        eventWait(@"the outer application becomes the frontmost application", ^BOOL {
            return NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier == processIdentifier;
        });
        return YES;
    };
    SPIMEReadFrontmostProcess readFrontmost = ^pid_t { return NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier; };
    return sp_ime_source_cleanup_errors(baselineSource, outerSource, outerPID,
        readSource, activate, readFrontmost, select, ^{ closeTraceWindow(window, region, surface); });
}

static void reportRestoreErrors(NSArray<NSString *> *errors, NSString *phase) {
    for (NSString *error in errors) check(NO, [NSString stringWithFormat:@"%@ failed: %@", phase, error]);
}

static void closeTraceWindow(NSWindow *window, void *region, void *surface) {
    if (region) sp_region_close(region);
    if (surface) sp_surface_close(surface);
    [window close];
    [window release];
}

// The control text view. It records the callbacks and ranges that the input method sent, unchanged.
@interface SPRecordingTextView : NSTextView
@property(retain) NSMutableArray *calls;
- (void)recordCall:(NSString *)call;
@end
@implementation SPRecordingTextView
- (void)recordCall:(NSString *)call {
    [self.calls addObject:[NSString stringWithFormat:@"%@ => document %@ marked %@ selected %@", call, self.string,
        self.hasMarkedText ? NSStringFromRange(self.markedRange) : @"none", NSStringFromRange(self.selectedRange)]];
}
- (void)insertText:(id)string replacementRange:(NSRange)range {
    [super insertText:string replacementRange:range];
    [self recordCall:[NSString stringWithFormat:@"insert(%@, replace %@)",
        [string isKindOfClass:NSAttributedString.class] ? [string string] : string, NSStringFromRange(range)]];
}
- (void)setMarkedText:(id)string selectedRange:(NSRange)selected replacementRange:(NSRange)range {
    [super setMarkedText:string selectedRange:selected replacementRange:range];
    [self recordCall:[NSString stringWithFormat:@"mark(%@, selected %@, replace %@)",
        [string isKindOfClass:NSAttributedString.class] ? [string string] : string,
        NSStringFromRange(selected), NSStringFromRange(range)]];
}
- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)range actualRange:(NSRangePointer)actual {
    NSAttributedString *result = [super attributedSubstringForProposedRange:range actualRange:actual];
    [self recordCall:[NSString stringWithFormat:@"read(%@) -> %@", NSStringFromRange(range), result.string]];
    return result;
}
- (void)unmarkText {
    [super unmarkText];
    [self recordCall:@"unmark"];
}
- (void)doCommandBySelector:(SEL)selector {
    [super doCommandBySelector:selector];
    [self recordCall:NSStringFromSelector(selector)];
}
- (void)keyDown:(NSEvent *)event {
    [super keyDown:event];
    [self recordCall:[NSString stringWithFormat:@"key(%@)", event.charactersIgnoringModifiers]];
}
- (void)dealloc { [_calls release]; [super dealloc]; }
@end

// A minimal input client without a document. It does not keep the committed string and holds only the composition string.
@interface SPMinimalClient : NSView <NSTextInputClient>
@property(retain) NSMutableArray *calls;
@property(copy) NSString *marked;
@property(retain) NSMutableString *committed;
@end
@implementation SPMinimalClient
- (BOOL)acceptsFirstResponder { return YES; }
- (void)keyDown:(NSEvent *)event { [self.inputContext handleEvent:event]; }
- (void)insertText:(id)string replacementRange:(NSRange)range {
    NSString *text = [string isKindOfClass:NSAttributedString.class] ? [string string] : string;
    [self.calls addObject:[NSString stringWithFormat:@"insert(%@, replace %@)", text, NSStringFromRange(range)]];
    [self.committed appendString:text];
    self.marked = @"";
}
- (void)setMarkedText:(id)string selectedRange:(NSRange)selected replacementRange:(NSRange)range {
    NSString *text = [string isKindOfClass:NSAttributedString.class] ? [string string] : string;
    [self.calls addObject:[NSString stringWithFormat:@"mark(%@, selected %@, replace %@)", text,
        NSStringFromRange(selected), NSStringFromRange(range)]];
    self.marked = text;
}
- (void)unmarkText { [self.calls addObject:@"unmark"]; [self.committed appendString:self.marked ?: @""]; self.marked = @""; }
- (BOOL)hasMarkedText { return self.marked.length > 0; }
- (NSRange)markedRange { return self.marked.length ? NSMakeRange(0, self.marked.length) : NSMakeRange(NSNotFound, 0); }
- (NSRange)selectedRange { return NSMakeRange(NSNotFound, 0); }
- (NSArray<NSAttributedStringKey> *)validAttributesForMarkedText { return @[]; }
- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)range actualRange:(NSRangePointer)actual {
    [self.calls addObject:[NSString stringWithFormat:@"read(%@)", NSStringFromRange(range)]];
    return nil;
}
- (NSUInteger)characterIndexForPoint:(NSPoint)point { return NSNotFound; }
- (NSRect)firstRectForCharacterRange:(NSRange)range actualRange:(NSRangePointer)actual {
    return [self.window convertRectToScreen:[self convertRect:self.bounds toView:nil]];
}
- (void)doCommandBySelector:(SEL)selector { [self.calls addObject:NSStringFromSelector(selector)]; }
- (void)dealloc { [_calls release]; [_marked release]; [_committed release]; [super dealloc]; }
@end

// A plain NSView input client that holds its own document. It applies the replacement range of the input method to the document without NSTextView.
// It is a control that compares, in the same order, whether the NSTextView superclass of the image region is needed (F8-9).
@interface SPDocumentClient : NSView <NSTextInputClient>
@property(retain) NSMutableString *document;
@property NSRange marked;
@property NSRange selected;
@end
@implementation SPDocumentClient
- (BOOL)acceptsFirstResponder { return YES; }
- (void)keyDown:(NSEvent *)event { [self.inputContext handleEvent:event]; }
- (NSRange)target:(NSRange)replacement {
    if (replacement.location != NSNotFound) return replacement;
    return self.marked.location != NSNotFound ? self.marked : self.selected;
}
- (void)insertText:(id)string replacementRange:(NSRange)replacement {
    NSString *text = [string isKindOfClass:NSAttributedString.class] ? [string string] : string;
    NSRange range = [self target:replacement];
    [self.document replaceCharactersInRange:range withString:text];
    self.marked = NSMakeRange(NSNotFound, 0);
    self.selected = NSMakeRange(range.location + text.length, 0);
}
- (void)setMarkedText:(id)string selectedRange:(NSRange)selected replacementRange:(NSRange)replacement {
    NSString *text = [string isKindOfClass:NSAttributedString.class] ? [string string] : string;
    NSRange range = [self target:replacement];
    [self.document replaceCharactersInRange:range withString:text];
    self.marked = text.length ? NSMakeRange(range.location, text.length) : NSMakeRange(NSNotFound, 0);
    self.selected = NSMakeRange(range.location + selected.location, selected.length);
}
- (void)unmarkText { self.marked = NSMakeRange(NSNotFound, 0); }
- (BOOL)hasMarkedText { return self.marked.location != NSNotFound; }
- (NSRange)markedRange { return self.marked; }
- (NSRange)selectedRange { return self.selected; }
- (NSArray<NSAttributedStringKey> *)validAttributesForMarkedText { return @[]; }
- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)range actualRange:(NSRangePointer)actual {
    NSRange clipped = NSIntersectionRange(range, NSMakeRange(0, self.document.length));
    if (actual) *actual = clipped;
    return [[[NSAttributedString alloc] initWithString:[self.document substringWithRange:clipped]] autorelease];
}
- (NSUInteger)characterIndexForPoint:(NSPoint)point { return NSNotFound; }
- (NSRect)firstRectForCharacterRange:(NSRange)range actualRange:(NSRangePointer)actual {
    return [self.window convertRectToScreen:[self convertRect:self.bounds toView:nil]];
}
- (void)doCommandBySelector:(SEL)selector {
    if (selector == @selector(insertNewline:)) [self insertText:@"\n" replacementRange:NSMakeRange(NSNotFound, 0)];
}
- (void)dealloc { [_document release]; [super dealloc]; }
@end

static NSArray *valuesOfType(NSString *type, NSUInteger from) {
    NSMutableArray *values = [NSMutableArray array];
    for (NSUInteger i = from; i < events.count; i++) {
        NSDictionary *transaction = events[i];
        if (![transaction[@"type"] isEqual:@"input"]) continue;
        if ([type isEqual:@"insert"]) {
            for (NSDictionary *action in transaction[@"actions"]) {
                if ([action[@"type"] isEqual:@"insert"])
                    [values addObject:action[@"text"] ?: NSNull.null];
            }
        } else if ([type isEqual:@"compose"]) {
            NSDictionary *preedit = transaction[@"preedit"];
            if ([preedit isKindOfClass:NSDictionary.class]) [values addObject:preedit[@"text"] ?: NSNull.null];
        }
    }
    return values;
}

static NSArray<NSDictionary *> *inputActionsFrom(NSUInteger from) {
    NSMutableArray<NSDictionary *> *actions = [NSMutableArray array];
    for (NSUInteger i = from; i < events.count; i++) {
        NSDictionary *transaction = events[i];
        if (![transaction[@"type"] isEqual:@"input"]) continue;
        for (NSDictionary *action in transaction[@"actions"])
            [actions addObject:action];
    }
    return actions;
}

static NSUInteger indexOfInputAction(NSString *type, NSString *field, NSString *value, NSUInteger from) {
    NSArray<NSDictionary *> *actions = inputActionsFrom(from);
    return [actions indexOfObjectPassingTest:^BOOL(NSDictionary *action, NSUInteger index, BOOL *stop) {
        return [action[@"type"] isEqual:type] && [action[field] isEqual:value];
    }];
}

// Whether the active input document states document access, which the input method reads when it activates.
static BOOL activeDocumentStatesDocumentAccess(void) {
    UInt32 value = 0;
    UInt32 size = 0;
    return TSMGetDocumentProperty(TSMGetActiveDocument(), kTSMDocumentSupportDocumentAccessPropertyTag, sizeof value, &size, &value)
        == noErr;
}

// The input method answers only the key window of the active application.
static BOOL holdsFront(NSWindow *window) {
    return NSApp.isActive && window.isKeyWindow;
}

// Another application took the front, so no later key of the run can be answered. The run ends with that failure and returns
// the input source, and it leaves the front with the application that took it.
static void abandonRun(NSString *key) {
    NSRunningApplication *frontmost = NSWorkspace.sharedWorkspace.frontmostApplication;
    check(NO, [NSString stringWithFormat:@"the test window keeps the front through %@ (frontmost %@, pid %d)",
        key, frontmost.localizedName ?: @"unknown", frontmost.processIdentifier]);
    check(selectAndAwaitInputSource(runSource), @"the previous input source is restored");
    exit(1);
}

static void typeKey(NSWindow *window, NSString *key, NSUInteger (^answered)(void)) {
    NSUInteger before = answered();
    BOOL sent = (sp_input_key(window, key.UTF8String, NULL, 0, true, NULL) == SP_INPUT_DELIVERED) && (sp_input_key(window, key.UTF8String, NULL, 0, false, NULL) == SP_INPUT_DELIVERED);
    if (!sent) {
        check(NO, [NSString stringWithFormat:@"the injector sends %@", key]);
        return;
    }
    eventWait([NSString stringWithFormat:@"the client answers %@ or the test window loses the front", key],
        ^BOOL { return answered() > before || !holdsFront(window); });
    if (!holdsFront(window)) abandonRun(key);
    check(answered() > before, [NSString stringWithFormat:@"the client answers %@", key]);
}

static void selectSource(NSString *source, NSTextInputContext *context) {
    check(selectAndAwaitInputSource(source), [NSString stringWithFormat:@"%@ is selected and adopted", source]);
    eventWait([NSString stringWithFormat:@"the input context selects %@", source],
        ^BOOL { return [context.selectedKeyboardInputSource isEqual:source]; });
}

// Types the first syllable (U+D55C) and Space right after the input source switch. The input method composes this syllable with a replacement range.
static void typeSwitchedSyllable(NSWindow *window, NSTextInputContext *context, NSUInteger (^answered)(void)) {
    selectSource(ABC, context);
    selectSource(KOREAN_2SET, context);
    for (NSString *key in @[@"g", @"k", @"s", @"Space"]) typeKey(window, key, answered);
}

// Types the order reported by the user. Types ddd with the English input source, switches to Korean 2-set, and types Hangul (g k s r m f) and
// Space. For each key it waits until answered increases.
static void typeDddHangul(NSWindow *window, NSTextInputContext *context, NSUInteger (^answered)(void)) {
    selectSource(ABC, context);
    for (NSString *key in @[@"d", @"d", @"d"]) typeKey(window, key, answered);
    selectSource(KOREAN_2SET, context);
    for (NSString *key in @[@"g", @"k", @"s", @"r", @"m", @"f", @"Space"]) typeKey(window, key, answered);
}

static BOOL traceKey(NSWindow *window, NSString *key, NSUInteger (^answered)(void)) {
    NSUInteger before = answered();
    sp_input_result down = sp_input_key(window, key.UTF8String, NULL, 0, true, NULL);
    sp_input_result up = sp_input_key(window, key.UTF8String, NULL, 0, false, NULL);
    if (down != SP_INPUT_DELIVERED || up != SP_INPUT_DELIVERED) {
        check(NO, [NSString stringWithFormat:@"the trace sends %@ (down %@, up %@)", key,
            @(down), @(up)]);
        return NO;
    }
    eventWait([NSString stringWithFormat:@"the trace client answers %@ or the test window loses the front", key],
        ^BOOL { return answered() > before || !holdsFront(window); });
    BOOL received = answered() > before;
    check(holdsFront(window), [NSString stringWithFormat:@"the test window keeps the front through %@", key]);
    check(received, [NSString stringWithFormat:@"the trace receives %@", key]);
    return received;
}

static BOOL selectTraceSource(NSString *source, NSTextInputContext *context) {
    BOOL selected = selectAndAwaitInputSource(source);
    check(selected, [NSString stringWithFormat:@"%@ is selected and adopted for the trace", source]);
    if (selected) {
        eventWait([NSString stringWithFormat:@"the focused input context selects %@", source],
            ^BOOL { return [context.selectedKeyboardInputSource isEqual:source]; });
    }
    BOOL adopted = selected && [context.selectedKeyboardInputSource isEqual:source];
    check(adopted, [NSString stringWithFormat:@"%@ reaches the focused input context", source]);
    return selected && adopted;
}

static NSDictionary *textViewState(SPRecordingTextView *view) {
    NSString *document = [[view.string copy] autorelease];
    return @{@"document": document ?: @"", @"marked": @(view.hasMarkedText),
        @"markedRange": NSStringFromRange(view.markedRange), @"selectedRange": NSStringFromRange(view.selectedRange),
        @"callbacks": [[view.calls copy] autorelease]};
}

static NSDictionary *regionState(NSUInteger from) {
    NSString *committed = [valuesOfType(@"insert", from) componentsJoinedByString:@""];
    NSString *preedit = [valuesOfType(@"compose", from) lastObject] ?: @"";
    NSRange selectedRange = NSMakeRange(NSNotFound, 0);
    NSString *document = sp_ime_wire_document([events subarrayWithRange:NSMakeRange(from, events.count - from)],
        &selectedRange);
    return @{@"committed": committed ?: @"", @"preedit": preedit,
        @"document": document ?: @"invalid wire events",
        @"selectedRange": NSStringFromRange(selectedRange),
        @"markedRange": preedit.length ? NSStringFromRange(NSMakeRange(committed.length, preedit.length))
            : @"{location=not-found, length=0}",
        @"reports": [events subarrayWithRange:NSMakeRange(from, events.count - from)]};
}

static void printTrace(NSString *label, NSString *key, NSDictionary *control, NSDictionary *region, NSArray *native) {
    NSDictionary *trace = @{@"case": label, @"key": key, @"control": control, @"region": region, @"native": native};
    NSData *data = [NSJSONSerialization dataWithJSONObject:trace options:NSJSONWritingFragmentsAllowed error:NULL];
    printf("TRACE: %s\n", [[[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding] UTF8String]);
}

static void checkRegionKeyRecords(NSArray<NSDictionary *> *records, NSString *key) {
    NSMutableArray<NSDictionary *> *keyDown = [NSMutableArray array];
    NSMutableArray<NSDictionary *> *reports = [NSMutableArray array];
    for (NSDictionary *record in records) {
        if ([record[@"name"] isEqual:@"native.input.key_down"]) [keyDown addObject:record];
        if ([record[@"name"] isEqual:@"native.input.report"]) [reports addObject:record];
    }
    check(keyDown.count == 1, [NSString stringWithFormat:@"image region records one native key-down for %@ (got %@)", key, keyDown]);
    check(reports.count > 0, [NSString stringWithFormat:@"image region records its report for %@ (records %@)", key, records]);
    if (keyDown.count != 1) return;
    NSArray *keyCids = keyDown.firstObject[@"cids"];
    check([keyCids isKindOfClass:NSArray.class] && keyCids.count > 0,
        [NSString stringWithFormat:@"%@ key-down has a correlation identifier (record %@)", key, keyDown.firstObject]);
    for (NSDictionary *report in reports) {
        check([report[@"cids"] isEqual:keyDown.firstObject[@"cids"]],
            [NSString stringWithFormat:@"%@ callback report retains the key correlation identifier (key %@, report %@)",
                key, keyDown.firstObject, report]);
    }
    for (NSDictionary *record in records) {
        NSDictionary *fields = record[@"fields"];
        if ([record[@"name"] isEqual:@"native.record.error"]
            && [fields[@"text"] containsString:@"the boot identifier of the run is not set"]) {
            check(NO, [NSString stringWithFormat:@"%@ input trace has a boot identifier before callback recording (%@)", key, record]);
        }
    }
}

// The focused activation-tier reproduction. It compares the system input method's full text-view document and selection
// with the image-region's committed and preedit reports after each physical-layout key.
static void backspaceTrace(NSWindow *window, SPRecordingTextView *control, void *region) {
    check(sp_event_set_boot("native-ime"), @"native input trace sets its boot identifier before recording callbacks");
    int8_t levels[] = {SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE, SP_EVENT_TRACE};
    check(sp_event_set_policy(levels), @"native input trace records are enabled for the run");
    NSMutableArray<NSDictionary *> *controlStates = [NSMutableArray array];
    NSMutableArray<NSArray<NSDictionary *> *> *controlNative = [NSMutableArray array];
    NSUInteger (^controlAnswered)(void) = ^NSUInteger {
        return [control.calls indexesOfObjectsPassingTest:^BOOL(NSString *call, NSUInteger index, BOOL *stop) {
            return ![call hasPrefix:@"key("];
        }].count;
    };

    [control.inputContext discardMarkedText];
    control.string = @"";
    [control.calls removeAllObjects];
    if (!selectTraceSource(ABC, control.inputContext)
        || !selectTraceSource(KOREAN_2SET, control.inputContext)) return;
    for (NSUInteger index = 0; index < 8; index++) {
        __block BOOL received = NO;
        NSArray *native = capturedEvents(^{ received = traceKey(window, @"k", controlAnswered); });
        NSDictionary *controlStateNow = textViewState(control);
        [controlStates addObject:controlStateNow];
        [controlNative addObject:native];
        printTrace(@"AppKit reference", @"k", controlStateNow, @{}, native);
        if (!received) break;
    }
    __block BOOL backspaceReceived = NO;
    NSArray *controlBackspace = capturedEvents(^{
        backspaceReceived = traceKey(window, @"Backspace", controlAnswered);
    });
    NSDictionary *controlAfterBackspace = textViewState(control);
    [controlStates addObject:controlAfterBackspace];
    [controlNative addObject:controlBackspace];
    printTrace(@"AppKit reference", @"Backspace", controlAfterBackspace, @{}, controlBackspace);
    __block BOOL spaceReceived = NO;
    NSArray *controlSpace = capturedEvents(^{ spaceReceived = traceKey(window, @"Space", controlAnswered); });
    NSDictionary *controlAfterSpace = textViewState(control);
    [controlStates addObject:controlAfterSpace];
    [controlNative addObject:controlSpace];
    printTrace(@"AppKit reference", @"Space", controlAfterSpace, @{}, controlSpace);

    sp_region_focus(region);
    NSTextInputContext *regionContext = ((NSView *)region).inputContext;
    eventWait(@"the image region input context becomes current",
        ^BOOL { return NSTextInputContext.currentInputContext == regionContext; });
    check(NSTextInputContext.currentInputContext == regionContext,
        @"the image region input context becomes current before the trace");
    if (!selectTraceSource(ABC, regionContext)
        || !selectTraceSource(KOREAN_2SET, regionContext)) return;
    [events removeAllObjects];
    NSMutableArray<NSDictionary *> *regionStates = [NSMutableArray array];
    NSMutableArray<NSArray<NSDictionary *> *> *regionNative = [NSMutableArray array];
    NSUInteger regionStart = events.count;
    NSUInteger (^regionAnswered)(void) = ^NSUInteger { return events.count; };
    for (NSUInteger index = 0; index < 8; index++) {
        __block BOOL received = NO;
        NSArray *native = capturedEvents(^{ received = traceKey(window, @"k", regionAnswered); });
        NSDictionary *state = regionState(regionStart);
        checkRegionKeyRecords(native, @"k");
        [regionStates addObject:state];
        [regionNative addObject:native];
        printTrace(@"image region", @"k", @{}, state, native);
        if (!received) break;
    }
    __block BOOL regionBackspaceReceived = NO;
    NSArray *regionBackspace = capturedEvents(^{
        regionBackspaceReceived = traceKey(window, @"Backspace", regionAnswered);
    });
    NSDictionary *regionAfterBackspace = regionState(regionStart);
    checkRegionKeyRecords(regionBackspace, @"Backspace");
    [regionStates addObject:regionAfterBackspace];
    [regionNative addObject:regionBackspace];
    printTrace(@"image region", @"Backspace", @{}, regionAfterBackspace, regionBackspace);
    __block BOOL regionSpaceReceived = NO;
    NSArray *regionSpace = capturedEvents(^{ regionSpaceReceived = traceKey(window, @"Space", regionAnswered); });
    NSDictionary *regionAfterSpace = regionState(regionStart);
    checkRegionKeyRecords(regionSpace, @"Space");
    [regionStates addObject:regionAfterSpace];
    [regionNative addObject:regionSpace];
    printTrace(@"image region", @"Space", @{}, regionAfterSpace, regionSpace);

    check(controlStates.count == 10 && regionStates.count == 10,
        [NSString stringWithFormat:@"both inputs complete eight k keys, Backspace, and Space (reference %@ states, region %@ states)",
            @(controlStates.count), @(regionStates.count)]);
    check(backspaceReceived && spaceReceived && regionBackspaceReceived && regionSpaceReceived,
        @"both controls answer Backspace and Space");
    NSUInteger count = MIN(controlStates.count, regionStates.count);
    for (NSUInteger index = 0; index < count; index++) {
        NSDictionary *reference = controlStates[index];
        NSDictionary *actual = regionStates[index];
        NSString *expectedDocument = sp_ime_reference_expected_document(index);
        NSString *referenceMismatch = sp_ime_reference_state_mismatch(reference, expectedDocument,
            NSMakeRange(expectedDocument.length, 0), NSMakeRange(expectedDocument.length, 0));
        check(referenceMismatch == nil, [NSString stringWithFormat:@"AppKit reference checkpoint %lu matches its expected document and ranges%@",
            (unsigned long)index + 1, referenceMismatch ? [@": " stringByAppendingString:referenceMismatch] : @""]);
        check([reference[@"document"] isEqual:actual[@"document"]],
            [NSString stringWithFormat:@"input document %lu agrees between AppKit and image region (reference %@; region %@)",
                (unsigned long)index + 1, reference, actual]);
    }
    check(controlStates.count == 10 && regionStates.count == 10,
        [NSString stringWithFormat:@"the trace records a callback and native event batch for every key (reference %@, region %@)",
            @([controlNative count]), @([regionNative count])]);
}

// tests/support/no_activation.m: this check activates the application in make test-app-activation.
void sp_test_declare_activation(void);

static int runIME(sp_ime_cli_mode mode) { @autoreleasepool {
    BOOL abcBaselineTrace = mode == SP_IME_CLI_ABC_BASELINE;
    BOOL focusedTrace = abcBaselineTrace;
    focusedSourceTrace = focusedTrace;
    NSString *previousSource = currentSourceID();
    runSource = previousSource;
    NSRunningApplication *previousApp = [[NSWorkspace.sharedWorkspace.frontmostApplication retain] autorelease];
    sp_test_declare_activation();
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    [NSApp finishLaunching];
    events = [NSMutableArray new];
    // The host gives the boot identifier of its run. Without it a region assigns no correlation identifier, opens no input
    // transaction and reports each callback alone, so the checks below would read no committed text.
    check(sp_event_set_boot("native-ime"), @"the boot identifier of the run is accepted");

    if (!previousSource) {
        fprintf(stderr, "FAIL: the selected input source could not be read\n");
        return 1;
    }
    if (focusedTrace && (!previousApp || previousApp.processIdentifier <= 0)) {
        fprintf(stderr, "FAIL: the original frontmost application could not be read\n");
        return 1;
    }
    if (focusedTrace) {
        printf("PRECHECK: inputSource=%s frontmostPid=%d frontmostBundle=%s abcBaseline=%d window=single-key-window\n",
            previousSource.UTF8String, previousApp.processIdentifier,
            previousApp.bundleIdentifier.UTF8String ?: "unknown", abcBaselineTrace);
        NSString *expectedSource = [NSProcessInfo.processInfo.environment objectForKey:@"SOKSAK_IME_EXPECTED_OUTER_SOURCE"];
        NSString *expectedPID = [NSProcessInfo.processInfo.environment objectForKey:@"SOKSAK_IME_EXPECTED_OUTER_FRONTMOST_PID"];
        if (expectedSource.length > 0 && ![previousSource isEqualToString:expectedSource]) {
            check(NO, [NSString stringWithFormat:@"outer source before activation is %@, expected pre-run probe %@",
                previousSource, expectedSource]);
            return 1;
        }
        if (expectedPID.length > 0 && previousApp.processIdentifier != expectedPID.intValue) {
            check(NO, [NSString stringWithFormat:@"outer frontmost PID before activation is %d, expected pre-run probe %@",
                previousApp.processIdentifier, expectedPID]);
            return 1;
        }
    }
    if (abcBaselineTrace) {
        NSArray<NSString *> *setupErrors = sp_ime_source_select_errors(ABC,
            ^BOOL(NSString *source) { return selectAndAwaitInputSource(source); },
            ^NSString * { return currentSourceID(); });
        reportRestoreErrors(setupErrors, @"ABC baseline setup");
        if (setupErrors.count > 0) {
            reportRestoreErrors(outerStateRestoreErrors(previousSource, previousApp),
                @"outer state cleanup after baseline setup failure");
            return 1;
        }
    }

    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 100, 500, 400)
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
    [window setReleasedWhenClosed:NO];
    window.contentView = [[[NSView alloc] initWithFrame:NSMakeRect(0, 0, 500, 400)] autorelease];
    WKWebView *main = [[[WKWebView alloc] initWithFrame:window.contentView.bounds] autorelease];
    [window.contentView addSubview:main];
    WKWebView *view = [[[WKWebView alloc] initWithFrame:NSZeroRect] autorelease];
    void *surface = sp_surface_create(sp_window_set_main_webview(main.window, main));
    check(surface != NULL, @"the main webview creates the surface");
    check(surface && SPPlaceSurfaceView(surface, view), @"the view web view is placed in the surface");
    webviewSetFrame(surface, 0, 0, 500, 400);
    webviewSetSurfaceHidden(surface, false);
    void *region = sp_region_create(surface, "ime", regionEvent, NULL);
    sp_region_place(region, 10, 10, 10, 10, true);

    if (abcBaselineTrace) {
        [NSApp activateIgnoringOtherApps:YES];
        [window makeKeyAndOrderFront:nil];
        eventWait(@"the IME test window becomes the key window of the active application", ^BOOL { return holdsFront(window); });
        check(holdsFront(window), @"the IME test window becomes the key window from the ABC baseline");
        sp_region_focus(region);
        check(window.firstResponder == (NSResponder *)region,
            @"the image region becomes first responder before selecting Korean 2-Set");
    }
    NSTextInputContext *context = ((NSView *)region).inputContext;
    if (abcBaselineTrace) {
        NSMutableArray<NSString *> *adoptionErrors = [NSMutableArray array];
        BOOL adopted = sp_ime_source_run_after_adoption(KOREAN_2SET,
            ^BOOL(NSString *source) { return selectAndAwaitInputSource(source); },
            ^NSString * { return currentSourceID(); },
            ^BOOL { return NSTextInputContext.currentInputContext == context
                && [context.selectedKeyboardInputSource isEqual:KOREAN_2SET]; },
            ^{}, adoptionErrors);
        check(adopted, @"Korean 2-Set is selected and adopted by the focused image region before the gesture");
        reportRestoreErrors(adoptionErrors, @"Korean input-context adoption");
        if (!adopted) {
            reportRestoreErrors(baselineAndOuterRestoreErrors(ABC, previousSource, previousApp,
                window, region, surface), @"baseline and outer cleanup after Korean adoption failure");
            return 1;
        }
    } else {
        if (!selectAndAwaitInputSource(KOREAN_2SET)) {
            fprintf(stderr, "FAIL: the %s input source is not enabled\n", KOREAN_2SET.UTF8String);
            return 1;
        }
        eventWait(@"Korean 2-Set becomes the current input source", ^BOOL { return [currentSourceID() isEqual:KOREAN_2SET]; });
        check([currentSourceID() isEqual:KOREAN_2SET],
            [NSString stringWithFormat:@"Korean 2-Set is the current input source (got %@)", currentSourceID()]);
    }
    if (!abcBaselineTrace) {
        [NSApp activateIgnoringOtherApps:YES];
        [window makeKeyAndOrderFront:nil];
        eventWait(@"the test window becomes the key window of the active application", ^BOOL { return holdsFront(window); });
        check(holdsFront(window), @"the test window becomes the key window");
        sp_region_focus(region);
        check(window.firstResponder == (NSResponder *)region, @"the image region is the first responder");
    }
    // Waits until the input context of the region has selected Korean 2-set before sending keys.
    if (!abcBaselineTrace) {
        BOOL (^regionReady)(void) = ^BOOL { return NSTextInputContext.currentInputContext == context
            && [context.selectedKeyboardInputSource isEqual:KOREAN_2SET]; };
        eventWait(@"the input context of the region is current and selects Korean 2-Set", regionReady);
        check(regionReady(),
            [NSString stringWithFormat:@"the region's input context is current and selects Korean 2-Set (current %d, selected %@)",
                NSTextInputContext.currentInputContext == context, context.selectedKeyboardInputSource]);
    }
    // Control: confirms that the AppKit default text view composes the keys received through the same path (-[NSWindow sendEvent:], same as the endpoint injector) into
    // the correct document. Right after the switch the input method rewrites the committed character through a replacement range, so
    // the final document is compared, not the marked state.
    SPRecordingTextView *control = [[[SPRecordingTextView alloc] initWithFrame:NSMakeRect(300, 10, 150, 40)] autorelease];
    control.calls = [NSMutableArray array];
    [window.contentView addSubview:control];
    [window makeFirstResponder:control];
    BOOL (^controlReady)(void) = ^BOOL { return NSTextInputContext.currentInputContext == control.inputContext
        && [control.inputContext.selectedKeyboardInputSource isEqual:KOREAN_2SET]; };
    eventWait(@"the input context of the control is current and selects Korean 2-Set", controlReady);
    BOOL controlContextReady = controlReady();
    if (focusedTrace) {
        NSMutableArray<NSString *> *adoptionErrors = [NSMutableArray array];
        BOOL adopted = sp_ime_source_run_after_adoption(KOREAN_2SET,
            ^BOOL(NSString *source) { return selectAndAwaitInputSource(source); },
            ^NSString * { return currentSourceID(); },
            ^BOOL { return controlContextReady && NSTextInputContext.currentInputContext == control.inputContext
                && [control.inputContext.selectedKeyboardInputSource isEqual:KOREAN_2SET]
                && [context.selectedKeyboardInputSource isEqual:KOREAN_2SET]; },
            ^{ backspaceTrace(window, control, region); }, adoptionErrors);
        check(adopted, @"Korean 2-Set remains adopted by both input contexts before sending keys");
        reportRestoreErrors(adoptionErrors, @"reference and image-region Korean adoption");
        if (abcBaselineTrace) {
            NSArray<NSString *> *restoreErrors = baselineAndOuterRestoreErrors(ABC, previousSource, previousApp,
                window, region, surface);
            reportRestoreErrors(restoreErrors, @"baseline and outer state restoration");
            NSDictionary *inProcess = sourceProbeSnapshot();
            NSData *inProcessJSON = [NSJSONSerialization dataWithJSONObject:inProcess options:NSJSONWritingFragmentsAllowed error:NULL];
            printf("CHECKPOINT before-process-exit in-process=%s cleanupErrors=%lu\n",
                [[[NSString alloc] initWithData:inProcessJSON encoding:NSUTF8StringEncoding] autorelease].UTF8String,
                (unsigned long)restoreErrors.count);
            NSString *probeFailure = nil;
            NSString *probeExecutable = NSProcessInfo.processInfo.environment[@"SOKSAK_IME_SOURCE_PROBE"];
            NSDictionary *independent = probeExecutable.length > 0
                ? independentSourceProbe(probeExecutable, &probeFailure) : nil;
            if (probeExecutable.length == 0) probeFailure = @"SOKSAK_IME_SOURCE_PROBE is missing";
            if (independent) {
                NSData *independentJSON = [NSJSONSerialization dataWithJSONObject:independent options:NSJSONWritingFragmentsAllowed error:NULL];
                printf("CHECKPOINT before-process-exit independent-process=%s\n",
                    [[[NSString alloc] initWithData:independentJSON encoding:NSUTF8StringEncoding] autorelease].UTF8String);
                check([independent[@"source"] isEqual:previousSource],
                    [NSString stringWithFormat:@"independent process before exit reads outer source %@ (got %@)",
                        previousSource, independent[@"source"]]);
                check([independent[@"frontmostPID"] isEqual:@(previousApp.processIdentifier)],
                    [NSString stringWithFormat:@"independent process before exit reads outer frontmost PID %d (got %@)",
                        previousApp.processIdentifier, independent[@"frontmostPID"]]);
            } else {
                check(NO, [NSString stringWithFormat:@"independent pre-exit source probe failed: %@", probeFailure ?: @"unknown error"]);
            }
            fflush(stdout);
        } else {
            BOOL (^previousSourceActive)(void) = ^BOOL { return [currentSourceID() isEqual:previousSource]; };
            check(selectAndAwaitInputSource(previousSource), @"the previous input source is restored");
            eventWait(@"the previous input source becomes the current input source", previousSourceActive);
            check(previousSourceActive(), @"the previous input source is active before cleanup ends");
            closeTraceWindow(window, region, surface);
            if (previousApp) {
                [previousApp activateWithOptions:0];
                BOOL (^previousAppFront)(void) = ^BOOL {
                    return NSWorkspace.sharedWorkspace.frontmostApplication.processIdentifier == previousApp.processIdentifier;
                };
                eventWait(@"the previous application becomes the frontmost application", previousAppFront);
                check(previousAppFront(), @"the frontmost application is restored before cleanup ends");
            }
            eventWait(@"the previous input source is current after the frontmost application is restored", previousSourceActive);
            check(previousSourceActive(),
                [NSString stringWithFormat:@"the previous input source is active after the frontmost application is restored (got %@)",
                    currentSourceID()]);
        }
        return failures ? 1 : 0;
    }
    NSUInteger (^controlAnswered)(void) = ^NSUInteger {
        return [control.calls indexesOfObjectsPassingTest:^BOOL(NSString *call, NSUInteger index, BOOL *stop) {
            return ![call hasPrefix:@"key("];
        }].count;
    };
    typeDddHangul(window, control.inputContext, controlAnswered);
    check(activeDocumentStatesDocumentAccess(), @"control: the document of an AppKit text view states document access");
    typeKey(window, @"Enter", controlAnswered);
    check([control.string isEqual:@"ddd한글 \n"],
        [NSString stringWithFormat:@"control: an AppKit text view receives ddd한글 through the injected keys (text %@, calls %@)",
            control.string, control.calls]);
    printf("MEASURE: text view calls for ddd한글 Space Enter: %s\n", [control.calls componentsJoinedByString:@"; "].UTF8String);
    // The input method remembers the position of the syllable being composed and commits again at that position on an input source switch, so the composition is ended before the document is cleared.
    [control.inputContext discardMarkedText];
    control.string = @"";
    [control.calls removeAllObjects];
    typeSwitchedSyllable(window, control.inputContext, controlAnswered);
    typeKey(window, @"Enter", controlAnswered);
    check([control.string isEqual:@"한 \n"],
        [NSString stringWithFormat:@"control: an AppKit text view receives the first syllable after a switch and a space (text %@, calls %@)",
            control.string, control.calls]);
    printf("MEASURE: text view calls for a switch, 한 Space Enter: %s\n", [control.calls componentsJoinedByString:@"; "].UTF8String);
    // V5-8: An injected named key arrives at the input method through the same path as a physical key. The input method handles Backspace during composition (U+D55C to U+D558).
    [control.inputContext discardMarkedText];
    control.string = @"";
    [control.calls removeAllObjects];
    selectSource(ABC, control.inputContext);
    selectSource(KOREAN_2SET, control.inputContext);
    for (NSString *key in @[@"g", @"k", @"s", @"Backspace"]) typeKey(window, key, controlAnswered);
    check([control.string isEqual:@"하"],
        [NSString stringWithFormat:@"control: an injected Backspace during a composition reaches the input method and leaves 하 (text %@, calls %@)",
            control.string, control.calls]);
    // F8: Escape during composition makes the input method end the composition. First measures the document that the control leaves.
    [control.inputContext discardMarkedText];
    control.string = @"";
    [control.calls removeAllObjects];
    selectSource(ABC, control.inputContext);
    selectSource(KOREAN_2SET, control.inputContext);
    for (NSString *key in @[@"g", @"k", @"s", @"Escape"]) typeKey(window, key, controlAnswered);
    check([control.string isEqual:@"한"] && !control.hasMarkedText,
        [NSString stringWithFormat:@"control: an injected Escape during a composition ends it and leaves 한 (text %@, marked %d, calls %@)",
            control.string, control.hasMarkedText, control.calls]);
    [control removeFromSuperview];

    // Control: records how the input method works with a minimal input client without a document.
    SPMinimalClient *minimal = [[[SPMinimalClient alloc] initWithFrame:NSMakeRect(300, 60, 150, 40)] autorelease];
    minimal.calls = [NSMutableArray array];
    minimal.committed = [NSMutableString string];
    [window.contentView addSubview:minimal];
    [window makeFirstResponder:minimal];
    eventWait(@"the input context of the minimal client is current and selects Korean 2-Set", ^BOOL {
        return NSTextInputContext.currentInputContext == minimal.inputContext
            && [minimal.inputContext.selectedKeyboardInputSource isEqual:KOREAN_2SET];
    });
    typeDddHangul(window, minimal.inputContext, ^NSUInteger { return minimal.calls.count; });
    // Only measured values are recorded. This client is not product code; it shows the callbacks that the input method sends when there is no document.
    printf("MEASURE: minimal client committed %s, marked %s, calls %s\n", minimal.committed.UTF8String,
        minimal.marked.UTF8String, [minimal.calls componentsJoinedByString:@"; "].UTF8String);
    [minimal removeFromSuperview];

    // Control: checks whether a plain NSView client holding a document produces the same document as the text view in the same order.
    SPDocumentClient *plain = [[[SPDocumentClient alloc] initWithFrame:NSMakeRect(300, 60, 150, 40)] autorelease];
    plain.document = [NSMutableString string];
    plain.marked = NSMakeRange(NSNotFound, 0);
    plain.selected = NSMakeRange(0, 0);
    [window.contentView addSubview:plain];
    [window makeFirstResponder:plain];
    eventWait(@"the input context of the plain client is current and selects Korean 2-Set", ^BOOL {
        return NSTextInputContext.currentInputContext == plain.inputContext
            && [plain.inputContext.selectedKeyboardInputSource isEqual:KOREAN_2SET];
    });
    __block NSUInteger plainEdits = 0;
    __block NSString *plainSeen = @"";
    typeDddHangul(window, plain.inputContext, ^NSUInteger {
        if (![plain.document isEqual:plainSeen] || plain.hasMarkedText) { plainSeen = [[plain.document copy] autorelease]; plainEdits++; }
        return plainEdits;
    });
    check([plain.document isEqual:@"ddd한글 "] && !plain.hasMarkedText,
        [NSString stringWithFormat:@"plain NSView client with its own document: ddd한글 Space produces ddd한글 and a space (document %@)", plain.document]);
    [plain removeFromSuperview];
    sp_region_focus(region);
    eventWait(@"the input context of the region becomes current again",
        ^BOOL { return NSTextInputContext.currentInputContext == context; });
    check(NSTextInputContext.currentInputContext == context, @"the region's input context is current again");
    [events removeAllObjects];

    // Defect: typing ddd followed by the Hangul word U+D55C U+AE00 yields ddd followed by only U+AE00. The committed input of the image region must be exactly ddd followed by the whole word.
    [events removeAllObjects];
    NSUInteger (^regionAnswered)(void) = ^NSUInteger { return events.count; };
    typeDddHangul(window, context, regionAnswered);
    check(!activeDocumentStatesDocumentAccess(), @"image region: the document of the region states no document access");
    // F8-16: When Space ends the composition, the space is committed without a next key, and the composition string must be empty.
    NSString *committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    NSString *preedit = [valuesOfType(@"compose", 0) lastObject] ?: @"";
    check([committed isEqual:@"ddd한글 "] && [preedit isEqual:@""],
        [NSString stringWithFormat:@"image region: ddd한글 and a space are committed before any further key (committed %@, preedit '%@', events %@)",
            committed, preedit, events]);
    typeKey(window, @"Enter", regionAnswered);
    committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    NSDictionary *last = inputActionsFrom(0).lastObject;
    check([committed isEqual:@"ddd한글 "] && [last[@"type"] isEqual:@"key"] && [last[@"key"] isEqual:@"Enter"],
        [NSString stringWithFormat:@"image region: ddd한글 and a space are committed exactly once before Enter (committed %@, events %@)",
            committed, events]);

    // Also when the syllable U+C740 is composed after U+AE00, Space must commit the Hangul and the space without a next key.
    [events removeAllObjects];
    selectSource(ABC, context);
    for (NSString *key in @[@"d", @"d", @"d"]) typeKey(window, key, regionAnswered);
    selectSource(KOREAN_2SET, context);
    for (NSString *key in @[@"g", @"k", @"s", @"r", @"m", @"f", @"d", @"m", @"s", @"Space"]) {
        typeKey(window, key, regionAnswered);
    }
    committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    preedit = [valuesOfType(@"compose", 0) lastObject] ?: @"";
    check([committed isEqual:@"ddd한글은 "] && [preedit isEqual:@""],
        [NSString stringWithFormat:@"image region: ddd한글은 and Space commit before another key (committed %@, preedit '%@', events %@)",
            committed, preedit, events]);
    typeKey(window, @"Enter", regionAnswered);

    // Also checks the callback in which the last syllable and Space remain in a single insert, as observed in Tauri. The region
    // holds only its marked buffer, so the insert replaces the marked syllable through the range the region answers.
    [events removeAllObjects];
    id<NSTextInputClient> client = (id<NSTextInputClient>)region;
    [client setMarkedText:@"은" selectedRange:NSMakeRange(1, 0) replacementRange:NSMakeRange(NSNotFound, 0)];
    [client insertText:@"은 " replacementRange:client.markedRange];
    committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    preedit = [valuesOfType(@"compose", 0) lastObject] ?: @"";
    check([committed isEqual:@"은 "] && [preedit isEqual:@""],
        [NSString stringWithFormat:@"image region: a batched final syllable and Space commit before another key (committed %@, preedit '%@', events %@)",
            committed, preedit, events]);
    [(id<NSTextInputClient>)region doCommandBySelector:@selector(insertNewline:)];

    // Space after the first syllable composed with a replacement range right after the switch must also be committed without a next key.
    [events removeAllObjects];
    typeSwitchedSyllable(window, context, regionAnswered);
    committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    preedit = [valuesOfType(@"compose", 0) lastObject] ?: @"";
    check([committed isEqual:@"한 "] && [preedit isEqual:@""],
        [NSString stringWithFormat:@"image region: the first syllable after a switch and a space are committed before any further key (committed %@, preedit '%@', events %@)",
            committed, preedit, events]);
    typeKey(window, @"Enter", regionAnswered);

    // F8-16-1: A digit after a syllable is also committed together with the syllable without a next key.
    [events removeAllObjects];
    selectSource(ABC, context);
    selectSource(KOREAN_2SET, context);
    for (NSString *key in @[@"g", @"k", @"s", @"1"]) typeKey(window, key, regionAnswered);
    committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    preedit = [valuesOfType(@"compose", 0) lastObject] ?: @"";
    check([committed isEqual:@"한1"] && [preedit isEqual:@""],
        [NSString stringWithFormat:@"image region: a digit after a syllable is committed with it before any further key (committed %@, preedit '%@', events %@)",
            committed, preedit, events]);
    typeKey(window, @"Enter", regionAnswered);

    // F8-20: Backspace during composition makes the input method edit the syllable (U+D55C to U+D558) and sends no key or string to the PTY.
    [events removeAllObjects];
    selectSource(ABC, context);
    selectSource(KOREAN_2SET, context);
    for (NSString *key in @[@"g", @"k", @"s", @"Backspace"]) typeKey(window, key, regionAnswered);
    NSUInteger (^keyCount)(NSString *) = ^NSUInteger(NSString *name) {
        return [inputActionsFrom(0) indexesOfObjectsPassingTest:^BOOL(NSDictionary *action, NSUInteger index, BOOL *stop) {
            return [action[@"type"] isEqual:@"key"] && [action[@"key"] isEqual:name];
        }].count;
    };
    NSUInteger (^commandCount)(NSString *) = ^NSUInteger(NSString *selector) {
        return [inputActionsFrom(0) indexesOfObjectsPassingTest:^BOOL(NSDictionary *action, NSUInteger index, BOOL *stop) {
            return [action[@"type"] isEqual:@"command"] && [action[@"selector"] isEqual:selector];
        }].count;
    };
    committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    preedit = [valuesOfType(@"compose", 0) lastObject] ?: @"";
    check([preedit isEqual:@"하"] && committed.length == 0 && keyCount(@"Backspace") == 0,
        [NSString stringWithFormat:@"image region: Backspace during a composition edits it to 하 without PTY input (preedit '%@', committed '%@', events %@)",
            preedit, committed, events]);
    // The input method commits a marked composition and answers Enter with its command, which the action list carries in order.
    typeKey(window, @"Enter", regionAnswered);
    committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    NSDictionary *enter = inputActionsFrom(0).lastObject;
    check([committed isEqual:@"하"] && [enter[@"type"] isEqual:@"command"]
            && [enter[@"selector"] isEqual:@"insertNewline:"] && commandCount(@"insertNewline:") == 1,
        [NSString stringWithFormat:@"image region: Enter commits the edited syllable once and is reported after it (committed '%@', events %@)", committed, events]);
    // Without composition, Backspace is reported as a key.
    [events removeAllObjects];
    typeKey(window, @"Backspace", regionAnswered);
    check(keyCount(@"Backspace") == 1 && [valuesOfType(@"insert", 0) count] == 0,
        [NSString stringWithFormat:@"image region: Backspace without a composition is reported as a key (events %@)", events]);
    // Escape during composition commits the remaining composition once and then reports Escape as a key (docs/spec/persistent-services.md).
    [events removeAllObjects];
    selectSource(ABC, context);
    selectSource(KOREAN_2SET, context);
    for (NSString *key in @[@"g", @"k", @"s", @"Escape"]) typeKey(window, key, regionAnswered);
    committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    NSUInteger inserted = indexOfInputAction(@"insert", @"text", @"한", 0);
    NSUInteger escaped = indexOfInputAction(@"command", @"selector", @"cancelOperation:", 0);
    check([committed isEqual:@"한"] && commandCount(@"cancelOperation:") == 1 && inserted < escaped,
        [NSString stringWithFormat:@"image region: Escape during a composition commits it once and is reported after it (committed '%@', events %@)",
            committed, events]);

    // F522: The input method activates for a region that takes its first focus while Korean is selected, so the region states
    // no document access before the input method reads it, and the first key composes.
    [events removeAllObjects];
    void *first = sp_region_create(surface, "ime-first-focus", regionEvent, NULL);
    sp_region_place(first, 10, 60, 10, 10, true);
    sp_region_focus(first);
    NSTextInputContext *firstContext = ((NSView *)first).inputContext;
    eventWait(@"the input context of the region of the first focus becomes current",
        ^BOOL { return NSTextInputContext.currentInputContext == firstContext; });
    check(NSTextInputContext.currentInputContext == firstContext,
        @"the input context of a region focused with Korean selected is current");
    check(!activeDocumentStatesDocumentAccess(), @"image region: first focus: the document states no document access");
    for (NSString *key in @[@"g", @"k", @"s", @"Space"]) typeKey(window, key, regionAnswered);
    committed = [valuesOfType(@"insert", 0) componentsJoinedByString:@""];
    preedit = [valuesOfType(@"compose", 0) lastObject] ?: @"";
    check([committed isEqual:@"한 "] && [preedit isEqual:@""],
        [NSString stringWithFormat:@"image region: first focus with Korean selected composes the first syllable (committed %@, preedit '%@', events %@)",
            committed, preedit, events]);
    sp_region_close(first);

    check(selectAndAwaitInputSource(previousSource), @"the previous input source is restored");
    sp_region_close(region);
    [window close];
    [window release];
    if (previousApp) [previousApp activateWithOptions:0];
    return failures ? 1 : 0;
}}

typedef struct {
    int status;
} sp_ime_cli_context;

static void runIMECommand(sp_ime_cli_mode mode, void *opaque) {
    sp_ime_cli_context *context = opaque;
    static int observer;
    CFNotificationCenterAddObserver(CFNotificationCenterGetDistributedCenter(), &observer, inputSourceChanged,
        kTISNotifySelectedKeyboardInputSourceChanged, NULL, CFNotificationSuspensionBehaviorDeliverImmediately);
    context->status = runIME(mode);
    CFNotificationCenterRemoveObserver(CFNotificationCenterGetDistributedCenter(), &observer,
        kTISNotifySelectedKeyboardInputSourceChanged, NULL);
}

int main(int argc, const char *argv[]) {
    sp_ime_cli_context context = { .status = 2 };
    const char *failure = NULL;
    if (!sp_ime_cli_dispatch(argc, argv, runIMECommand, &context, &failure)) {
        if (argc > 2) fprintf(stderr, "FAIL: %s: %s\n", failure ?: "invalid command", argv[2]);
        else if (argc > 1 && argv[1]) fprintf(stderr, "FAIL: %s: %s\n", failure ?: "invalid command", argv[1]);
        else fprintf(stderr, "FAIL: %s\n", failure ?: "invalid command");
        return 2;
    }
    return context.status;
}
