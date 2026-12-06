#import <Foundation/Foundation.h>
#include <Block.h>

#import "application_log.h"
#import "function_block.h"

// The context of a block of a host function. The block retains it, so its dealloc, which calls the release of the host, runs with
// the last copy of the block.
@interface SPFunctionBlockContext : NSObject {
@public
    void *context;
    sp_block_release_function releaseFunction;
}
@end

@implementation SPFunctionBlockContext
- (void)dealloc {
    releaseFunction(context);
    [super dealloc];
}
@end

// The holder of the context, or nil after an error record when the function or the release is missing.
static SPFunctionBlockContext *holderOf(const void *function, void *context, sp_block_release_function release) {
    if (!function || !release) {
        sp_log_error("function block", !function ? "the function of the block is missing" : "the release of the block is missing");
        return nil;
    }
    SPFunctionBlockContext *holder = [[SPFunctionBlockContext alloc] init];
    holder->context = context;
    holder->releaseFunction = release;
    return holder;
}

// Each constructor copies the block literal to the heap, which retains the holder, and drops the reference of the creation, so the
// copy of the caller holds the only reference.
#define SP_FUNCTION_BLOCK(...) \
    SPFunctionBlockContext *holder = holderOf((const void *)function, context, release); \
    if (!holder) return NULL; \
    void *block = (void *)Block_copy(__VA_ARGS__); \
    [holder release]; \
    return block;

void *sp_block_void(void (*function)(void *context), void *context, sp_block_release_function release) {
    SP_FUNCTION_BLOCK(^{ function(holder->context); })
}

void *sp_block_int(void (*function)(void *context, int value), void *context, sp_block_release_function release) {
    SP_FUNCTION_BLOCK(^(int value) { function(holder->context, value); })
}

void *sp_block_bool(void (*function)(void *context, bool value), void *context, sp_block_release_function release) {
    SP_FUNCTION_BLOCK(^(bool value) { function(holder->context, value); })
}

void *sp_block_text(void (*function)(void *context, const char *text), void *context, sp_block_release_function release) {
    SP_FUNCTION_BLOCK(^(const char *text) { function(holder->context, text); })
}

void *sp_block_pointer(void (*function)(void *context, void *pointer), void *context, sp_block_release_function release) {
    SP_FUNCTION_BLOCK(^(void *pointer) { function(holder->context, pointer); })
}

void *sp_block_int_text(void (*function)(void *context, int value, const char *text), void *context,
    sp_block_release_function release) {
    SP_FUNCTION_BLOCK(^(int value, const char *text) { function(holder->context, value, text); })
}

void *sp_block_double_text(void (*function)(void *context, double value, const char *text), void *context,
    sp_block_release_function release) {
    SP_FUNCTION_BLOCK(^(double value, const char *text) { function(holder->context, value, text); })
}

void *sp_block_u64_text(void (*function)(void *context, uint64_t value, const char *text), void *context,
    sp_block_release_function release) {
    SP_FUNCTION_BLOCK(^(uint64_t value, const char *text) { function(holder->context, value, text); })
}

void *sp_block_text_u64(void (*function)(void *context, const char *text, unsigned long long value), void *context,
    sp_block_release_function release) {
    SP_FUNCTION_BLOCK(^(const char *text, unsigned long long value) { function(holder->context, text, value); })
}

void sp_block_run(void *block) { ((void (^)(void))block)(); }

void *sp_block_copy(void *block) { return (void *)Block_copy((void (^)(void))block); }

void sp_block_release(void *block) { Block_release((void (^)(void))block); }
