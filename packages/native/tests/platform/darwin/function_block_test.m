// Checks the blocks of the functions of a host (function_block.h): a block calls its function with the context and its
// arguments, the release runs once with the last copy of the block, and a constructor without a function or a release writes
// one error record and returns NULL.
#import <Foundation/Foundation.h>
#import "function_block.h"
#import "support/records.h"

static int failures;
static void check(BOOL condition, NSString *message) {
    fprintf(condition ? stdout : stderr, "%s: %s\n", condition ? "PASS" : "FAIL", message.UTF8String);
    if (!condition) failures++;
}

// The record of the calls of a block: the last value and text, the count of calls and the count of releases.
typedef struct {
    int calls;
    int releases;
    int value;
    char text[32];
} Record;

static void recordInt(void *context, int value) {
    Record *record = context;
    record->calls++;
    record->value = value;
}

static void recordIntText(void *context, int value, const char *text) {
    Record *record = context;
    record->calls++;
    record->value = value;
    snprintf(record->text, sizeof record->text, "%s", text);
}

static void recordCall(void *context) { ((Record *)context)->calls++; }

static void recordRelease(void *context) { ((Record *)context)->releases++; }

int main(void) { @autoreleasepool {
    Record record = {0};
    void (^block)(int) = (void (^)(int))sp_block_int(recordInt, &record, recordRelease);
    block(7);
    check(record.calls == 1 && record.value == 7, @"a block of an int calls its function with the context and the value");
    void *copy = sp_block_copy(block);
    sp_block_release(block);
    check(record.releases == 0, @"a copy of a block keeps its context after the first copy is released");
    sp_block_release(copy);
    check(record.releases == 1, @"the release runs once when the last copy of a block is released");

    Record texts = {0};
    void (^textBlock)(int, const char *) = (void (^)(int, const char *))sp_block_int_text(recordIntText, &texts, recordRelease);
    textBlock(3, "three");
    check(texts.calls == 1 && texts.value == 3 && strcmp(texts.text, "three") == 0,
        @"a block of an int and a text calls its function with both arguments in order");
    sp_block_release(textBlock);

    Record task = {0};
    void *run = sp_block_void(recordCall, &task, recordRelease);
    sp_block_run(run);
    check(task.calls == 1, @"sp_block_run runs a block without arguments");
    sp_block_release(run);
    check(task.releases == 1, @"a block without arguments releases its context");

    __block void *missing = (void *)1;
    NSArray<NSDictionary *> *refused = capturedEvents(^{ missing = sp_block_void(NULL, &task, recordRelease); });
    check(missing == NULL && refused.count == 1 && [refused[0][@"name"] isEqual:@"native.record.error"]
        && [refused[0][@"fields"][@"text"] isEqual:@"the function of the block is missing"],
        @"a block without a function is NULL and one error record that states the reason");
    refused = capturedEvents(^{ missing = sp_block_void(recordCall, &task, NULL); });
    check(missing == NULL && refused.count == 1 && [refused[0][@"fields"][@"text"] isEqual:@"the release of the block is missing"],
        @"a block without a release is NULL and one error record that states the reason");
    return failures == 0 ? 0 : 1;
} }
